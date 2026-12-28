#include <jni.h>
#include <android/log.h>
#include <algorithm>
#include <cstring>
#include <mutex>
#include <string>
#include <vector>

#include "llama.h"

#define LOG_TAG "StatusLocalLlama"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

namespace {
std::mutex g_mutex;
llama_model* g_model = nullptr;
llama_context* g_ctx = nullptr;
const llama_vocab* g_vocab = nullptr;
std::string g_loaded_path;
int g_n_ctx = 4096;
bool g_backend_init = false;
// Cached prompt+context token sequence for KV-cache prefix reuse
std::vector<llama_token> g_cached_tokens;

void free_locked() {
    if (g_ctx != nullptr) {
        llama_free(g_ctx);
        g_ctx = nullptr;
    }
    if (g_model != nullptr) {
        llama_model_free(g_model);
        g_model = nullptr;
    }
    g_vocab = nullptr;
    g_loaded_path.clear();
    g_cached_tokens.clear();
}

std::string jstring_to_std(JNIEnv* env, jstring s) {
    if (!s) return {};
    const char* utf = env->GetStringUTFChars(s, nullptr);
    if (!utf) return {};
    std::string out(utf);
    env->ReleaseStringUTFChars(s, utf);
    return out;
}

jstring std_to_jstring(JNIEnv* env, const std::string& s) {
    return env->NewStringUTF(s.c_str());
}

// Tracks whether a top-level JSON object started with '{' has fully closed with '}'.
struct JsonStopTracker {
    bool started = false;
    bool in_string = false;
    bool escaped = false;
    int depth = 0;

    bool feed(const char* data, int len) {
        for (int i = 0; i < len; ++i) {
            const char c = data[i];
            if (!started) {
                if (c == '{') {
                    started = true;
                    depth = 1;
                }
                continue;
            }
            if (escaped) {
                escaped = false;
                continue;
            }
            if (c == '\\' && in_string) {
                escaped = true;
                continue;
            }
            if (c == '"') {
                in_string = !in_string;
                continue;
            }
            if (in_string) continue;
            if (c == '{') {
                depth++;
            } else if (c == '}') {
                depth--;
                if (depth == 0) {
                    return true;
                }
            }
        }
        return false;
    }
};
} // namespace

extern "C" {

JNIEXPORT jboolean JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeLoadModel(
    JNIEnv* env,
    jobject /* thiz */,
    jstring jpath,
    jint n_ctx,
    jint n_threads
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    const std::string path = jstring_to_std(env, jpath);
    if (path.empty()) {
        LOGE("nativeLoadModel called with empty path");
        return JNI_FALSE;
    }

    if (g_model && g_ctx && g_loaded_path == path && g_n_ctx == n_ctx) {
        return JNI_TRUE;
    }

    free_locked();

    if (!g_backend_init) {
        llama_backend_init();
        g_backend_init = true;
    }

    llama_model_params mparams = llama_model_default_params();
    mparams.load_mode = LLAMA_LOAD_MODE_MMAP;
    mparams.use_extra_bufts = true;

    g_model = llama_model_load_from_file(path.c_str(), mparams);
    if (!g_model) {
        LOGE("Failed to load GGUF model: %s", path.c_str());
        return JNI_FALSE;
    }

    g_vocab = llama_model_get_vocab(g_model);
    if (!g_vocab) {
        LOGE("Failed to get vocab from model");
        free_locked();
        return JNI_FALSE;
    }

    llama_context_params cparams = llama_context_default_params();
    cparams.n_ctx = n_ctx > 256 ? static_cast<uint32_t>(n_ctx) : 2048;
    cparams.n_batch = 512;
    cparams.n_ubatch = 256;
    cparams.flash_attn_type = LLAMA_FLASH_ATTN_TYPE_AUTO;
    const int threads = n_threads > 0 ? n_threads : 4;
    cparams.n_threads = threads;
    cparams.n_threads_batch = std::max(threads, 6);

    g_ctx = llama_init_from_model(g_model, cparams);
    if (!g_ctx) {
        LOGE("Failed to create llama_context");
        free_locked();
        return JNI_FALSE;
    }

    g_loaded_path = path;
    g_n_ctx = static_cast<int>(cparams.n_ctx);
    g_cached_tokens.clear();
    LOGI("Loaded GGUF model: %s (n_ctx=%d, threads=%d, batch_threads=%d)",
         path.c_str(), g_n_ctx, cparams.n_threads, cparams.n_threads_batch);
    return JNI_TRUE;
}

JNIEXPORT void JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeUnloadModel(
    JNIEnv* /* env */,
    jobject /* thiz */
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    free_locked();
    LOGI("Unloaded GGUF model");
}

JNIEXPORT jboolean JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeIsLoaded(
    JNIEnv* /* env */,
    jobject /* thiz */
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    return (g_model != nullptr && g_ctx != nullptr) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jstring JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeGenerate(
    JNIEnv* env,
    jobject /* thiz */,
    jstring jprompt,
    jint max_tokens,
    jfloat temperature
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    if (!g_model || !g_ctx || !g_vocab) {
        return std_to_jstring(env, "");
    }

    const std::string prompt = jstring_to_std(env, jprompt);
    if (prompt.empty()) {
        return std_to_jstring(env, "");
    }

    const int n_prompt_cap = static_cast<int>(prompt.size()) + 32;
    std::vector<llama_token> tokens(n_prompt_cap);
    int n_tokens = llama_tokenize(
        g_vocab,
        prompt.c_str(),
        static_cast<int32_t>(prompt.size()),
        tokens.data(),
        static_cast<int32_t>(tokens.size()),
        true,
        true
    );
    if (n_tokens < 0) {
        tokens.resize(-n_tokens);
        n_tokens = llama_tokenize(
            g_vocab,
            prompt.c_str(),
            static_cast<int32_t>(prompt.size()),
            tokens.data(),
            static_cast<int32_t>(tokens.size()),
            true,
            true
        );
    }
    if (n_tokens <= 0) {
        LOGE("Tokenization failed");
        return std_to_jstring(env, "");
    }
    tokens.resize(n_tokens);

    const int max_gen = max_tokens > 0 ? max_tokens : 256;
    if (n_tokens + max_gen >= g_n_ctx) {
        const int keep = g_n_ctx - max_gen - 16;
        if (keep <= 0) {
            return std_to_jstring(env, "");
        }
        // Preserve the leading system prompt / character identity instead of chopping it off.
        const int keep_head = std::min(512, keep / 2);
        const int keep_tail = keep - keep_head;
        if (n_tokens > keep) {
            std::vector<llama_token> trimmed;
            trimmed.reserve(keep);
            trimmed.insert(trimmed.end(), tokens.begin(), tokens.begin() + keep_head);
            trimmed.insert(trimmed.end(), tokens.end() - keep_tail, tokens.end());
            tokens.swap(trimmed);
            n_tokens = static_cast<int>(tokens.size());
        }
    }

    // Reuse KV-cache entries for the longest shared prefix with the previous turn.
    int common_len = 0;
    const int min_len = std::min(static_cast<int>(g_cached_tokens.size()), n_tokens);
    while (common_len < min_len && g_cached_tokens[common_len] == tokens[common_len]) {
        ++common_len;
    }
    // Always re-evaluate at least the final prompt token so logits are fresh.
    if (common_len >= n_tokens && n_tokens > 0) {
        common_len = n_tokens - 1;
    }

    llama_memory_t mem = llama_get_memory(g_ctx);
    if (common_len == 0) {
        llama_memory_clear(mem, true);
    } else if (common_len < static_cast<int>(g_cached_tokens.size())) {
        if (!llama_memory_seq_rm(mem, 0, common_len, -1)) {
            llama_memory_clear(mem, true);
            common_len = 0;
        }
    }

    // Decode only the uncached suffix of the prompt.
    const int n_batch = 512;
    for (int i = common_len; i < n_tokens; i += n_batch) {
        const int cur = std::min(n_batch, n_tokens - i);
        llama_batch batch = llama_batch_get_one(tokens.data() + i, cur);
        if (llama_decode(g_ctx, batch) != 0) {
            LOGE("Prompt llama_decode failed at offset %d (retrying clean)", i);
            llama_memory_clear(mem, true);
            g_cached_tokens.clear();
            return std_to_jstring(env, "");
        }
    }

    // Cache the evaluated prompt tokens so the next turn starts from the shared prefix.
    g_cached_tokens = tokens;

    llama_sampler_chain_params sparams = llama_sampler_chain_default_params();
    llama_sampler* smpl = llama_sampler_chain_init(sparams);
    // Anti-repetition penalty (prevents 1.7B models from echoing previous replies)
    llama_sampler_chain_add(smpl, llama_sampler_init_penalties(llama_vocab_n_tokens(g_vocab), 64, 1.15f, 0.05f, 0.05f));
    if (temperature <= 0.01f) {
        llama_sampler_chain_add(smpl, llama_sampler_init_greedy());
    } else {
        llama_sampler_chain_add(smpl, llama_sampler_init_top_k(40));
        llama_sampler_chain_add(smpl, llama_sampler_init_top_p(0.9f, 1));
        llama_sampler_chain_add(smpl, llama_sampler_init_temp(temperature));
        llama_sampler_chain_add(smpl, llama_sampler_init_dist(LLAMA_DEFAULT_SEED));
    }

    std::string output;
    output.reserve(max_gen * 4);
    char buf[256];
    JsonStopTracker json_stop;

    for (int step = 0; step < max_gen; ++step) {
        const llama_token tok = llama_sampler_sample(smpl, g_ctx, -1);
        if (llama_vocab_is_eog(g_vocab, tok)) {
            break;
        }
        const int n = llama_token_to_piece(g_vocab, tok, buf, sizeof(buf), 0, true);
        if (n > 0) {
            output.append(buf, n);
            const size_t stop_pos = output.find("<|im_end|>");
            if (stop_pos != std::string::npos) {
                output.erase(stop_pos);
                break;
            }
            if (json_stop.feed(buf, n)) {
                break;
            }
        }
        // Track generated token inside cached sequence so KV positions stay consistent.
        if (static_cast<int>(g_cached_tokens.size()) + 1 < g_n_ctx) {
            g_cached_tokens.push_back(tok);
        }
        llama_token next_tok = tok;
        llama_batch next_batch = llama_batch_get_one(&next_tok, 1);
        if (llama_decode(g_ctx, next_batch) != 0) {
            LOGE("Decode step failed at %d", step);
            break;
        }
    }

    llama_sampler_free(smpl);
    return std_to_jstring(env, output);
}

} // extern "C"