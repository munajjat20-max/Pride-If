# Status Local (`v1.1.0`)

An offline-first **Status-style social narrative simulator** built with **Rust + Tauri v2 + React/TypeScript + Tailwind CSS + SQLite (FTS5)** featuring a Threads-inspired dark UI, fictional calendar & clock, NPC daily routines, epistemic memory isolation, auto-checkpoints, `.statuspack` scenario sharing, and open-model integration hooks.

## Push to GitHub -> Get Your Android APK

1. Extract `status-local-android-v1.1.0.zip`, `cd status-local`, and push to your GitHub repository (`main` branch).
2. Open **Actions -> Build Android APK**.
3. The workflow runs `npx tsc --noEmit`, initializes Tauri Android, patches `build.gradle.kts` (NDK r28 + 16 KB page-size alignment), adds `network_security_config.xml` (cleartext HTTP allowed for local LLM servers), builds `aarch64` APK, checks ELF alignment with `llvm-objdump`, and uploads **`StatusLocal-v1.1.0-apk`**.

### Optional Release Keystore Signing (GitHub Secrets)
- `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, `ANDROID_KEY_PASSWORD`.

## AI Engine Modes (Settings -> Models)

1. **Offline Sim (`offline_sim`, default):** Deterministic local persona, schedule, memory, and event engine that runs immediately with zero model downloads.
2. **Local HTTP (`local_http`):** Connects to any OpenAI-compatible `http://` `/v1/chat/completions` endpoint (no TLS compiled by default to avoid OpenSSL cross-compile failures on Android):
   - **Termux `llama-server` (on-device):** `http://127.0.0.1:8080/v1/chat/completions`
   - **LM Studio (LAN / Desktop):** `http://127.0.0.1:1234/v1/chat/completions`
   - **Ollama (LAN / Desktop):** `http://127.0.0.1:11434/v1/chat/completions`
   - Includes **Fetch Models** (`/v1/models`), API key field, `temperature` slider, `n_ctx` picker, automatic `<think>...</think>` stripping, HTTP 400/422 retry without `chat_template_kwargs`, JSON fallback retry at lower temp, and live telemetry/fallback reporting across every AI action.
3. **GGUF Hook (`embedded_gguf`):** Stores paths for `Qwen3-1.7B-abliterated` (`Q4_K_M`), `DreamShaper v8`, and `lcm-lora-sdv1-5`, with a built-in folder scanner (`Scan`). Native `llama-cpp-2` and `stable-diffusion.cpp` bindings remain gated behind `--features local-llm` / `--features local-image` (`ai/local_gguf.rs`, `ai/image_gen.rs`, `ai/coordinator.rs`) so default CI APK builds stay fast and clean.

## Automated Checks
```bash
npm install
npx tsc --noEmit
npm run build
cargo test --manifest-path src-tauri/Cargo.toml --lib
```
