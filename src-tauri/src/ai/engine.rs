use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::ai::grammars::{
    ARC_EVAL_GBNF, BLANK_SLATE_GBNF, DM_REPLY_GBNF, POST_REPLY_GBNF, REFLECTION_GBNF,
    SOCIAL_POST_GBNF,
};
use crate::ai::local_gguf;
use crate::ai::qwen_template::build_qwen3_non_thinking_prompt;
use crate::ai::validate::{
    clamp_f64, clamp_i64, extract_json_object, extract_json_value, normalize_mood,
    strip_think_blocks, truncate_chars,
};
use crate::models::{ClockState, EngineSettings};
use crate::sim::director::{
    offline_generate_dm_reply, offline_generate_post, offline_generate_reply_to_post,
};
use crate::sim::stats::difficulty_multiplier;

pub struct GenMeta {
    pub source: String, // "local_http" | "embedded_gguf" | "offline_sim" | "http_fallback"
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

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
    pub meta: GenMeta,
}

pub struct PostGenOutput {
    pub content: String,
    pub mood: String,
    pub topic_tag: String,
    pub importance: i64,
    pub memory_note: String,
    pub meta: GenMeta,
}

pub struct PostReplyGenOutput {
    pub reply: String,
    pub affinity_delta: i64,
    pub aura_delta: f64,
    pub humor_delta: f64,
    pub importance: i64,
    pub memory_note: String,
    pub meta: GenMeta,
}

pub struct GeneratedBeat {
    pub title: String,
    pub blurb: String,
    pub objective_text: String,
    pub alt_path_label: Option<String>,
    pub cinematic_prompt: String,
}

pub struct ArcEvalOutput {
    pub delta_progress: i64,
    pub recap_bullet: Option<String>,
    pub trigger_alt_path: bool,
    pub meta: GenMeta,
}

fn dispatch_llm(
    settings: &EngineSettings,
    system_prompt: &str,
    user_prompt: &str,
    gbnf: &str,
    max_tokens: u32,
    temperature_override: Option<f32>,
) -> (Result<String, String>, String, Option<u64>) {
    let start = Instant::now();
    match settings.mode.as_str() {
        "local_http" if !settings.local_http_url.trim().is_empty() => {
            let temp = temperature_override.unwrap_or(settings.temperature).clamp(0.0, 2.0);
            let res = call_local_http(settings, system_prompt, user_prompt, max_tokens, temp);
            let ms = start.elapsed().as_millis() as u64;
            (res, "local_http".to_string(), Some(ms))
        }
        "embedded_gguf" => {
            let prompt = build_qwen3_non_thinking_prompt(system_prompt, user_prompt);
            let res = local_gguf::generate_with_embedded_gguf(
                settings,
                system_prompt,
                &prompt,
                gbnf,
                max_tokens,
            );
            let ms = start.elapsed().as_millis() as u64;
            (res, "embedded_gguf".to_string(), Some(ms))
        }
        _ => (Err("offline_sim selected".to_string()), "offline_sim".to_string(), None),
    }
}

pub fn generate_dm_reply(settings: &EngineSettings, input: DmGenInput<'_>) -> DmGenOutput {
    let mult = difficulty_multiplier(input.difficulty);

    if settings.mode == "local_http" || settings.mode == "embedded_gguf" {
        let system_prompt = format!(
            "You are {} (@{}), {}. Story: {}. Bio: {}. Behavior: {}. Reply in character as a concise text message (1-3 short sentences, no roleplay asterisks). Respond ONLY as JSON with keys: reply, affinity_delta (-15..15), trust_delta (-15..15), tension_delta (-15..15), aura_delta (-5..5), humor_delta (-5..5), mood (neutral|happy|flirty|annoyed|angry|nervous|sad|smug|sleepy), importance (1..10), new_memory (1 concise 3rd-person sentence).",
            input.npc_name, input.npc_handle, input.npc_gender, input.story_title, input.npc_desc, input.npc_behavior
        );
        let asleep_note = if input.was_asleep_breakthrough {
            " You were just woken up late at night by this message."
        } else {
            ""
        };
        let user_prompt = format!(
            "Time: {} ({}, {}).{} Relation to @{}: {} (affinity {}, trust {}). Player view: {}.\nRelevant memories:\n{}\nRecent thread:\n{}\nLatest message from @{}: \"\"\"{}\"\"\"",
            input.clock.display_label,
            input.clock.slot_name,
            input.clock.weather,
            asleep_note,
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

        let mut last_err = None;
        for attempt in 0..2 {
            let temp_override = if attempt == 1 { Some(0.35) } else { None };
            let (res, source, latency) =
                dispatch_llm(settings, &system_prompt, &user_prompt, DM_REPLY_GBNF, 280, temp_override);
            match res {
                Ok(raw) => {
                    if let Some(obj) = extract_json_object(&raw) {
                        if let Some(reply_text) = obj
                            .get("reply")
                            .and_then(|v| v.as_str())
                            .map(|s| truncate_chars(s, 440))
                            .filter(|s| !s.is_empty())
                        {
                            let raw_aff = obj.get("affinity_delta").and_then(|v| v.as_i64()).unwrap_or(1);
                            let raw_trust = obj.get("trust_delta").and_then(|v| v.as_i64()).unwrap_or(1);
                            return DmGenOutput {
                                reply: reply_text,
                                affinity_delta: (clamp_i64(raw_aff, -15, 15) as f64 * mult).round() as i64,
                                trust_delta: (clamp_i64(raw_trust, -15, 15) as f64 * mult).round() as i64,
                                tension_delta: clamp_i64(obj.get("tension_delta").and_then(|v| v.as_i64()).unwrap_or(0), -15, 15),
                                aura_delta: clamp_f64(obj.get("aura_delta").and_then(|v| v.as_f64()).unwrap_or(0.3), -5.0, 5.0),
                                humor_delta: clamp_f64(obj.get("humor_delta").and_then(|v| v.as_f64()).unwrap_or(0.2), -5.0, 5.0),
                                mood: normalize_mood(obj.get("mood").and_then(|v| v.as_str()).unwrap_or("neutral")),
                                importance: clamp_i64(obj.get("importance").and_then(|v| v.as_i64()).unwrap_or(4), 1, 10),
                                new_memory: truncate_chars(
                                    obj.get("new_memory")
                                        .and_then(|v| v.as_str())
                                        .unwrap_or("Player and NPC exchanged private messages."),
                                    180,
                                ),
                                meta: GenMeta { source, latency_ms: latency, error: None },
                            };
                        }
                    }
                    last_err = Some("Model returned non-JSON or missing 'reply' key".to_string());
                }
                Err(e) => {
                    last_err = Some(e);
                    break;
                }
            }
        }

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
        return DmGenOutput {
            reply,
            affinity_delta: (aff as f64 * mult).round() as i64,
            trust_delta: (trust as f64 * mult).round() as i64,
            tension_delta: tension,
            aura_delta: aura,
            humor_delta: humor,
            mood,
            importance: imp,
            new_memory: mem,
            meta: GenMeta {
                source: "http_fallback".to_string(),
                latency_ms: None,
                error: last_err,
            },
        };
    }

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
        meta: GenMeta { source: "offline_sim".to_string(), latency_ms: None, error: None },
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
    recent_openers: &[String],
) -> PostGenOutput {
    if settings.mode == "local_http" || settings.mode == "embedded_gguf" {
        let sys = format!(
            "You are {} (@{}), {}. Behavior: {}. Write ONE short social feed post (<220 chars) inside the story '{}'. Return ONLY JSON: {{\"content\":\"...\",\"mood\":\"neutral|happy|flirty|annoyed|sad\",\"topic_tag\":\"daily|drama|mention\",\"importance\":1-10,\"memory_note\":\"one short sentence\"}}.",
            npc_name, npc_handle, npc_gender, npc_behavior, story_title
        );
        let avoid = if recent_openers.is_empty() {
            "None".to_string()
        } else {
            recent_openers.join(" | ")
        };
        let usr = format!(
            "Time: {} ({}, {}). Player handle: @{}. Topic hint: {}. Avoid repeating recent posts: [{}]",
            clock.display_label,
            clock.slot_name,
            clock.weather,
            player_handle,
            topic_hint.unwrap_or("everyday slice of life"),
            avoid
        );
        let (res, source, latency) =
            dispatch_llm(settings, &sys, &usr, SOCIAL_POST_GBNF, 170, None);
        match res {
            Ok(raw) => {
                if let Some(obj) = extract_json_object(&raw) {
                    if let Some(c) = obj
                        .get("content")
                        .and_then(|v| v.as_str())
                        .map(|s| truncate_chars(s, 260))
                        .filter(|s| !s.is_empty())
                    {
                        let mood = normalize_mood(obj.get("mood").and_then(|v| v.as_str()).unwrap_or("neutral"));
                        let tag = obj.get("topic_tag").and_then(|v| v.as_str()).unwrap_or("daily").to_string();
                        let imp = clamp_i64(obj.get("importance").and_then(|v| v.as_i64()).unwrap_or(3), 1, 10);
                        let mem = truncate_chars(
                            obj.get("memory_note").and_then(|v| v.as_str()).unwrap_or(&c),
                            160,
                        );
                        return PostGenOutput {
                            content: c,
                            mood,
                            topic_tag: tag,
                            importance: imp,
                            memory_note: mem,
                            meta: GenMeta { source, latency_ms: latency, error: None },
                        };
                    }
                }
            }
            Err(e) => {
                let (content, mood, tag) = offline_generate_post(
                    npc_name, npc_behavior, npc_gender, player_handle, clock, seed, topic_hint,
                );
                return PostGenOutput {
                    memory_note: format!("{} posted: {}", npc_name, truncate_chars(&content, 100)),
                    content,
                    mood,
                    topic_tag: tag,
                    importance: if topic_hint.is_some() { 5 } else { 3 },
                    meta: GenMeta { source: "http_fallback".to_string(), latency_ms: latency, error: Some(e) },
                };
            }
        }
    }

    let (content, mood, tag) = offline_generate_post(
        npc_name, npc_behavior, npc_gender, player_handle, clock, seed, topic_hint,
    );
    PostGenOutput {
        memory_note: format!("{} posted: {}", npc_name, truncate_chars(&content, 100)),
        content,
        mood,
        topic_tag: tag,
        importance: if topic_hint.is_some() { 5 } else { 3 },
        meta: GenMeta { source: "offline_sim".to_string(), latency_ms: None, error: None },
    }
}

pub fn generate_post_reply(
    settings: &EngineSettings,
    story_title: &str,
    npc_name: &str,
    npc_handle: &str,
    npc_behavior: &str,
    player_handle: &str,
    post_content: &str,
    memories_block: &str,
    clock: &ClockState,
) -> PostReplyGenOutput {
    if settings.mode == "local_http" || settings.mode == "embedded_gguf" {
        let sys = format!(
            "You are {} (@{}). Behavior: {}. Reply in ONE short casual social-media comment (<160 chars) inside '{}'. Return ONLY JSON: {{\"reply\":\"...\",\"affinity_delta\":-10..10,\"aura_delta\":-3..3,\"humor_delta\":-3..3,\"importance\":1..10,\"memory_note\":\"short sentence\"}}.",
            npc_name, npc_handle, npc_behavior, story_title
        );
        let usr = format!(
            "Time: {} ({}). Memories:\n{}\n@{} posted: \"\"\"{}\"\"\"",
            clock.display_label, clock.slot_name, memories_block, player_handle, post_content
        );
        let (res, source, latency) =
            dispatch_llm(settings, &sys, &usr, POST_REPLY_GBNF, 150, None);
        if let Ok(raw) = res {
            if let Some(obj) = extract_json_object(&raw) {
                if let Some(rep) = obj
                    .get("reply")
                    .and_then(|v| v.as_str())
                    .map(|s| truncate_chars(s, 200))
                    .filter(|s| !s.is_empty())
                {
                    return PostReplyGenOutput {
                        reply: rep,
                        affinity_delta: clamp_i64(obj.get("affinity_delta").and_then(|v| v.as_i64()).unwrap_or(2), -10, 10),
                        aura_delta: clamp_f64(obj.get("aura_delta").and_then(|v| v.as_f64()).unwrap_or(0.6), -3.0, 3.0),
                        humor_delta: clamp_f64(obj.get("humor_delta").and_then(|v| v.as_f64()).unwrap_or(0.5), -3.0, 3.0),
                        importance: clamp_i64(obj.get("importance").and_then(|v| v.as_i64()).unwrap_or(4), 1, 10),
                        memory_note: truncate_chars(
                            obj.get("memory_note").and_then(|v| v.as_str()).unwrap_or("NPC reacted to player's post."),
                            160,
                        ),
                        meta: GenMeta { source, latency_ms: latency, error: None },
                    };
                }
            }
        }
    }

    let (reply, imp, aura_d, humor_d, note) =
        offline_generate_reply_to_post(npc_name, npc_behavior, post_content, clock);
    PostReplyGenOutput {
        reply,
        affinity_delta: 2,
        aura_delta: aura_d,
        humor_delta: humor_d,
        importance: imp,
        memory_note: note,
        meta: GenMeta {
            source: if settings.mode == "offline_sim" { "offline_sim" } else { "http_fallback" }.to_string(),
            latency_ms: None,
            error: None,
        },
    }
}

pub fn generate_story_beats(
    settings: &EngineSettings,
    title: &str,
    description: &str,
    genre: &str,
    cast_names: &[String],
) -> Vec<GeneratedBeat> {
    if settings.mode == "local_http" || settings.mode == "embedded_gguf" {
        let sys = "Create 3 escalating narrative story beats for an interactive social-media sim. Return ONLY a JSON array of 3 objects with keys: title, blurb (1-2 sentences), objective_text (1 actionable sentence), alt_path_label, cinematic_prompt.";
        let usr = format!(
            "Title: {}. Genre: {}. Premise: {}. Cast: {}.",
            title,
            genre,
            description,
            cast_names.join(", ")
        );
        let (res, _, _) = dispatch_llm(settings, sys, &usr, "", 460, Some(0.6));
        if let Ok(raw) = res {
            if let Some(Value::Array(arr)) = extract_json_value(&raw) {
                let parsed: Vec<GeneratedBeat> = arr
                    .iter()
                    .take(4)
                    .filter_map(|item| {
                        let t = item.get("title")?.as_str()?.trim();
                        let b = item.get("blurb")?.as_str()?.trim();
                        let o = item.get("objective_text")?.as_str()?.trim();
                        if t.is_empty() || o.is_empty() {
                            return None;
                        }
                        Some(GeneratedBeat {
                            title: truncate_chars(t, 48),
                            blurb: truncate_chars(b, 220),
                            objective_text: truncate_chars(o, 160),
                            alt_path_label: item
                                .get("alt_path_label")
                                .and_then(|v| v.as_str())
                                .map(|s| truncate_chars(s, 80)),
                            cinematic_prompt: truncate_chars(
                                item.get("cinematic_prompt")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or(&format!("cinematic {} scene, {}, atmospheric", genre.to_lowercase(), t)),
                                220,
                            ),
                        })
                    })
                    .collect();
                if parsed.len() >= 2 {
                    return parsed;
                }
            }
        }
    }

    let lead = cast_names.first().map(String::as_str).unwrap_or("your rival");
    vec![
        GeneratedBeat {
            title: "First Impression".to_string(),
            blurb: format!(
                "Everyone connected to {} is watching your opening move as the first schedule block kicks off.",
                title
            ),
            objective_text: format!("Build rapport or spark tension with {} in DMs or on the timeline.", lead),
            alt_path_label: Some(format!("Side with {} before the first rumor drops", lead)),
            cinematic_prompt: format!("cinematic {} opening scene, {}, dramatic lighting, no text", genre.to_lowercase(), title),
        },
        GeneratedBeat {
            title: "Whispers on the Feed".to_string(),
            blurb: "Private texts stop feeling private. Screenshots and side comments begin shifting alliances.".to_string(),
            objective_text: "Decide whether to keep secrets locked down or flip the public feed.".to_string(),
            alt_path_label: Some("Leak a rumor to force a confrontation".to_string()),
            cinematic_prompt: format!("moody {} evening scene, glowing phone screen reflections, tension, no text", genre.to_lowercase()),
        },
        GeneratedBeat {
            title: "After Hours".to_string(),
            blurb: "The defining turning point arrives once night settles and everyone shows where they truly stand.".to_string(),
            objective_text: "Lock in your reputation and settle the main conflict.".to_string(),
            alt_path_label: None,
            cinematic_prompt: format!("dramatic late night {} climax scene, rain streetlights, cinematic wide shot, no text", genre.to_lowercase()),
        },
    ]
}

pub fn evaluate_arc_progress(
    settings: &EngineSettings,
    beat_title: &str,
    objective: &str,
    latest_summary: &str,
    default_delta: i64,
) -> ArcEvalOutput {
    if settings.mode == "local_http" || settings.mode == "embedded_gguf" {
        let sys = "Evaluate story beat progress (1 short turn). Return ONLY JSON: {\"delta_progress\":0..30,\"recap_bullet\":\"concise past-tense bullet\",\"trigger_alt_path\":false}.";
        let usr = format!(
            "Beat: {}. Objective: {}. Action: {}",
            beat_title, objective, latest_summary
        );
        let (res, source, latency) = dispatch_llm(settings, sys, &usr, ARC_EVAL_GBNF, 120, Some(0.25));
        if let Ok(raw) = res {
            if let Some(obj) = extract_json_object(&raw) {
                let d = clamp_i64(obj.get("delta_progress").and_then(|v| v.as_i64()).unwrap_or(default_delta), 0, 35);
                let recap = obj
                    .get("recap_bullet")
                    .and_then(|v| v.as_str())
                    .map(|s| truncate_chars(s, 140))
                    .filter(|s| !s.is_empty());
                let alt = obj.get("trigger_alt_path").and_then(|v| v.as_bool()).unwrap_or(false);
                return ArcEvalOutput {
                    delta_progress: d,
                    recap_bullet: recap,
                    trigger_alt_path: alt,
                    meta: GenMeta { source, latency_ms: latency, error: None },
                };
            }
        }
    }
    ArcEvalOutput {
        delta_progress: default_delta,
        recap_bullet: None,
        trigger_alt_path: false,
        meta: GenMeta { source: "offline_sim".to_string(), latency_ms: None, error: None },
    }
}

pub fn generate_day_reflection(
    settings: &EngineSettings,
    npc_name: &str,
    day: i64,
    highlights: &[String],
) -> (String, i64) {
    if (settings.mode == "local_http" || settings.mode == "embedded_gguf") && !highlights.is_empty() {
        let sys = "Summarize what changed in this character's perspective over the day in ONE concise sentence. Return ONLY JSON: {\"summary\":\"...\",\"importance\":5..9}.";
        let usr = format!("Character: {}. Day {}. Moments:\n- {}", npc_name, day, highlights.join("\n- "));
        let (res, _, _) = dispatch_llm(settings, sys, &usr, REFLECTION_GBNF, 120, Some(0.3));
        if let Ok(raw) = res {
            if let Some(obj) = extract_json_object(&raw) {
                if let Some(s) = obj
                    .get("summary")
                    .and_then(|v| v.as_str())
                    .map(|x| truncate_chars(x, 200))
                    .filter(|x| !x.is_empty())
                {
                    let imp = clamp_i64(obj.get("importance").and_then(|v| v.as_i64()).unwrap_or(7), 5, 9);
                    return (format!("Day {} reflection: {}", day, s), imp);
                }
            }
        }
    }
    (
        format!("Day {} summary: {}", day, highlights.join(" | ")),
        7,
    )
}

pub fn generate_blank_slate_profile(
    settings: &EngineSettings,
    recent_actions: &[String],
    fallback: &str,
) -> String {
    if (settings.mode == "local_http" || settings.mode == "embedded_gguf") && !recent_actions.is_empty() {
        let sys = "Infer a 1-2 sentence reputation describing how other characters view this newcomer based ONLY on their actions. Return ONLY JSON: {\"inferred_profile\":\"...\"}.";
        let usr = format!("Actions:\n- {}", recent_actions.join("\n- "));
        let (res, _, _) = dispatch_llm(settings, sys, &usr, BLANK_SLATE_GBNF, 120, Some(0.35));
        if let Ok(raw) = res {
            if let Some(obj) = extract_json_object(&raw) {
                if let Some(s) = obj
                    .get("inferred_profile")
                    .and_then(|v| v.as_str())
                    .map(|x| truncate_chars(x, 220))
                    .filter(|x| !x.is_empty())
                {
                    return s;
                }
            }
        }
    }
    fallback.to_string()
}

pub fn derive_models_endpoint(chat_url: &str) -> String {
    let u = chat_url.trim().trim_end_matches('/');
    if let Some(prefix) = u.strip_suffix("/chat/completions") {
        format!("{}/models", prefix)
    } else if let Some(prefix) = u.strip_suffix("/v1") {
        format!("{}/v1/models", prefix)
    } else if u.ends_with("/models") {
        u.to_string()
    } else {
        format!("{}/v1/models", u)
    }
}

pub fn fetch_http_models(settings: &EngineSettings) -> Result<Vec<String>, String> {
    let url = derive_models_endpoint(&settings.local_http_url);
    let mut req = ureq::get(&url).timeout(Duration::from_secs(10));
    if !settings.local_http_api_key.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", settings.local_http_api_key.trim()));
    }
    let resp = req.call().map_err(|e| format!("Failed GET {}: {}", url, e))?;
    let val: Value = resp.into_json().map_err(|e| format!("Invalid JSON from {}: {}", url, e))?;
    let mut ids = Vec::new();
    if let Some(arr) = val.get("data").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(id) = item.get("id").and_then(|v| v.as_str()) {
                ids.push(id.to_string());
            }
        }
    } else if let Some(arr) = val.get("models").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(id) = item.get("name").or_else(|| item.get("id")).and_then(|v| v.as_str()) {
                ids.push(id.to_string());
            }
        }
    }
    Ok(ids)
}

pub fn test_http_endpoint(settings: &EngineSettings) -> Result<(String, u64), String> {
    let start = Instant::now();
    let raw = call_local_http(settings, "Respond briefly with OK.", "Ping", 12, 0.1)?;
    let ms = start.elapsed().as_millis() as u64;
    let clean = strip_think_blocks(&raw);
    Ok((format!("Connected ({} ms) — replied: {}", ms, truncate_chars(&clean, 60)), ms))
}

fn call_local_http(
    settings: &EngineSettings,
    system_prompt: &str,
    user_prompt: &str,
    max_tokens: u32,
    temperature: f32,
) -> Result<String, String> {
    let url = settings.local_http_url.trim();
    if url.is_empty() {
        return Err("local_http_url is empty".to_string());
    }
    if url.starts_with("https://") {
        return Err("HTTPS endpoints require TLS; use local http:// (e.g. 127.0.0.1:8080 or LAN IP).".to_string());
    }

    let body_with_kwargs = json!({
        "model": settings.local_http_model,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ],
        "max_tokens": max_tokens,
        "temperature": temperature,
        "chat_template_kwargs": { "enable_thinking": false }
    });

    match send_http_json(url, &settings.local_http_api_key, body_with_kwargs) {
        Ok(text) => Ok(text),
        Err((Some(400 | 422), _)) => {
            // Retry without chat_template_kwargs for LM Studio / Ollama compatibility
            let body_plain = json!({
                "model": settings.local_http_model,
                "messages": [
                    { "role": "system", "content": system_prompt },
                    { "role": "user", "content": user_prompt }
                ],
                "max_tokens": max_tokens,
                "temperature": temperature
            });
            send_http_json(url, &settings.local_http_api_key, body_plain).map_err(|(_, e)| e)
        }
        Err((_, e)) => Err(e),
    }
}

fn send_http_json(
    url: &str,
    api_key: &str,
    body: Value,
) -> Result<String, (Option<u16>, String)> {
    let mut req = ureq::post(url)
        .timeout(Duration::from_secs(35))
        .set("Content-Type", "application/json");
    if !api_key.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", api_key.trim()));
    }
    let resp = match req.send_json(body) {
        Ok(r) => r,
        Err(ureq::Error::Status(code, r)) => {
            let msg = r.into_string().unwrap_or_default();
            return Err((Some(code), format!("HTTP {}: {}", code, truncate_chars(&msg, 120))));
        }
        Err(e) => return Err((None, e.to_string())),
    };
    let val: Value = resp.into_json().map_err(|e| (None, e.to_string()))?;
    val["choices"][0]["message"]["content"]
        .as_str()
        .map(|s| s.to_string())
        .ok_or_else(|| (None, "Missing choices[0].message.content".to_string()))
}
