//! Optional embedded GGUF backend hook.
//!
//! Default CI APK builds compile without `--features local-llm` so cross-compilation
//! does not require Android NDK `libclang`/CMake inside GitHub Actions.
//! When ready to embed `Qwen3-1.7B-abliterated` (`Q4_K_M`) directly in Rust:
//! 1. Uncomment `llama-cpp-2` in `src-tauri/Cargo.toml`.
//! 2. Compile with `--features local-llm` and NDK toolchain flags.
//! 3. Implement `LlamaSession` below using `qwen_template::build_qwen3_non_thinking_prompt`
//!    and the GBNF constants in `ai::grammars`.

use crate::models::EngineSettings;

pub fn is_embedded_enabled() -> bool {
    cfg!(feature = "local-llm")
}

pub fn generate_with_embedded_gguf(
    settings: &EngineSettings,
    _system_prompt: &str,
    _user_prompt: &str,
    _grammar_gbnf: &str,
    _max_tokens: u32,
) -> Result<String, String> {
    if !is_embedded_enabled() {
        return Err("Built without --features local-llm".to_string());
    }
    if settings.gguf_model_path.trim().is_empty() {
        return Err("GGUF model path is empty".to_string());
    }
    if !std::path::Path::new(settings.gguf_model_path.trim()).exists() {
        return Err(format!("GGUF file not found: {}", settings.gguf_model_path.trim()));
    }
    Err("Embedded llama-cpp-2 session not linked yet; wire LlamaModel/LlamaContext here after uncommenting llama-cpp-2 in Cargo.toml.".to_string())
}
