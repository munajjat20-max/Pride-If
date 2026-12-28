/// Mutual-exclusion model residency state machine.
/// Keeps LLM and image generation contexts from overlapping in RAM on 12 GB Android devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResidentEngine {
    Unloaded,
    Llm,
    ImageGen,
}

pub struct ModelCoordinator {
    pub resident: ResidentEngine,
    pub active_model_label: String,
    pub last_source: String,
    pub last_latency_ms: Option<u64>,
    pub last_error: Option<String>,
}

impl Default for ModelCoordinator {
    fn default() -> Self {
        Self {
            resident: ResidentEngine::Unloaded,
            active_model_label: "none".to_string(),
            last_source: "offline_sim".to_string(),
            last_latency_ms: None,
            last_error: None,
        }
    }
}

impl ModelCoordinator {
    pub fn label(&self) -> &'static str {
        match self.resident {
            ResidentEngine::Unloaded => "unloaded",
            ResidentEngine::Llm => "llm_loaded",
            ResidentEngine::ImageGen => "image_loaded",
        }
    }

    pub fn is_llm_loaded(&self) -> bool {
        self.resident == ResidentEngine::Llm
    }

    pub fn transition_to(&mut self, next: ResidentEngine, model_label: &str) {
        if self.resident != next {
            // Mutual exclusion: switching away from Llm unloads native context
            if self.resident == ResidentEngine::Llm {
                let _ = crate::ai::local_gguf::unload_model();
            }
            self.resident = next;
        }
        self.active_model_label = model_label.to_string();
    }

    pub fn set_llm_loaded(&mut self, model_label: &str) {
        self.resident = ResidentEngine::Llm;
        self.active_model_label = model_label.to_string();
        self.last_error = None;
    }

    pub fn set_unloaded(&mut self) {
        if self.resident == ResidentEngine::Llm {
            let _ = crate::ai::local_gguf::unload_model();
        }
        self.resident = ResidentEngine::Unloaded;
        self.active_model_label = "none".to_string();
    }

    pub fn record_call(&mut self, source: &str, latency_ms: Option<u64>, err: Option<String>) {
        self.last_source = source.to_string();
        self.last_latency_ms = latency_ms;
        self.last_error = err;
    }
}
