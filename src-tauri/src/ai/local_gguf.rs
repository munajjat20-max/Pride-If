//! Loci-style embedded GGUF backend bridge over a Tauri v2 Android mobile plugin
//! (`com.nazif.statuslocal.LocalLlamaPlugin` -> JNI `libllama_jni.so` -> `llama.cpp`).
//!
//! On Android, the plugin is registered in `lib.rs` via `local_gguf::init_plugin()`.
//! On desktop targets (or when no GGUF model is loaded), calls fall back cleanly
//! to the deterministic `offline_sim` engine.

use serde::{Deserialize, Serialize};

use crate::ai::qwen_template::build_qwen3_non_thinking_prompt;
use crate::models::EngineSettings;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedModelResult {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
}

#[cfg(target_os = "android")]
mod mobile {
    use std::sync::OnceLock;

    use serde::Deserialize;
    use serde_json::json;
    use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
    use tauri::Wry;

    use super::PickedModelResult;

    static PLUGIN_HANDLE: OnceLock<PluginHandle<Wry>> = OnceLock::new();

    #[derive(Deserialize)]
    struct LoadRes {
        loaded: bool,
    }

    #[derive(Deserialize)]
    struct GenRes {
        text: String,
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

    pub fn load_model(path: &str, n_ctx: u32, n_threads: u32) -> Result<bool, String> {
        let res: LoadRes = handle()?
            .run_mobile_plugin(
                "loadModel",
                json!({
                    "path": path,
                    "nCtx": n_ctx.clamp(512, 8192),
                    "nThreads": n_threads.clamp(1, 8),
                }),
            )
            .map_err(|e| format!("loadModel failed: {e}"))?;
        Ok(res.loaded)
    }

    pub fn generate(prompt: &str, max_tokens: u32, temperature: f32) -> Result<String, String> {
        let res: GenRes = handle()?
            .run_mobile_plugin(
                "generate",
                json!({
                    "prompt": prompt,
                    "maxTokens": max_tokens.clamp(16, 1024),
                    "temperature": temperature.clamp(0.0, 1.5),
                }),
            )
            .map_err(|e| format!("generate failed: {e}"))?;
        if res.text.trim().is_empty() {
            return Err("Native LLM returned empty output".to_string());
        }
        Ok(res.text)
    }

    pub fn unload_model() -> Result<(), String> {
        let _: serde_json::Value = handle()?
            .run_mobile_plugin("unloadModel", json!({}))
            .map_err(|e| format!("unloadModel failed: {e}"))?;
        Ok(())
    }
}

#[cfg(not(target_os = "android"))]
mod mobile {
    use tauri::plugin::{Builder, TauriPlugin};
    use tauri::Wry;

    use super::PickedModelResult;

    pub fn init_plugin() -> TauriPlugin<Wry> {
        Builder::new("local-llama").build()
    }

    pub fn pick_gguf_model() -> Result<PickedModelResult, String> {
        Err("SAF GGUF picker is only available on Android. Use Scan Disk or paste a file path on desktop.".to_string())
    }

    pub fn load_model(_path: &str, _n_ctx: u32, _n_threads: u32) -> Result<bool, String> {
        Err("Native JNI llama.cpp bridge is only active in Android APK builds.".to_string())
    }

    pub fn generate(_prompt: &str, _max_tokens: u32, _temperature: f32) -> Result<String, String> {
        Err("Native JNI llama.cpp bridge is only active in Android APK builds.".to_string())
    }

    pub fn unload_model() -> Result<(), String> {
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

pub fn load_model(path: &str, n_ctx: u32, n_threads: u32) -> Result<bool, String> {
    if path.trim().is_empty() {
        return Err("GGUF model path is empty".to_string());
    }
    mobile::load_model(path.trim(), n_ctx, n_threads)
}

pub fn unload_model() -> Result<(), String> {
    mobile::unload_model()
}

pub fn generate_with_embedded_gguf(
    settings: &EngineSettings,
    system_prompt: &str,
    user_prompt: &str,
    _grammar_gbnf: &str,
    max_tokens: u32,
) -> Result<String, String> {
    let path = settings.gguf_model_path.trim();
    if path.is_empty() {
        return Err("GGUF model path is empty".to_string());
    }
    if !is_embedded_enabled() {
        return Err("Native JNI bridge is Android-only; falling back to offline_sim.".to_string());
    }
    if !std::path::Path::new(path).exists() {
        return Err(format!("GGUF file not found: {path}"));
    }

    // Ensure model is loaded (no-op in JNI if same path & n_ctx are already resident)
    let _ = mobile::load_model(path, settings.n_ctx, 4)?;
    let prompt = build_qwen3_non_thinking_prompt(system_prompt, user_prompt);
    mobile::generate(&prompt, max_tokens, settings.temperature)
}

pub fn generate_with_prebuilt_prompt(
    settings: &EngineSettings,
    prompt: &str,
    max_tokens: u32,
) -> Result<String, String> {
    let path = settings.gguf_model_path.trim();
    if path.is_empty() {
        return Err("GGUF model path is empty".to_string());
    }
    if !is_embedded_enabled() {
        return Err("Native JNI bridge is Android-only; falling back to offline_sim.".to_string());
    }
    if !std::path::Path::new(path).exists() {
        return Err(format!("GGUF file not found: {path}"));
    }
    let _ = mobile::load_model(path, settings.n_ctx, 4)?;
    mobile::generate(prompt, max_tokens, settings.temperature)
}