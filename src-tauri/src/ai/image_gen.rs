//! Deterministic SD 1.5 + LCM-LoRA prompt compiler & `stable-diffusion.cpp` integration hook.
//! Works safely with `ModelCoordinator` so LLM and image generation contexts never overlap.

use std::path::Path;

use crate::models::{ClockState, EngineSettings, ImageEngineStatus};

pub fn compile_avatar_prompt(name: &str, gender_type: &str, description: &str, genre: &str) -> String {
    format!(
        "close-up portrait photo of {}, {}, {}, {} aesthetic, natural moody lighting, shallow depth of field, sharp focus, no text, no watermark",
        name, gender_type, description, genre.to_lowercase()
    )
}

pub fn compile_cinematic_prompt(
    title: &str,
    blurb: &str,
    genre: &str,
    clock: &ClockState,
) -> String {
    let lighting = match clock.slot_name.as_str() {
        "Early Morning" => "soft blue sunrise light",
        "Morning" | "Midday" => "crisp daylight",
        "Afternoon" => "warm golden afternoon light",
        "Evening" => "dusk streetlights and moody shadows",
        _ => "dark night neon reflections",
    };
    format!(
        "cinematic wide shot, {}, {}, {} genre, {}, {} weather, atmospheric film grain, ultra detailed, no text, no watermark",
        title,
        blurb,
        genre.to_lowercase(),
        lighting,
        clock.weather.to_lowercase()
    )
}

pub fn get_image_engine_status(settings: &EngineSettings) -> ImageEngineStatus {
    let sd_path = settings.sd_model_path.trim().to_string();
    let lora_path = settings.sd_lora_path.trim().to_string();
    let sd_exists = !sd_path.is_empty() && Path::new(&sd_path).exists();
    let lora_exists = !lora_path.is_empty() && Path::new(&lora_path).exists();
    let enabled = cfg!(feature = "local-image");

    let note = if enabled && sd_exists {
        if lora_exists {
            "Local SD 1.5 + LCM-LoRA files detected and feature enabled."
        } else {
            "Local SD 1.5 detected (optional LCM-LoRA missing — generation will be slower)."
        }
    } else if sd_exists {
        "Model files detected on disk. Native stable-diffusion.cpp bridge is gated behind --features local-image; prompts are compiled & ready."
    } else {
        "No SD 1.5 checkpoint selected yet. Configure DreamShaper v8 + LCM-LoRA paths in Settings → Models."
    };

    ImageEngineStatus {
        enabled,
        sd_model_path: sd_path,
        sd_model_exists: sd_exists,
        sd_lora_path: lora_path,
        sd_lora_exists: lora_exists,
        note: note.to_string(),
    }
}
