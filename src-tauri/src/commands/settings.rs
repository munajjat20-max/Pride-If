use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use tauri::State;

use crate::ai::engine::{fetch_http_models, test_http_endpoint};
use crate::ai::image_gen::get_image_engine_status as build_image_status;
use crate::error::{AppError, AppResult};
use crate::models::{DiscoveredModelFile, EngineSettings, ImageEngineStatus, ModelStatus};
use crate::state::AppState;

#[tauri::command]
pub fn get_engine_settings(state: State<'_, AppState>) -> AppResult<EngineSettings> {
    let guard = state.settings.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    Ok(guard.clone())
}

#[tauri::command]
pub fn save_engine_settings(
    state: State<'_, AppState>,
    settings: EngineSettings,
) -> AppResult<ModelStatus> {
    let mut clean = settings;
    clean.temperature = clean.temperature.clamp(0.0, 2.0);
    clean.n_ctx = clean.n_ctx.clamp(512, 32768);
    state.save_settings_to_disk(&clean)?;
    {
        let mut guard = state.settings.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        *guard = clean.clone();
    }
    Ok(compute_status(&state, &clean))
}

#[tauri::command]
pub fn get_model_status(state: State<'_, AppState>) -> AppResult<ModelStatus> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();
    Ok(compute_status(&state, &settings))
}

#[tauri::command]
pub fn test_local_http(state: State<'_, AppState>) -> AppResult<String> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();
    match test_http_endpoint(&settings) {
        Ok((msg, ms)) => {
            state.record_telemetry("local_http", Some(ms), None);
            Ok(msg)
        }
        Err(e) => {
            state.record_telemetry("http_fallback", None, Some(e.clone()));
            Err(AppError::Engine(e))
        }
    }
}

#[tauri::command]
pub fn fetch_local_http_models(state: State<'_, AppState>) -> AppResult<Vec<String>> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();
    fetch_http_models(&settings).map_err(AppError::Engine)
}

#[tauri::command]
pub fn scan_local_models(
    state: State<'_, AppState>,
    custom_dir: Option<String>,
) -> AppResult<Vec<DiscoveredModelFile>> {
    let mut roots: Vec<PathBuf> = vec![
        state.models_dir.clone(),
        PathBuf::from("/sdcard/status-models"),
        PathBuf::from("/storage/emulated/0/status-models"),
        PathBuf::from("/storage/emulated/0/Download"),
    ];
    if let Some(dir) = custom_dir.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        roots.insert(0, PathBuf::from(dir));
    }
    if let Ok(home) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        roots.push(PathBuf::from(home).join("Documents").join("status-models"));
    }

    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let Some(ext) = path.extension().and_then(|s| s.to_str()).map(|s| s.to_ascii_lowercase()) else {
                    continue;
                };
                if !matches!(ext.as_str(), "gguf" | "safetensors" | "ckpt" | "pt" | "bin") {
                    continue;
                }
                let path_str = path.to_string_lossy().to_string();
                if !seen.insert(path_str.clone()) {
                    continue;
                }
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("model")
                    .to_string();
                let lower_name = name.to_ascii_lowercase();
                let kind = if ext == "gguf" {
                    "gguf"
                } else if lower_name.contains("lora") || lower_name.contains("lcm") {
                    "lora"
                } else {
                    "sd_model"
                };
                let size_mb = entry
                    .metadata()
                    .map(|m| ((m.len() as f64) / (1024.0 * 1024.0) * 10.0).round() / 10.0)
                    .unwrap_or(0.0);
                found.push(DiscoveredModelFile {
                    name,
                    path: path_str,
                    kind: kind.to_string(),
                    size_mb,
                });
            }
        }
    }
    found.sort_by(|a, b| a.kind.cmp(&b.kind).then(a.name.cmp(&b.name)));
    Ok(found)
}

#[tauri::command]
pub fn get_image_engine_status(state: State<'_, AppState>) -> AppResult<ImageEngineStatus> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();
    Ok(build_image_status(&settings))
}

fn compute_status(state: &AppState, s: &EngineSettings) -> ModelStatus {
    let embedded = crate::ai::local_gguf::is_embedded_enabled();
    let img_enabled = cfg!(feature = "local-image");
    let gguf_exists = !s.gguf_model_path.trim().is_empty() && Path::new(s.gguf_model_path.trim()).exists();
    let sd_exists = !s.sd_model_path.trim().is_empty() && Path::new(s.sd_model_path.trim()).exists();
    let sd_lora_exists = !s.sd_lora_path.trim().is_empty() && Path::new(s.sd_lora_path.trim()).exists();

    let (resident_engine, last_source, last_latency_ms, last_error) = state
        .coordinator
        .lock()
        .map(|c| {
            (
                c.label().to_string(),
                c.last_source.clone(),
                c.last_latency_ms,
                c.last_error.clone(),
            )
        })
        .unwrap_or_else(|_| ("unloaded".into(), "offline_sim".into(), None, None));

    match s.mode.as_str() {
        "local_http" => ModelStatus {
            mode: "local_http".into(),
            badge_text: if last_source == "http_fallback" {
                "HTTP Fallback".into()
            } else {
                "HTTP LLM".into()
            },
            dot_color: if last_source == "http_fallback" {
                "amber".into()
            } else {
                "green".into()
            },
            detail: format!(
                "Endpoint: {} | Model: {} | n_ctx {} | temp {:.2}",
                s.local_http_url, s.local_http_model, s.n_ctx, s.temperature
            ),
            embedded_feature_enabled: embedded,
            image_feature_enabled: img_enabled,
            resident_engine,
            last_source,
            last_latency_ms,
            last_error,
            models_dir: state.models_dir.to_string_lossy().to_string(),
            gguf_exists,
            sd_exists,
            sd_lora_exists,
        },
        "embedded_gguf" => ModelStatus {
            mode: "embedded_gguf".into(),
            badge_text: if embedded && gguf_exists {
                "1.7B Ready".into()
            } else {
                "GGUF Hook".into()
            },
            dot_color: if embedded && gguf_exists {
                "purple".into()
            } else {
                "amber".into()
            },
            detail: if embedded {
                format!("Embedded GGUF: {} (exists: {})", s.gguf_model_path, gguf_exists)
            } else {
                "Native JNI bridge is active on Android APK builds. On desktop, falling back to offline_sim.".into()
            },
            embedded_feature_enabled: embedded,
            image_feature_enabled: img_enabled,
            resident_engine,
            last_source,
            last_latency_ms,
            last_error,
            models_dir: state.models_dir.to_string_lossy().to_string(),
            gguf_exists,
            sd_exists,
            sd_lora_exists,
        },
        _ => ModelStatus {
            mode: "offline_sim".into(),
            badge_text: "Offline Sim".into(),
            dot_color: "green".into(),
            detail: "Deterministic local narrative & memory engine active (zero downloads needed).".into(),
            embedded_feature_enabled: embedded,
            image_feature_enabled: img_enabled,
            resident_engine,
            last_source,
            last_latency_ms,
            last_error,
            models_dir: state.models_dir.to_string_lossy().to_string(),
            gguf_exists,
            sd_exists,
            sd_lora_exists,
        },
    }
}


#[tauri::command]
pub fn pick_gguf_model(state: State<'_, AppState>) -> AppResult<crate::ai::local_gguf::PickedModelResult> {
    let picked = crate::ai::local_gguf::pick_gguf_model().map_err(AppError::Engine)?;
    // Persist the picked path immediately into settings.json
    let mut settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    settings.gguf_model_path = picked.path.clone();
    if settings.mode != "embedded_gguf" {
        settings.mode = "embedded_gguf".to_string();
    }
    let json = serde_json::to_string_pretty(&*settings)
        .map_err(|e| AppError::Engine(format!("Serialize settings failed: {e}")))?;
    let path = state.data_dir.join("settings.json");
    let _ = std::fs::write(path, json);
    Ok(picked)
}

#[tauri::command]
pub fn load_embedded_gguf(state: State<'_, AppState>) -> AppResult<ModelStatus> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();
    let gguf_path = settings.gguf_model_path.trim().to_string();
    if gguf_path.is_empty() {
        return Err(AppError::Engine("Pick or enter a GGUF model path first.".into()));
    }
    let loaded = crate::ai::local_gguf::load_model(&gguf_path, settings.n_ctx, 4)
        .map_err(AppError::Engine)?;
    if !loaded {
        return Err(AppError::Engine(format!("Failed to load GGUF model: {gguf_path}")));
    }
    if let Ok(mut coord) = state.coordinator.lock() {
        let label = std::path::Path::new(&gguf_path)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "gguf".to_string());
        coord.set_llm_loaded(&label);
    }
    Ok(compute_status(&state, &settings))
}

#[tauri::command]
pub fn unload_embedded_gguf(state: State<'_, AppState>) -> AppResult<ModelStatus> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();
    let _ = crate::ai::local_gguf::unload_model();
    if let Ok(mut coord) = state.coordinator.lock() {
        coord.set_unloaded();
    }
    Ok(compute_status(&state, &settings))
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PlayerPersona {
    pub name: String,
    pub handle: String,
    pub gender_type: String,
    pub behavior: String,
    pub description: String,
    pub starting_followers: i64,
}

impl Default for PlayerPersona {
    fn default() -> Self {
        Self {
            name: "You".to_string(),
            handle: "player".to_string(),
            gender_type: "Male".to_string(),
            behavior: "Calm, sharp, observant".to_string(),
            description: "Just arrived and already getting noticed.".to_string(),
            starting_followers: 1500,
        }
    }
}

#[tauri::command]
pub fn get_player_persona(state: State<'_, AppState>) -> AppResult<PlayerPersona> {
    let path = state.data_dir.join("player_persona.json");
    if let Ok(raw) = std::fs::read_to_string(&path) {
        if let Ok(p) = serde_json::from_str::<PlayerPersona>(&raw) {
            return Ok(p);
        }
    }
    Ok(PlayerPersona::default())
}

#[tauri::command]
pub fn save_player_persona(state: State<'_, AppState>, persona: PlayerPersona) -> AppResult<PlayerPersona> {
    let clean = PlayerPersona {
        name: if persona.name.trim().is_empty() { "You".into() } else { persona.name.trim().to_string() },
        handle: persona.handle.trim().trim_start_matches('@').to_string(),
        gender_type: if persona.gender_type.trim().is_empty() { "Male".into() } else { persona.gender_type.trim().to_string() },
        behavior: persona.behavior.trim().to_string(),
        description: persona.description.trim().to_string(),
        starting_followers: persona.starting_followers.max(0),
    };
    let path = state.data_dir.join("player_persona.json");
    let json = serde_json::to_string_pretty(&clean)
        .map_err(|e| AppError::Engine(format!("Serialize persona failed: {e}")))?;
    std::fs::write(path, json)
        .map_err(|e| AppError::Engine(format!("Save persona failed: {e}")))?;
    Ok(clean)
}