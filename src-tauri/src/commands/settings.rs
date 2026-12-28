use tauri::State;

use crate::ai::engine::test_http_endpoint;
use crate::error::{AppError, AppResult};
use crate::models::{EngineSettings, ModelStatus};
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
    state.save_settings_to_disk(&settings)?;
    {
        let mut guard = state.settings.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        *guard = settings.clone();
    }
    Ok(compute_status(&settings))
}

#[tauri::command]
pub fn get_model_status(state: State<'_, AppState>) -> AppResult<ModelStatus> {
    let guard = state.settings.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    Ok(compute_status(&guard))
}

#[tauri::command]
pub fn test_local_http(state: State<'_, AppState>) -> AppResult<String> {
    let settings = state.settings.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?.clone();
    test_http_endpoint(&settings).map_err(AppError::Engine)
}

fn compute_status(s: &EngineSettings) -> ModelStatus {
    let embedded = cfg!(feature = "local-llm");
    match s.mode.as_str() {
        "local_http" => ModelStatus {
            mode: "local_http".into(),
            badge_text: "HTTP LLM".into(),
            dot_color: "green".into(),
            detail: format!("Target: {} ({})", s.local_http_url, s.local_http_model),
            embedded_feature_enabled: embedded,
        },
        "embedded_gguf" => ModelStatus {
            mode: "embedded_gguf".into(),
            badge_text: if embedded { "1.7B Ready" } else { "Stub Mode" }.into(),
            dot_color: if embedded { "purple" } else { "amber" }.into(),
            detail: if embedded {
                format!("Embedded GGUF: {}", s.gguf_model_path)
            } else {
                "Built without --features local-llm; using offline sim fallback.".into()
            },
            embedded_feature_enabled: embedded,
        },
        _ => ModelStatus {
            mode: "offline_sim".into(),
            badge_text: "Offline Sim".into(),
            dot_color: "green".into(),
            detail: "Deterministic local narrative & memory engine active (zero downloads needed).".into(),
            embedded_feature_enabled: embedded,
        },
    }
}
