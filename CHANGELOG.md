# Changelog

## [1.1.0] - 2026-12-28
### Added
- Full `local_http` coverage across every AI path: `send_dm`, delayed wake-up DM replies (`clock.rs`), `create_post` NPC reactions, `reply_post` NPC author follow-ups, `trigger_event`, ambient time-jump posts, `generate_story_beats`, `evaluate_arc_progress`, `generate_day_reflection` (Sleep Consolidation), and `generate_blank_slate_profile`.
- 3-phase Mutex discipline across `create_post`, `reply_post`, `send_dm`, `trigger_event`, `advance_time`, and `create_story` so no SQLite lock is held during HTTP/LLM generation.
- Full model settings UI in `SettingsModelsScreen.tsx`: endpoint presets (`Termux :8080`, `LM Studio :1234`, `Ollama :11434`), `Fetch Models` (`/v1/models`), API key toggle, `temperature` slider, `n_ctx` picker, `Scan` local folders for `.gguf` / `.safetensors` / `.ckpt` files, `sd_lora_path` (`lcm-lora-sdv1-5`), file-exists indicators, and live telemetry readout (`last_source`, latency ms, last error).
- `ai/coordinator.rs` mutual-exclusion `ModelCoordinator`, `ai/local_gguf.rs` feature-gated GGUF hook, `ai/image_gen.rs` SD 1.5 + LCM-LoRA prompt compiler & readiness status, and expanded GBNF grammars (`POST_REPLY_GBNF`, `ARC_EVAL_GBNF`, `REFLECTION_GBNF`, `BLANK_SLATE_GBNF`).
- Centralized `sim/arcs.rs` beat progression with automatic `VACUUM INTO` checkpoints before advancing beats and `'beat'` notifications.
- Safe idempotent SQLite migration adding `beats.cinematic_prompt` and `assets` table for existing `v1.0.0` save DBs.
- Android `network_security_config.xml` + `INTERNET` permission patch in `.github/workflows/build-apk.yml` so local HTTP endpoints (`http://127.0.0.1` / LAN) work on Android 9+.
- `StoryBuilderScreen`: `auto_beats` toggle, difficulty pills, NPC private `secret_fact`, and starting follower presets.
- `ArcProgressScreen`: compiled SD 1.5 cinematic prompt preview + Copy button + real alternate-paths modal.
- `NotificationsScreen`: deep-link tap into the referenced feed post thread.
- `HomeScreen`: bell button opens the active story's Notifications tab directly.
- `ChatThreadScreen`: engine source / fallback note and inline `Wait +30m` / `Sleep -> 08:00` buttons when an NPC is asleep.

### Fixed
- `validate.rs`: strips `<think>...</think>` blocks and markdown code fences before JSON extraction so reasoning tokens cannot corrupt parsing.
- `ai/engine.rs`: retries once without `chat_template_kwargs` on HTTP 400/422 (LM Studio / Ollama compatibility), retries DM generation once at temperature `0.35` on invalid JSON, and normalizes `mood` enum values.
- `commands/checkpoints.rs`: `undo_last_turn` now removes paired turn messages/memories and refreshes `dm_threads.last_preview`.
- `desktop-check.yml` and `build-apk.yml`: added `npx tsc --noEmit` frontend typecheck gate.
- `build-apk.yml`: replaced `android-actions/setup-android@v3` (which failed calling removed legacy `sdkmanager tools` package) with direct `sdkmanager` invocation installing `platform-tools`, `platforms;android-35`, `build-tools;35.0.0`, and `ndk;28.0.12433566`, with `pipefail`-safe license acceptance and heredoc Gradle/Manifest patching.

## [1.0.0] - 2026-12-28
- Initial Tauri v2 + Rust + React/TS/Tailwind Android scaffold with 8 Threads-inspired screens, SQLite FTS5 4-layer memory engine, fictional ISO calendar & NPC schedules, checkpoints, and `.statuspack` export/import.
