use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;

use crate::ai::coordinator::ModelCoordinator;
use crate::error::AppResult;
use crate::models::EngineSettings;

pub struct ActiveStory {
    pub story_id: String,
    pub db_path: PathBuf,
    pub conn: Connection,
}

pub struct AppState {
    pub data_dir: PathBuf,
    pub stories_dir: PathBuf,
    pub models_dir: PathBuf,
    pub settings_path: PathBuf,
    pub active: Mutex<Option<ActiveStory>>,
    pub settings: Mutex<EngineSettings>,
    pub coordinator: Mutex<ModelCoordinator>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> AppResult<Self> {
        let stories_dir = data_dir.join("stories");
        let models_dir = data_dir.join("models");
        fs::create_dir_all(&stories_dir)?;
        fs::create_dir_all(&models_dir)?;
        let settings_path = data_dir.join("settings.json");
        let settings = load_settings(&settings_path);
        Ok(Self {
            data_dir,
            stories_dir,
            models_dir,
            settings_path,
            active: Mutex::new(None),
            settings: Mutex::new(settings),
            coordinator: Mutex::new(ModelCoordinator::default()),
        })
    }

    pub fn story_dir(&self, story_id: &str) -> PathBuf {
        self.stories_dir.join(story_id)
    }

    pub fn story_db_path(&self, story_id: &str) -> PathBuf {
        self.story_dir(story_id).join("story.db")
    }

    pub fn story_assets_dir(&self, story_id: &str) -> PathBuf {
        self.story_dir(story_id).join("assets")
    }

    pub fn checkpoints_dir(&self, story_id: &str) -> PathBuf {
        self.story_dir(story_id).join("checkpoints")
    }

    pub fn save_settings_to_disk(&self, s: &EngineSettings) -> AppResult<()> {
        let json = serde_json::to_string_pretty(s)?;
        fs::write(&self.settings_path, json)?;
        Ok(())
    }

    pub fn record_telemetry(&self, source: &str, latency_ms: Option<u64>, err: Option<String>) {
        if let Ok(mut coord) = self.coordinator.lock() {
            coord.record_call(source, latency_ms, err);
        }
    }
}

fn load_settings(path: &Path) -> EngineSettings {
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(parsed) = serde_json::from_str::<EngineSettings>(&raw) {
            return parsed;
        }
    }
    EngineSettings::default()
}
