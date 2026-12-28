# Changelog

## [1.0.0] - 2026-12-28
### Added
- Complete Tauri v2 + Rust + React/TypeScript/Tailwind mobile-first dark UI inspired by Threads.
- All 8 screens: Home Hub (electric blue `+ Create your own` pill), Story Builder (`Male` / `Female` / `Non-binary` / `Custom` gender type reveal + `Create my character` / `Blank slate` toggle), Social Feed (vertical reply connector, Event pill, `+` compose), Arc Progress (objective %, beat diamond track, alternate paths, story recap), Messages Inbox (Online/Busy/Asleep status indicators), Open DM Chat Thread (inline private memory saved dividers, time-nudge), Notifications (All/Mentions/Replies/Gossip filter pills), and Profile with Memory Inspector.
- Per-story SQLite database (`rusqlite` bundled with FTS5 + sync triggers + WAL mode).
- Full ISO fictional calendar & minute-precision clock (`chrono`) with narrative time blocks, weather rollover, and weekday/weekend NPC schedules (`Student`, `Night Owl`, `Athlete`, `Early Bird`, `Always Online`).
- 4-layer per-character memory system with hybrid recency/importance/relevance/salience decay scoring, epistemic isolation (`public`, `private_pair`, `witnessed`, `rumor`), superseding history, Sleep Consolidation, and Blank Slate inferred profiling.
- Atomic `VACUUM INTO` checkpoints + Undo Last Turn + portable `.statuspack` ZIP export/import.
- Three pluggable AI engine modes:
  1. `offline_sim` (default — runs immediately out of the box with zero downloads)
  2. `local_http` (connects to local OpenAI-compatible `llama-server` / LM Studio / Ollama endpoint with Qwen3 non-thinking hint)
  3. `embedded_gguf` (feature-gated `local-llm` module scaffold for `llama-cpp-2` + GBNF grammars + invariant empty `<think>\n\n</think>\n` ChatML prefix).
- GitHub Actions workflows for Android `arm64-v8a` APK compilation (with 16 KB ELF page-size alignment patch & optional keystore signing) and desktop CI checks.
