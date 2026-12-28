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
    let embedded = cfg!(feature = "local-llm");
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
                "Paths saved. Default CI APK omits --features local-llm; using offline sim fallback until built with NDK libclang/CMake.".into()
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
