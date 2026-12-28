# Status Local (`v1.0.0`)

An offline-first **Status-style social narrative simulator** built with **Rust + Tauri v2 + React/TypeScript + Tailwind CSS + SQLite (FTS5)** featuring a Threads-inspired dark UI, fictional calendar & clock, NPC daily routines, epistemic memory isolation, checkpoints, and `.statuspack` scenario sharing.

## Push to GitHub → Get Your Android APK

1. Create a new GitHub repository and push this entire folder.
2. Go to the **Actions** tab → **Build Android APK** workflow.
3. Every push to `main` (or manual **Run workflow**) builds `aarch64` (arm64-v8a) APK via Tauri v2 + Android NDK with **16 KB ELF page-size alignment** (`-Wl,-z,max-page-size=16384` and `useLegacyPackaging = false`).
4. Download the artifact **`StatusLocal-v1.0.0-apk`** (contains the installable `.apk`).

### Optional Release Keystore Signing (GitHub Secrets)
By default the workflow builds a ready-to-install debug APK (no secrets required). To build a signed release APK, add these repository secrets:
- `ANDROID_KEYSTORE_BASE64` — base64-encoded `.jks` / `.keystore`
- `ANDROID_KEYSTORE_PASSWORD`
- `ANDROID_KEY_ALIAS`
- `ANDROID_KEY_PASSWORD`

## AI Engine Modes (Built Into Settings)

1. **Offline Simulation Engine (`offline_sim`, default):** Deterministic local persona/schedule/event simulator wired to real SQLite state, clocks, relationships, rumors, and memory retrieval—so the APK works immediately with zero model setup.
2. **Local HTTP Server (`local_http`):** Point the app to a local OpenAI-compatible `/v1/chat/completions` endpoint running `Qwen3-1.7B-abliterated` (for example `llama-server` inside Termux on-device at `http://127.0.0.1:8080/v1/chat/completions`, or LM Studio on your laptop LAN). Uses non-thinking hints and JSON validation/clamping.
3. **Embedded GGUF (`--features local-llm`):** The raw Qwen3 ChatML builder (`ai/qwen_template.rs` with invariant empty `<think>\n\n</think>\n` prefix to avoid KV-cache invalidation), GBNF grammars (`ai/grammars.rs`), and `llama-cpp-2` adapter hook (`ai/engine.rs`) are kept behind the optional `local-llm` Cargo feature so default GitHub Actions APK builds stay fast and reliable without NDK/bindgen fragility. To embed `llama-cpp-2` directly into the APK later, enable `--features local-llm` with `LIBCLANG_PATH` and Android NDK CMake toolchain configured (see `src-tauri/Cargo.toml`).

## Local Development

```bash
npm install
npm run dev           # UI preview
npm run build         # TypeScript + Vite production build
cargo test --manifest-path src-tauri/Cargo.toml
```

For Android locally:
```bash
rustup target add aarch64-linux-android
npx tauri android init
npx tauri android build --debug --target aarch64 --apk
```

Verify 16 KB ELF alignment:
```bash
llvm-objdump -p src-tauri/gen/android/app/build/intermediates/merged_native_libs/debug/out/lib/arm64-v8a/libstatus_local_lib.so | grep LOAD
# Expect: align 2**14
```
