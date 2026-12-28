/// Mutual-exclusion & dual-slot model residency state machine.
/// Tracks Chat (slot 0) and Story (slot 1) LLM residency plus ImageGen on 12 GB Android devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResidentEngine {
    Unloaded,
    Llm,
    ImageGen,
}

pub struct ModelCoordinator {
    pub resident: ResidentEngine,
    pub active_model_label: String,
    pub chat_loaded: bool,
    pub story_loaded: bool,
    pub last_source: String,
    pub last_latency_ms: Option<u64>,
    pub last_error: Option<String>,
}

impl Default for ModelCoordinator {
    fn default() -> Self {
        Self {
            resident: ResidentEngine::Unloaded,
            active_model_label: "none".to_string(),
            chat_loaded: false,
            story_loaded: false,
            last_source: "offline_sim".to_string(),
            last_latency_ms: None,
            last_error: None,
        }
    }
}

impl ModelCoordinator {
    pub fn label(&self) -> &'static str {
        if self.chat_loaded && self.story_loaded {
            "dual_llm_loaded"
        } else if self.chat_loaded || self.story_loaded || self.resident == ResidentEngine::Llm {
            "llm_loaded"
        } else if self.resident == ResidentEngine::ImageGen {
            "image_loaded"
        } else {
            "unloaded"
        }
    }

    pub fn is_llm_loaded(&self) -> bool {
        self.chat_loaded || self.story_loaded || self.resident == ResidentEngine::Llm
    }

    pub fn transition_to(&mut self, next: ResidentEngine, model_label: &str) {
        if self.resident != next {
            if self.resident == ResidentEngine::Llm {
                let _ = crate::ai::local_gguf::unload_slot(0);
                let _ = crate::ai::local_gguf::unload_slot(1);
                self.chat_loaded = false;
                self.story_loaded = false;
            }
            self.resident = next;
        }
        self.active_model_label = model_label.to_string();
    }

    pub fn set_slot_loaded(&mut self, slot: u8, model_label: &str) {
        if slot == 1 {
            self.story_loaded = true;
        } else {
            self.chat_loaded = true;
        }
        self.resident = ResidentEngine::Llm;
        self.active_model_label = model_label.to_string();
        self.last_error = None;
    }

    pub fn set_slot_unloaded(&mut self, slot: u8) {
        let _ = crate::ai::local_gguf::unload_slot(slot);
        if slot == 1 {
            self.story_loaded = false;
        } else {
            self.chat_loaded = false;
        }
        if !self.chat_loaded && !self.story_loaded {
            self.resident = ResidentEngine::Unloaded;
            self.active_model_label = "none".to_string();
        }
    }

    pub fn set_llm_loaded(&mut self, model_label: &str) {
        self.set_slot_loaded(0, model_label);
    }

    pub fn set_unloaded(&mut self) {
        self.set_slot_unloaded(0);
        self.set_slot_unloaded(1);
    }

    pub fn record_call(&mut self, source: &str, latency_ms: Option<u64>, err: Option<String>) {
        self.last_source = source.to_string();
        self.last_latency_ms = latency_ms;
        self.last_error = err;
    }
}
