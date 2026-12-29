#include <jni.h>
#include <android/log.h>
#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <mutex>
#include <sstream>
#include <string>
#include <vector>

#include "llama.h"

#define LOG_TAG "StatusLocalLlama"
#define LOGI(...) __android_log_print(ANDROID_LOG_INFO, LOG_TAG, __VA_ARGS__)
#define LOGE(...) __android_log_print(ANDROID_LOG_ERROR, LOG_TAG, __VA_ARGS__)

namespace {

struct ModelSlot {
    llama_model* model = nullptr;
    llama_context* ctx = nullptr;
    const llama_vocab* vocab = nullptr;
    std::string loaded_path;
    int n_ctx = 4096;
    int n_gpu_layers = 0;
    int last_load_ms = 0;
    std::vector<llama_token> cached_tokens;
};

constexpr int kNumSlots = 2; // 0 = chat, 1 = story
std::mutex g_mutex;
ModelSlot g_slots[kNumSlots];
bool g_backend_init = false;
std::atomic<bool> g_cancel{false};
std::mutex g_err_mutex;
std::string g_last_error;

void llama_log_cb(enum ggml_log_level level, const char* text, void* /* user_data */) {
    if (!text) return;
    if (level == GGML_LOG_LEVEL_ERROR) {
        LOGE("%s", text);
        std::lock_guard<std::mutex> lk(g_err_mutex);
        std::string line(text);
        while (!line.empty() && (line.back() == '\n' || line.back() == '\r')) line.pop_back();
        if (!line.empty()) g_last_error = line;
    }
}

void set_last_error(const std::string& msg) {
    std::lock_guard<std::mutex> lk(g_err_mutex);
    g_last_error = msg;
}

std::string get_last_error() {
    std::lock_guard<std::mutex> lk(g_err_mutex);
    return g_last_error;
}

int clamp_slot(jint slot) {
    return (slot == 1) ? 1 : 0;
}

void free_slot_locked(ModelSlot& s) {
    if (s.ctx != nullptr) {
        llama_free(s.ctx);
        s.ctx = nullptr;
    }
    if (s.model != nullptr) {
        llama_model_free(s.model);
        s.model = nullptr;
    }
    s.vocab = nullptr;
    s.loaded_path.clear();
    s.cached_tokens.clear();
    s.last_load_ms = 0;
}

double read_rss_mb() {
    std::ifstream f("/proc/self/status");
    std::string line;
    while (std::getline(f, line)) {
        if (line.rfind("VmRSS:", 0) == 0) {
            long kb = 0;
            if (std::sscanf(line.c_str() + 6, "%ld", &kb) == 1) {
                return static_cast<double>(kb) / 1024.0;
            }
        }
    }
    return 0.0;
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

struct JsonStopTracker {
    bool enabled = false;
    bool started = false;
    bool in_string = false;
    bool escaped = false;
    int obj_depth = 0;
    int arr_depth = 0;

    bool feed(const char* data, int len) {
        if (!enabled) return false;
        for (int i = 0; i < len; ++i) {
            const char c = data[i];
            if (!started) {
                if (c == '{') {
                    started = true;
                    obj_depth = 1;
                } else if (c == '[') {
                    started = true;
                    arr_depth = 1;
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
            if (c == '{') obj_depth++;
            else if (c == '}') obj_depth = std::max(0, obj_depth - 1);
            else if (c == '[') arr_depth++;
            else if (c == ']') arr_depth = std::max(0, arr_depth - 1);
            if (obj_depth == 0 && arr_depth == 0) return true;
        }
        return false;
    }
};

std::string apply_model_template(
    const llama_model* model,
    const std::string& loaded_path,
    const std::vector<std::string>& roles,
    const std::vector<std::string>& contents
) {
    // Detect Gemma-style models so system prompts fold safely into the first user turn
    // (Gemma 3 uses <start_of_turn>user / <start_of_turn>model with no dedicated system role).
    const char* tmpl = llama_model_chat_template(model, nullptr);
    const std::string tmpl_str = (tmpl && tmpl[0] != '\0') ? std::string(tmpl) : std::string();
    std::string path_lc = loaded_path;
    std::transform(path_lc.begin(), path_lc.end(), path_lc.begin(), ::tolower);
    const bool is_gemma =
        tmpl_str.find("<start_of_turn>") != std::string::npos ||
        path_lc.find("gemma") != std::string::npos;

    std::vector<std::string> eff_roles;
    std::vector<std::string> eff_contents;
    if (is_gemma && !roles.empty() && roles[0] == "system") {
        std::string sys_text = contents[0];
        for (size_t i = 1; i < roles.size(); ++i) {
            if (i == 1 && roles[i] == "user") {
                eff_roles.push_back("user");
                eff_contents.push_back(sys_text + "\n\n" + contents[i]);
                sys_text.clear();
            } else {
                eff_roles.push_back(roles[i]);
                eff_contents.push_back(contents[i]);
            }
        }
        if (!sys_text.empty()) {
            eff_roles.insert(eff_roles.begin(), "user");
            eff_contents.insert(eff_contents.begin(), sys_text);
        }
    } else {
        eff_roles = roles;
        eff_contents = contents;
    }

    std::vector<llama_chat_message> msgs;
    msgs.reserve(eff_roles.size());
    for (size_t i = 0; i < eff_roles.size(); ++i) {
        msgs.push_back(llama_chat_message{ eff_roles[i].c_str(), eff_contents[i].c_str() });
    }

    if (!tmpl_str.empty()) {
        int alloc = 512;
        for (const auto& c : eff_contents) alloc += static_cast<int>(c.size()) * 2 + 64;
        std::vector<char> buf(alloc);
        int32_t res = llama_chat_apply_template(tmpl, msgs.data(), msgs.size(), true, buf.data(), static_cast<int32_t>(buf.size()));
        if (res > static_cast<int32_t>(buf.size())) {
            buf.resize(res + 64);
            res = llama_chat_apply_template(tmpl, msgs.data(), msgs.size(), true, buf.data(), static_cast<int32_t>(buf.size()));
        }
        if (res > 0) {
            std::string formatted(buf.data(), res);
            // If Qwen3 thinking template didn't suppress think, keep empty think block only for Qwen3 ChatML
            if (tmpl_str.find("<|im_start|>") != std::string::npos &&
                tmpl_str.find("<think>") != std::string::npos &&
                formatted.find("<think>") == std::string::npos) {
                formatted += "<think>\n\n</think>\n";
            }
            return formatted;
        }
    }

    // Fallback templates when GGUF has no embedded chat template
    std::string out;
    if (is_gemma) {
        for (size_t i = 0; i < eff_roles.size(); ++i) {
            const std::string role = (eff_roles[i] == "assistant") ? "model" : "user";
            out += "<start_of_turn>" + role + "\n" + eff_contents[i] + "<end_of_turn>\n";
        }
        out += "<start_of_turn>model\n";
    } else {
        for (size_t i = 0; i < eff_roles.size(); ++i) {
            out += "<|im_start|>" + eff_roles[i] + "\n" + eff_contents[i] + "<|im_end|>\n";
        }
        out += "<|im_start|>assistant\n";
    }
    return out;
}

std::string run_generation_locked(
    ModelSlot& slot,
    const std::string& prompt,
    int max_tokens,
    float temperature,
    bool json_stop_mode,
    double* out_ttft_ms = nullptr,
    double* out_prefill_tps = nullptr,
    double* out_decode_tps = nullptr
) {
    if (!slot.model || !slot.ctx || !slot.vocab || prompt.empty()) {
        return {};
    }

    g_cancel.store(false);
    const auto t_start = std::chrono::steady_clock::now();

    // Avoid duplicating <bos> if the formatted template already prepends it
    const bool add_bos = (prompt.rfind("<bos>", 0) != 0);
    const int n_prompt_cap = static_cast<int>(prompt.size()) + 32;
    std::vector<llama_token> tokens(n_prompt_cap);
    int n_tokens = llama_tokenize(
        slot.vocab,
        prompt.c_str(),
        static_cast<int32_t>(prompt.size()),
        tokens.data(),
        static_cast<int32_t>(tokens.size()),
        add_bos,
        true
    );
    if (n_tokens < 0) {
        tokens.resize(-n_tokens);
        n_tokens = llama_tokenize(
            slot.vocab,
            prompt.c_str(),
            static_cast<int32_t>(prompt.size()),
            tokens.data(),
            static_cast<int32_t>(tokens.size()),
            add_bos,
            true
        );
    }
    if (n_tokens <= 0) {
        set_last_error("Tokenization failed");
        return {};
    }
    tokens.resize(n_tokens);

    const int max_gen = max_tokens > 0 ? max_tokens : 200;
    if (n_tokens + max_gen >= slot.n_ctx) {
        const int keep = slot.n_ctx - max_gen - 16;
        if (keep <= 0) return {};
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

    int common_len = 0;
    const int min_len = std::min(static_cast<int>(slot.cached_tokens.size()), n_tokens);
    while (common_len < min_len && slot.cached_tokens[common_len] == tokens[common_len]) {
        ++common_len;
    }
    if (common_len >= n_tokens && n_tokens > 0) {
        common_len = n_tokens - 1;
    }

    llama_memory_t mem = llama_get_memory(slot.ctx);
    if (common_len == 0) {
        llama_memory_clear(mem, true);
    } else if (common_len < static_cast<int>(slot.cached_tokens.size())) {
        if (!llama_memory_seq_rm(mem, 0, common_len, -1)) {
            llama_memory_clear(mem, true);
            common_len = 0;
        }
    }

    const int eval_prompt_tokens = n_tokens - common_len;
    const int n_batch = 512;
    for (int i = common_len; i < n_tokens; i += n_batch) {
        if (g_cancel.load()) return {};
        const int cur = std::min(n_batch, n_tokens - i);
        llama_batch batch = llama_batch_get_one(tokens.data() + i, cur);
        if (llama_decode(slot.ctx, batch) != 0) {
            set_last_error("Prompt llama_decode failed");
            llama_memory_clear(mem, true);
            slot.cached_tokens.clear();
            return {};
        }
    }

    const auto t_prefill_end = std::chrono::steady_clock::now();
    slot.cached_tokens = tokens;

    llama_sampler_chain_params sparams = llama_sampler_chain_default_params();
    llama_sampler* smpl = llama_sampler_chain_init(sparams);
    if (temperature <= 0.25f || json_stop_mode) {
        // Pass 0/2/3 JSON: zero repeat/freq penalty so keys & syntax stay pristine
        llama_sampler_chain_add(smpl, llama_sampler_init_top_k(20));
        llama_sampler_chain_add(smpl, llama_sampler_init_top_p(0.85f, 1));
        llama_sampler_chain_add(smpl, llama_sampler_init_temp(std::max(temperature, 0.05f)));
    } else {
        // Pass 1 Chat (Gemma 3 baseline): wider 256-token penalty window, NO presence/freq scrambling
        llama_sampler_chain_add(
            smpl,
            llama_sampler_init_penalties(llama_vocab_n_tokens(slot.vocab), 256, 1.09f, 0.0f, 0.0f)
        );
        llama_sampler_chain_add(smpl, llama_sampler_init_top_k(64));
        llama_sampler_chain_add(smpl, llama_sampler_init_top_p(0.95f, 1));
        llama_sampler_chain_add(smpl, llama_sampler_init_min_p(0.01f, 1));
        llama_sampler_chain_add(smpl, llama_sampler_init_temp(temperature));
    }
    llama_sampler_chain_add(smpl, llama_sampler_init_dist(LLAMA_DEFAULT_SEED));

    std::string output;
    output.reserve(max_gen * 4);
    char buf[256];
    JsonStopTracker json_stop;
    json_stop.enabled = json_stop_mode;

    int gen_count = 0;
    auto t_first_tok = t_prefill_end;

    const char* stop_reason = "max_tokens";
    for (int step = 0; step < max_gen; ++step) {
        if (g_cancel.load()) { stop_reason = "cancelled"; break; }
        const llama_token tok = llama_sampler_sample(smpl, slot.ctx, -1);
        if (step == 0) t_first_tok = std::chrono::steady_clock::now();
        if (llama_vocab_is_eog(slot.vocab, tok)) {
            stop_reason = "eog";
            break;
        }
        const int n = llama_token_to_piece(slot.vocab, tok, buf, sizeof(buf), 0, true);
        if (n > 0) {
            output.append(buf, n);
            gen_count++;
            const size_t stop_im = output.find("<|im_end|>");
            if (stop_im != std::string::npos) {
                output.erase(stop_im);
                stop_reason = "im_end";
                break;
            }
            const size_t stop_eot = output.find("<|eot_id|>");
            if (stop_eot != std::string::npos) {
                output.erase(stop_eot);
                stop_reason = "eot_id";
                break;
            }
            const size_t stop_gemma = output.find("<end_of_turn>");
            if (stop_gemma != std::string::npos) {
                output.erase(stop_gemma);
                stop_reason = "end_of_turn";
                break;
            }
            if (json_stop.feed(buf, n)) {
                stop_reason = "json_complete";
                break;
            }
        }
        if (static_cast<int>(slot.cached_tokens.size()) + 1 < slot.n_ctx) {
            slot.cached_tokens.push_back(tok);
        }
        llama_token next_tok = tok;
        llama_batch next_batch = llama_batch_get_one(&next_tok, 1);
        if (llama_decode(slot.ctx, next_batch) != 0) {
            LOGE("Decode step failed at %d", step);
            stop_reason = "decode_error";
            break;
        }
    }

    const std::string preview = output.substr(0, std::min<size_t>(output.size(), 120));
    LOGI("Gen done: prompt=%d cached=%d gen=%d json=%d stop=%s raw=\"%s\"",
         n_tokens, common_len, gen_count, json_stop_mode ? 1 : 0, stop_reason, preview.c_str());

    const auto t_end = std::chrono::steady_clock::now();
    llama_sampler_free(smpl);

    if (out_ttft_ms) {
        *out_ttft_ms = std::chrono::duration<double, std::milli>(t_first_tok - t_start).count();
    }
    if (out_prefill_tps) {
        const double prefill_s = std::chrono::duration<double>(t_prefill_end - t_start).count();
        *out_prefill_tps = (prefill_s > 0.0001) ? (eval_prompt_tokens / prefill_s) : 0.0;
    }
    if (out_decode_tps) {
        const double decode_s = std::chrono::duration<double>(t_end - t_first_tok).count();
        *out_decode_tps = (decode_s > 0.0001 && gen_count > 1) ? ((gen_count - 1) / decode_s) : 0.0;
    }
    return output;
}

} // namespace

extern "C" {

JNIEXPORT jstring JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeLastError(
    JNIEnv* env,
    jobject /* thiz */
) {
    return std_to_jstring(env, get_last_error());
}

JNIEXPORT void JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeCancel(
    JNIEnv* /* env */,
    jobject /* thiz */
) {
    g_cancel.store(true);
}

JNIEXPORT jboolean JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeLoadSlot(
    JNIEnv* env,
    jobject /* thiz */,
    jint slotIdx,
    jstring jpath,
    jint n_ctx,
    jint n_threads,
    jint n_gpu_layers
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    ModelSlot& slot = g_slots[clamp_slot(slotIdx)];
    const std::string path = jstring_to_std(env, jpath);
    if (path.empty()) {
        set_last_error("GGUF path is empty");
        return JNI_FALSE;
    }

    if (slot.model && slot.ctx && slot.loaded_path == path &&
        slot.n_ctx == n_ctx && slot.n_gpu_layers == n_gpu_layers) {
        return JNI_TRUE;
    }

    free_slot_locked(slot);
    set_last_error("");

    if (!g_backend_init) {
        llama_log_set(llama_log_cb, nullptr);
        llama_backend_init();
        g_backend_init = true;
    }

    const auto t0 = std::chrono::steady_clock::now();
    llama_model_params mparams = llama_model_default_params();
    mparams.load_mode = LLAMA_LOAD_MODE_MMAP;
    mparams.use_extra_bufts = true;
    mparams.n_gpu_layers = n_gpu_layers > 0 ? n_gpu_layers : 0;

    slot.model = llama_model_load_from_file(path.c_str(), mparams);
    if (!slot.model && n_gpu_layers > 0) {
        // Automatic CPU fallback if GPU offload failed on this driver/model
        LOGE("GPU offload (ngl=%d) failed; retrying CPU fallback", n_gpu_layers);
        mparams.n_gpu_layers = 0;
        slot.model = llama_model_load_from_file(path.c_str(), mparams);
    }
    if (!slot.model) {
        if (get_last_error().empty()) {
            set_last_error("llama_model_load_from_file failed for " + path);
        }
        return JNI_FALSE;
    }

    slot.vocab = llama_model_get_vocab(slot.model);
    if (!slot.vocab) {
        set_last_error("Failed to get vocab from GGUF model");
        free_slot_locked(slot);
        return JNI_FALSE;
    }

    llama_context_params cparams = llama_context_default_params();
    cparams.n_ctx = n_ctx > 256 ? static_cast<uint32_t>(n_ctx) : 2048;
    cparams.n_batch = 512;
    cparams.n_ubatch = 256;
    cparams.flash_attn_type = LLAMA_FLASH_ATTN_TYPE_AUTO;
    const int threads = n_threads > 0 ? n_threads : 4;
    cparams.n_threads = threads;
    cparams.n_threads_batch = threads; // Cap batch threads so UI cores stay responsive

    slot.ctx = llama_init_from_model(slot.model, cparams);
    if (!slot.ctx) {
        set_last_error("Failed to create llama_context (try lower n_ctx)");
        free_slot_locked(slot);
        return JNI_FALSE;
    }

    const auto t1 = std::chrono::steady_clock::now();
    slot.loaded_path = path;
    slot.n_ctx = static_cast<int>(cparams.n_ctx);
    slot.n_gpu_layers = mparams.n_gpu_layers;
    slot.last_load_ms = static_cast<int>(std::chrono::duration_cast<std::chrono::milliseconds>(t1 - t0).count());
    slot.cached_tokens.clear();
    LOGI("Loaded slot %d: %s (n_ctx=%d, threads=%d, ngl=%d, load_ms=%d)",
         clamp_slot(slotIdx), path.c_str(), slot.n_ctx, cparams.n_threads, slot.n_gpu_layers, slot.last_load_ms);
    return JNI_TRUE;
}

JNIEXPORT void JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeUnloadSlot(
    JNIEnv* /* env */,
    jobject /* thiz */,
    jint slotIdx
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    free_slot_locked(g_slots[clamp_slot(slotIdx)]);
    LOGI("Unloaded slot %d", clamp_slot(slotIdx));
}

JNIEXPORT jboolean JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeIsSlotLoaded(
    JNIEnv* /* env */,
    jobject /* thiz */,
    jint slotIdx
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    const ModelSlot& slot = g_slots[clamp_slot(slotIdx)];
    return (slot.model != nullptr && slot.ctx != nullptr) ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jstring JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeGenerateChatSlot(
    JNIEnv* env,
    jobject /* thiz */,
    jint slotIdx,
    jobjectArray jroles,
    jobjectArray jcontents,
    jint max_tokens,
    jfloat temperature,
    jboolean json_stop_mode
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    ModelSlot& slot = g_slots[clamp_slot(slotIdx)];
    if (!slot.model || !slot.ctx || !slot.vocab) {
        return std_to_jstring(env, "");
    }

    const jsize n = env->GetArrayLength(jroles);
    std::vector<std::string> roles;
    std::vector<std::string> contents;
    roles.reserve(n);
    contents.reserve(n);
    for (jsize i = 0; i < n; ++i) {
        jstring r = static_cast<jstring>(env->GetObjectArrayElement(jroles, i));
        jstring c = static_cast<jstring>(env->GetObjectArrayElement(jcontents, i));
        roles.push_back(jstring_to_std(env, r));
        contents.push_back(jstring_to_std(env, c));
        env->DeleteLocalRef(r);
        env->DeleteLocalRef(c);
    }

    const std::string prompt = apply_model_template(slot.model, slot.loaded_path, roles, contents);
    const std::string out = run_generation_locked(slot, prompt, max_tokens, temperature, json_stop_mode == JNI_TRUE);
    return std_to_jstring(env, out);
}

JNIEXPORT jstring JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeGenerateSlot(
    JNIEnv* env,
    jobject /* thiz */,
    jint slotIdx,
    jstring jprompt,
    jint max_tokens,
    jfloat temperature,
    jboolean json_stop_mode
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    ModelSlot& slot = g_slots[clamp_slot(slotIdx)];
    const std::string prompt = jstring_to_std(env, jprompt);
    const std::string out = run_generation_locked(slot, prompt, max_tokens, temperature, json_stop_mode == JNI_TRUE);
    return std_to_jstring(env, out);
}

JNIEXPORT jstring JNICALL
Java_com_nazif_statuslocal_LocalLlamaPlugin_nativeBenchmarkSlot(
    JNIEnv* env,
    jobject /* thiz */,
    jint slotIdx,
    jint gen_tokens
) {
    std::lock_guard<std::mutex> lock(g_mutex);
    ModelSlot& slot = g_slots[clamp_slot(slotIdx)];
    if (!slot.model || !slot.ctx || !slot.vocab) {
        return std_to_jstring(env, "{\"error\":\"Model slot is not loaded\"}");
    }

    // Clear KV cache so benchmark measures cold prefill + decode cleanly
    llama_memory_clear(llama_get_memory(slot.ctx), true);
    slot.cached_tokens.clear();

    std::vector<std::string> roles = { "system", "user" };
    std::vector<std::string> contents = {
        "You are a concise, natural friend texting back.",
        "Hey! Tell me a short story about walking through a neon city after rain in three sentences."
    };
    const std::string prompt = apply_model_template(slot.model, slot.loaded_path, roles, contents);

    double ttft_ms = 0.0, prefill_tps = 0.0, decode_tps = 0.0;
    const int n_gen = gen_tokens > 8 ? gen_tokens : 64;
    const std::string sample = run_generation_locked(
        slot, prompt, n_gen, 0.7f, false, &ttft_ms, &prefill_tps, &decode_tps
    );
    const double rss_mb = read_rss_mb();

    std::ostringstream oss;
    oss << "{"
        << "\"ttftMs\":" << ttft_ms << ","
        << "\"prefillTps\":" << prefill_tps << ","
        << "\"decodeTps\":" << decode_tps << ","
        << "\"rssMb\":" << rss_mb << ","
        << "\"loadMs\":" << slot.last_load_ms << ","
        << "\"nGpuLayers\":" << slot.n_gpu_layers << ","
        << "\"sampleChars\":" << sample.size()
        << "}";
    return std_to_jstring(env, oss.str());
}

} // extern "C"
