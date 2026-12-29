//! Dual-slot embedded GGUF backend bridge over a Tauri v2 Android mobile plugin
//! (`com.nazif.statuslocal.LocalLlamaPlugin` -> JNI `libllama_jni.so` -> `llama.cpp`).
//!
//! Slot 0 = Character Chat Model (primary)
//! Slot 1 = Story Director Model (optional; if unconfigured, Story tasks reuse Slot 0)

use serde::{Deserialize, Serialize};

use crate::models::EngineSettings;

pub const SLOT_CHAT: u8 = 0;
pub const SLOT_STORY: u8 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedModelResult {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BenchmarkResult {
    pub ttft_ms: f64,
    pub prefill_tps: f64,
    pub decode_tps: f64,
    pub rss_mb: f64,
    pub load_ms: i64,
    pub n_gpu_layers: i32,
    pub sample_chars: usize,
    #[serde(default)]
    pub error: Option<String>,
}

#[cfg(target_os = "android")]
mod mobile {
    use std::sync::OnceLock;

    use serde::Deserialize;
    use serde_json::json;
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::Wry;

    use super::{BenchmarkResult, PickedModelResult};

    static PLUGIN_HANDLE: OnceLock<PluginHandle<Wry>> = OnceLock::new();

    #[derive(Deserialize)]
    struct LoadRes {
        loaded: bool,
    }

    #[derive(Deserialize)]
    struct GenRes {
        text: String,
    }

    #[derive(Deserialize)]
    struct BenchRaw {
        json: String,
    }

    pub fn init_plugin() -> TauriPlugin<Wry> {
        Builder::new("local-llama")
            .setup(|_app, api| {
                let handle =
                    api.register_android_plugin("com.nazif.statuslocal", "LocalLlamaPlugin")?;
                let _ = PLUGIN_HANDLE.set(handle);
                Ok(())
            })
            .build()
    }

    fn handle() -> Result<&'static PluginHandle<Wry>, String> {
        PLUGIN_HANDLE
            .get()
            .ok_or_else(|| "LocalLlamaPlugin is not initialized".to_string())
    }

    pub fn pick_gguf_model() -> Result<PickedModelResult, String> {
        handle()?
            .run_mobile_plugin("pickGgufModel", json!({}))
            .map_err(|e| format!("SAF picker failed: {e}"))
    }

    pub fn load_slot(
        slot: u8,
        path: &str,
        n_ctx: u32,
        n_threads: u32,
        n_gpu_layers: u32,
    ) -> Result<bool, String> {
        let res: LoadRes = handle()?
            .run_mobile_plugin(
                "loadModel",
                json!({
                    "slot": slot,
                    "path": path,
                    "nCtx": n_ctx.clamp(512, 8192),
                    "nThreads": n_threads.clamp(1, 8),
                    "nGpuLayers": n_gpu_layers.min(99),
                }),
            )
            .map_err(|e| format!("{e}"))?;
        Ok(res.loaded)
    }

    pub fn generate_chat_slot(
        slot: u8,
        roles: &[String],
        contents: &[String],
        max_tokens: u32,
        temperature: f32,
        json_stop: bool,
    ) -> Result<String, String> {
        let res: GenRes = handle()?
            .run_mobile_plugin(
                "generateChat",
                json!({
                    "slot": slot,
                    "roles": roles,
                    "contents": contents,
                    "maxTokens": max_tokens.clamp(16, 1024),
                    "temperature": temperature.clamp(0.0, 1.5),
                    "jsonStop": json_stop,
                }),
            )
            .map_err(|e| format!("generateChat failed: {e}"))?;
        if res.text.trim().is_empty() {
            return Err("Native LLM returned empty output".to_string());
        }
        Ok(res.text)
    }

    pub fn generate_slot(
        slot: u8,
        prompt: &str,
        max_tokens: u32,
        temperature: f32,
        json_stop: bool,
    ) -> Result<String, String> {
        let res: GenRes = handle()?
            .run_mobile_plugin(
                "generate",
                json!({
                    "slot": slot,
                    "prompt": prompt,
                    "maxTokens": max_tokens.clamp(16, 1024),
                    "temperature": temperature.clamp(0.0, 1.5),
                    "jsonStop": json_stop,
                }),
            )
            .map_err(|e| format!("generate failed: {e}"))?;
        if res.text.trim().is_empty() {
            return Err("Native LLM returned empty output".to_string());
        }
        Ok(res.text)
    }

    pub fn benchmark_slot(slot: u8, gen_tokens: u32) -> Result<BenchmarkResult, String> {
        let raw: BenchRaw = handle()?
            .run_mobile_plugin(
                "benchmark",
                json!({ "slot": slot, "genTokens": gen_tokens.clamp(16, 128) }),
            )
            .map_err(|e| format!("benchmark failed: {e}"))?;
        serde_json::from_str::<BenchmarkResult>(&raw.json)
            .map_err(|e| format!("Invalid benchmark JSON: {e} ({})", raw.json))
    }

    pub fn cancel_generation() -> Result<(), String> {
        let _: serde_json::Value = handle()?
            .run_mobile_plugin("cancelGeneration", json!({}))
            .map_err(|e| format!("cancelGeneration failed: {e}"))?;
        Ok(())
    }

    pub fn unload_slot(slot: u8) -> Result<(), String> {
        let _: serde_json::Value = handle()?
            .run_mobile_plugin("unloadModel", json!({ "slot": slot }))
            .map_err(|e| format!("unloadModel failed: {e}"))?;
        Ok(())
    }
}

#[cfg(not(target_os = "android"))]
mod mobile {
    use tauri::plugin::{Builder, TauriPlugin};
    use tauri::Wry;

    use super::{BenchmarkResult, PickedModelResult};

    pub fn init_plugin() -> TauriPlugin<Wry> {
        Builder::new("local-llama").build()
    }

    pub fn pick_gguf_model() -> Result<PickedModelResult, String> {
        Err("SAF GGUF picker is only available on Android. Use Scan Disk or paste a path on desktop.".to_string())
    }

    pub fn load_slot(
        _slot: u8,
        _path: &str,
        _n_ctx: u32,
        _n_threads: u32,
        _n_gpu_layers: u32,
    ) -> Result<bool, String> {
        Err("Native JNI llama.cpp bridge is only active in Android APK builds.".to_string())
    }

    pub fn generate_chat_slot(
        _slot: u8,
        _roles: &[String],
        _contents: &[String],
        _max_tokens: u32,
        _temperature: f32,
        _json_stop: bool,
    ) -> Result<String, String> {
        Err("Native JNI llama.cpp bridge is only active in Android APK builds.".to_string())
    }

    pub fn generate_slot(
        _slot: u8,
        _prompt: &str,
        _max_tokens: u32,
        _temperature: f32,
        _json_stop: bool,
    ) -> Result<String, String> {
        Err("Native JNI llama.cpp bridge is only active in Android APK builds.".to_string())
    }

    pub fn benchmark_slot(_slot: u8, _gen_tokens: u32) -> Result<BenchmarkResult, String> {
        Err("On-device benchmark is only available in Android APK builds.".to_string())
    }

    pub fn cancel_generation() -> Result<(), String> {
        Ok(())
    }

    pub fn unload_slot(_slot: u8) -> Result<(), String> {
        Ok(())
    }
}

pub fn init_plugin() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    mobile::init_plugin()
}

pub fn is_embedded_enabled() -> bool {
    cfg!(target_os = "android") || cfg!(feature = "local-llm")
}

pub fn pick_gguf_model() -> Result<PickedModelResult, String> {
    mobile::pick_gguf_model()
}

pub fn load_slot(
    slot: u8,
    path: &str,
    n_ctx: u32,
    n_threads: u32,
    n_gpu_layers: u32,
) -> Result<bool, String> {
    if path.trim().is_empty() {
        return Err("GGUF model path is empty".to_string());
    }
    mobile::load_slot(slot, path.trim(), n_ctx, n_threads, n_gpu_layers)
}

pub fn load_model(path: &str, n_ctx: u32, n_threads: u32) -> Result<bool, String> {
    load_slot(SLOT_CHAT, path, n_ctx, n_threads, 0)
}

pub fn unload_slot(slot: u8) -> Result<(), String> {
    mobile::unload_slot(slot)
}

pub fn unload_model() -> Result<(), String> {
    let _ = mobile::unload_slot(SLOT_CHAT);
    mobile::unload_slot(SLOT_STORY)
}

pub fn benchmark_slot(slot: u8, gen_tokens: u32) -> Result<BenchmarkResult, String> {
    mobile::benchmark_slot(slot, gen_tokens)
}

pub fn cancel_generation() -> Result<(), String> {
    mobile::cancel_generation()
}

/// Resolves which slot + model path to use for a Story task vs a Chat task.
/// If the user configured only 1 model (`gguf_model_path`), both roles share Slot 0.
/// If the user configured 2 models (`gguf_model_path` + `story_gguf_model_path`), Story tasks run on Slot 1.
fn resolve_slot_and_path(settings: &EngineSettings, for_story: bool) -> Result<(u8, &str, bool), String> {
    let story_path = settings.story_gguf_model_path.trim();
    let chat_path = settings.gguf_model_path.trim();
    if for_story && !story_path.is_empty() && std::path::Path::new(story_path).exists() {
        let unload_after = settings.residency_mode == "memory_saving";
        return Ok((SLOT_STORY, story_path, unload_after));
    }
    if chat_path.is_empty() {
        return Err("No GGUF model selected. Pick and load a model in Models & Settings.".to_string());
    }
    if !std::path::Path::new(chat_path).exists() {
        return Err(format!("GGUF file not found: {chat_path}"));
    }
    Ok((SLOT_CHAT, chat_path, false))
}

/// Runs a multi-turn chat completion using the loaded GGUF's own embedded chat template
/// (works across Qwen3, Spark 4B, Llama 3, Gemma, Mistral, etc.).
pub fn generate_chat_with_embedded_gguf_temp(
    settings: &EngineSettings,
    roles: &[String],
    contents: &[String],
    max_tokens: u32,
    json_stop: bool,
    for_story: bool,
    temperature_override: Option<f32>,
) -> Result<String, String> {
    if !is_embedded_enabled() {
        return Err("Native JNI bridge is Android-only.".to_string());
    }
    let (slot, path, unload_after) = resolve_slot_and_path(settings, for_story)?;
    let threads = settings.n_threads.clamp(1, 8);
    let _ = mobile::load_slot(slot, path, settings.n_ctx, threads, settings.n_gpu_layers)?;
    let temp = temperature_override.unwrap_or(settings.temperature).clamp(0.0, 1.5);
    let res = mobile::generate_chat_slot(
        slot,
        roles,
        contents,
        max_tokens,
        temp,
        json_stop,
    );
    if unload_after {
        let _ = mobile::unload_slot(slot);
    }
    res
}

pub fn generate_chat_with_embedded_gguf(
    settings: &EngineSettings,
    roles: &[String],
    contents: &[String],
    max_tokens: u32,
    json_stop: bool,
    for_story: bool,
) -> Result<String, String> {
    generate_chat_with_embedded_gguf_temp(settings, roles, contents, max_tokens, json_stop, for_story, None)
}

pub fn generate_with_embedded_gguf(
    settings: &EngineSettings,
    system_prompt: &str,
    user_prompt: &str,
    _grammar_gbnf: &str,
    max_tokens: u32,
) -> Result<String, String> {
    let roles = vec!["system".to_string(), "user".to_string()];
    let contents = vec![system_prompt.to_string(), user_prompt.to_string()];
    generate_chat_with_embedded_gguf(settings, &roles, &contents, max_tokens, true, false)
}

pub fn generate_story_with_embedded_gguf_ex(
    settings: &EngineSettings,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
    json_stop: bool,
    temperature_override: Option<f32>,
) -> Result<String, String> {
    let roles = vec!["system".to_string(), "user".to_string()];
    let contents = vec![system_prompt.to_string(), user_prompt.to_string()];
    generate_chat_with_embedded_gguf_temp(settings, &roles, &contents, max_tokens, json_stop, true, temperature_override)
}

pub fn generate_story_with_embedded_gguf(
    settings: &EngineSettings,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
    json_stop: bool,
) -> Result<String, String> {
    generate_story_with_embedded_gguf_ex(settings, system_prompt, user_prompt, max_tokens, json_stop, None)
}

pub fn generate_with_prebuilt_prompt(
    settings: &EngineSettings,
    prompt: &str,
    max_tokens: u32,
) -> Result<String, String> {
    if !is_embedded_enabled() {
        return Err("Native JNI bridge is Android-only.".to_string());
    }
    let (slot, path, _) = resolve_slot_and_path(settings, false)?;
    let threads = settings.n_threads.clamp(1, 8);
    let _ = mobile::load_slot(slot, path, settings.n_ctx, threads, settings.n_gpu_layers)?;
    mobile::generate_slot(slot, prompt, max_tokens, settings.temperature, false)
}
