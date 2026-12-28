use std::time::Duration;

use serde_json::{json, Value};

use crate::ai::qwen_template::build_qwen3_non_thinking_prompt;
use crate::ai::validate::{clamp_f64, clamp_i64, extract_json_object, truncate_chars};
use crate::models::{ClockState, EngineSettings};
use crate::sim::director::{offline_generate_dm_reply, offline_generate_post};
use crate::sim::stats::difficulty_multiplier;

pub struct DmGenInput<'a> {
    pub story_title: &'a str,
    pub npc_name: &'a str,
    pub npc_handle: &'a str,
    pub npc_gender: &'a str,
    pub npc_desc: &'a str,
    pub npc_behavior: &'a str,
    pub player_handle: &'a str,
    pub player_view: &'a str,
    pub relation_label: &'a str,
    pub affinity: i64,
    pub trust: i64,
    pub difficulty: &'a str,
    pub clock: &'a ClockState,
    pub memories_block: &'a str,
    pub first_memory_hint: Option<&'a str>,
    pub recent_history: &'a str,
    pub player_message: &'a str,
    pub was_asleep_breakthrough: bool,
}

pub struct DmGenOutput {
    pub reply: String,
    pub affinity_delta: i64,
    pub trust_delta: i64,
    pub tension_delta: i64,
    pub aura_delta: f64,
    pub humor_delta: f64,
    pub mood: String,
    pub importance: i64,
    pub new_memory: String,
}

pub fn generate_dm_reply(settings: &EngineSettings, input: DmGenInput<'_>) -> DmGenOutput {
    let mult = difficulty_multiplier(input.difficulty);

    if settings.mode == "local_http" && !settings.local_http_url.trim().is_empty() {
        let system_prompt = format!(
            "You are {} (@{}), {}. Story: {}. Bio: {}. Behavior: {}. Reply in character as a concise text message. Respond ONLY as a JSON object with keys: reply, affinity_delta (-15..15), trust_delta (-15..15), tension_delta (-15..15), aura_delta (-5..5), humor_delta (-5..5), mood, importance (1..10), new_memory.",
            input.npc_name, input.npc_handle, input.npc_gender, input.story_title, input.npc_desc, input.npc_behavior
        );
        let user_prompt = format!(
            "Time: {} ({}, {}). Relation to @{}: {} (affinity {}, trust {}). Player view: {}.\nRelevant memories:\n{}\nRecent thread:\n{}\nLatest message from @{}: \"\"\"{}\"\"\"",
            input.clock.display_label,
            input.clock.slot_name,
            input.clock.weather,
            input.player_handle,
            input.relation_label,
            input.affinity,
            input.trust,
            input.player_view,
            input.memories_block,
            input.recent_history,
            input.player_handle,
            input.player_message
        );
        // Raw template reference kept ready for embedded GGUF mode as well
        let _raw_chatml = build_qwen3_non_thinking_prompt(&system_prompt, &user_prompt);

        if let Ok(raw) = call_local_http(settings, &system_prompt, &user_prompt, 260) {
            if let Some(obj) = extract_json_object(&raw) {
                let reply = obj
                    .get("reply")
                    .and_then(|v| v.as_str())
                    .map(|s| truncate_chars(s, 420))
                    .filter(|s| !s.is_empty());
                if let Some(reply_text) = reply {
                    return DmGenOutput {
                        reply: reply_text,
                        affinity_delta: ((clamp_i64(obj.get("affinity_delta").and_then(|v| v.as_i64()).unwrap_or(1), -15, 15)) as f64 * mult).round() as i64,
                        trust_delta: ((clamp_i64(obj.get("trust_delta").and_then(|v| v.as_i64()).unwrap_or(1), -15, 15)) as f64 * mult).round() as i64,
                        tension_delta: clamp_i64(obj.get("tension_delta").and_then(|v| v.as_i64()).unwrap_or(0), -15, 15),
                        aura_delta: clamp_f64(obj.get("aura_delta").and_then(|v| v.as_f64()).unwrap_or(0.3), -5.0, 5.0),
                        humor_delta: clamp_f64(obj.get("humor_delta").and_then(|v| v.as_f64()).unwrap_or(0.2), -5.0, 5.0),
                        mood: obj.get("mood").and_then(|v| v.as_str()).unwrap_or("neutral").to_string(),
                        importance: clamp_i64(obj.get("importance").and_then(|v| v.as_i64()).unwrap_or(4), 1, 10),
                        new_memory: truncate_chars(
                            obj.get("new_memory").and_then(|v| v.as_str()).unwrap_or("Player and NPC exchanged messages."),
                            180,
                        ),
                    };
                }
            }
        }
    }

    // Fallback or offline_sim mode (instant, reliable)
    let (reply, aff, trust, tension, aura, humor, mood, imp, mem) = offline_generate_dm_reply(
        input.npc_name,
        input.npc_behavior,
        input.player_message,
        input.relation_label,
        input.affinity,
        input.clock,
        input.first_memory_hint,
        input.was_asleep_breakthrough,
    );
    DmGenOutput {
        reply,
        affinity_delta: (aff as f64 * mult).round() as i64,
        trust_delta: (trust as f64 * mult).round() as i64,
        tension_delta: tension,
        aura_delta: aura,
        humor_delta: humor,
        mood,
        importance: imp,
        new_memory: mem,
    }
}

pub fn generate_social_post(
    settings: &EngineSettings,
    story_title: &str,
    npc_name: &str,
    npc_handle: &str,
    npc_gender: &str,
    npc_behavior: &str,
    player_handle: &str,
    clock: &ClockState,
    seed: i64,
    topic_hint: Option<&str>,
) -> (String, String, String) {
    if settings.mode == "local_http" && !settings.local_http_url.trim().is_empty() {
        let sys = format!(
            "You are {} (@{}), {}. Behavior: {}. Write ONE short social post (<220 chars) for the story '{}'. Return ONLY JSON: {{\"content\":\"...\",\"mood\":\"neutral|petty|flirty|drama|vulnerable\",\"topic_tag\":\"daily|drama|mention\"}}.",
            npc_name, npc_handle, npc_gender, npc_behavior, story_title
        );
        let usr = format!(
            "Time: {} ({}, {}). Player handle: @{}. Topic hint: {}",
            clock.display_label,
            clock.slot_name,
            clock.weather,
            player_handle,
            topic_hint.unwrap_or("everyday slice of life")
        );
        if let Ok(raw) = call_local_http(settings, &sys, &usr, 140) {
            if let Some(obj) = extract_json_object(&raw) {
                if let Some(c) = obj.get("content").and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    let mood = obj.get("mood").and_then(|v| v.as_str()).unwrap_or("neutral").to_string();
                    let tag = obj.get("topic_tag").and_then(|v| v.as_str()).unwrap_or("daily").to_string();
                    return (truncate_chars(c, 260), mood, tag);
                }
            }
        }
    }
    offline_generate_post(npc_name, npc_behavior, npc_gender, player_handle, clock, seed, topic_hint)
}

pub fn test_http_endpoint(settings: &EngineSettings) -> Result<String, String> {
    let body = json!({
        "model": settings.local_http_model,
        "messages": [
            { "role": "user", "content": "Respond with OK" }
        ],
        "max_tokens": 8,
        "temperature": 0.1,
        "chat_template_kwargs": { "enable_thinking": false }
    });
    let mut req = ureq::post(&settings.local_http_url)
        .timeout(Duration::from_secs(10))
        .set("Content-Type", "application/json");
    if !settings.local_http_api_key.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", settings.local_http_api_key.trim()));
    }
    let resp = req
        .send_json(body)
        .map_err(|e| format!("Connection failed: {}", e))?;
    let val: Value = resp
        .into_json()
        .map_err(|e| format!("Invalid JSON response: {}", e))?;
    let reply = val["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("(connected, empty text)")
        .trim()
        .to_string();
    Ok(format!("Connected — replied: {}", truncate_chars(&reply, 60)))
}

fn call_local_http(
    settings: &EngineSettings,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
) -> Result<String, String> {
    let body = json!({
        "model": settings.local_http_model,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ],
        "max_tokens": max_tokens,
        "temperature": settings.temperature,
        "chat_template_kwargs": { "enable_thinking": false }
    });
    let mut req = ureq::post(&settings.local_http_url)
        .timeout(Duration::from_secs(35))
        .set("Content-Type", "application/json");
    if !settings.local_http_api_key.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", settings.local_http_api_key.trim()));
    }
    let resp = req.send_json(body).map_err(|e| e.to_string())?;
    let val: Value = resp.into_json().map_err(|e| e.to_string())?;
    val["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| "Missing choices[0].message.content".to_string())
}
