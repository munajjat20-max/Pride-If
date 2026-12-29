use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::ai::grammars::{
    ARC_EVAL_GBNF, BLANK_SLATE_GBNF, DM_REPLY_GBNF, POST_REPLY_GBNF, REFLECTION_GBNF,
    SOCIAL_POST_GBNF,
};
use crate::ai::local_gguf;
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
    pub story_direction_slice: &'a str,
    pub rel_triangle_slice: &'a str,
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

fn has_meta_leak(text: &str) -> bool {
    let lc = text.to_ascii_lowercase();
    lc.contains("player's text")
        || lc.contains("relationships.md")
        || lc.contains("mainstory.md")
        || lc.contains("should_save_memory")
        || lc.contains("memory saved")
        || lc.contains("as an ai")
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
            let res = local_gguf::generate_with_embedded_gguf(
                settings,
                system_prompt,
                user_prompt,
                gbnf,
                max_tokens,
            );
            let ms = start.elapsed().as_millis() as u64;
            (res, "embedded_gguf".to_string(), Some(ms))
        }
        _ => (Err("offline_sim selected".to_string()), "offline_sim".to_string(), None),
    }
}

fn looks_degenerate(cleaned: &str, recent_npc: &[String]) -> bool {
    let lc = cleaned.trim().to_ascii_lowercase();
    if lc.is_empty() {
        return true;
    }
    // Exact or near-exact repeat of any of last 3 NPC replies
    if recent_npc.iter().any(|prev| !prev.is_empty() && (lc == *prev || prev.starts_with(&lc) && lc.len() > 14)) {
        return true;
    }
    // Check garbled contraction artifacts like "it' thats" or orphan apostrophe-space
    if cleaned.contains("' ")
        && cleaned.chars().filter(|c| *c == '\'').count() == 1
        && !lc.contains("s' ")
        && !lc.contains("n' ")
    {
        return true;
    }
    // Catch Gemma 3 1B slipping into helpful corporate AI-assistant mode
    if [
        "let me break it down",
        "ready to dive in",
        "game-changer",
        "let's keep the conversation",
        "i'm analyzing",
        "key issue you want me",
        "great for beginners",
    ]
    .iter()
    .any(|p| lc.contains(p))
    {
        return true;
    }
    false
}

fn dispatch_story_llm(
    settings: &EngineSettings,
    system_prompt: &str,
    user_prompt: &str,
    _gbnf: &str,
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
            let res = local_gguf::generate_story_with_embedded_gguf_ex(
                settings,
                system_prompt,
                user_prompt,
                max_tokens,
                true,
                temperature_override,
            );
            let ms = start.elapsed().as_millis() as u64;
            (res, "embedded_gguf".to_string(), Some(ms))
        }
        _ => (Err("offline_sim selected".to_string()), "offline_sim".to_string(), None),
    }
}

pub fn generate_dm_reply(settings: &EngineSettings, input: DmGenInput<'_>) -> DmGenOutput {
    let mult = difficulty_multiplier(input.difficulty);

    // Embedded GGUF path: Part 5.3 two-pass architecture
    // Pass 1: unchanging identity + few-shot style examples first (KV-cache friendly),
    //         dynamic state/mood/max-3 facts/time last, zero banned-word lists in prompt.
    // Pass 2: lightweight low-temp categorical state patch (labels, not numbers).
    if settings.mode == "embedded_gguf" {
        let asleep_note = if input.was_asleep_breakthrough {
            " You were just woken up late at night."
        } else {
            ""
        };
        let npc_first = input
            .npc_name
            .split_whitespace()
            .next()
            .unwrap_or(input.npc_name)
            .to_lowercase();

        // Compact max-3 natural facts (drop raw engine-log lines)
        let clean_facts: Vec<&str> = input
            .memories_block
            .lines()
            .map(str::trim)
            .filter(|l| {
                !l.is_empty()
                    && !l.contains("(none)")
                    && !l.to_ascii_lowercase().contains("replied to player's text")
                    && !l.to_ascii_lowercase().contains("exchanged private messages")
            })
            .take(3)
            .collect();
        let remember_line = if clean_facts.is_empty() {
            String::new()
        } else {
            format!("\nYou remember: {}", clean_facts.join(" | "))
        };

        // Static prefix first (reused across turns in KV cache), dynamic tail last
        let mut roles: Vec<String> = Vec::new();
        let mut contents: Vec<String> = Vec::new();

        let npc_prefix = format!("{}: ", input.npc_name);
        let mut turns: Vec<(bool, String)> = Vec::new();
        for line in input.recent_history.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix(&npc_prefix) {
                turns.push((true, rest.trim().to_string()));
            } else if let Some((_who, rest)) = trimmed.split_once(": ") {
                turns.push((false, rest.trim().to_string()));
            }
        }
        if let Some((false, last_msg)) = turns.last() {
            if last_msg.trim() == input.player_message.trim() {
                turns.pop();
            }
        }

        // Show subtle story hook only every 5th turn so characters don't force it every reply
        let show_hook = turns.len() % 5 == 0 && input.first_memory_hint.is_some();
        let hook_line = if show_hook {
            if let Some(h) = input.first_memory_hint {
                let hl = h.to_ascii_lowercase();
                if !hl.contains("player's text") && !hl.contains("replied to") {
                    format!("\nOptional hook if it fits naturally: {}", truncate_chars(h, 90))
                } else {
                    String::new()
                }
            } else {
                String::new()
            }
        } else {
            String::new()
        };

        let recent_npc_replies: Vec<String> = turns
            .iter()
            .filter(|(is_ass, _)| *is_ass)
            .rev()
            .take(3)
            .map(|(_, t)| t.trim().to_ascii_lowercase())
            .collect();

        let event_twist_line = if input.story_direction_slice.trim().is_empty() {
            String::new()
        } else {
            format!("\nActive story context: {}", truncate_chars(input.story_direction_slice.trim(), 220))
        };
        let rel_triangle_line = if input.rel_triangle_slice.trim().is_empty() {
            String::new()
        } else {
            format!("\nSocial circle: {}", truncate_chars(input.rel_triangle_slice.trim(), 220))
        };

        // Expanded texting-game coordinator prompt (mirrors main_prompt.md + mainstory.md + <Name>.md)
        let energy_note = if input.was_asleep_breakthrough {
            "Energy: just woken up, sleepy and groggy."
        } else if input.clock.hour >= 23 || input.clock.hour < 5 {
            "Energy: late night, slightly tired."
        } else {
            "Energy: awake and present."
        };
        let chat_system = format!(
            "You are coordinating a fictional texting game and playing ONLY as {} (@{}, {}). You are NOT an AI assistant or tutor.\n\n[CHARACTER SHEET]\nBio: {}\nPersonality & voice: {}\nCurrent relationship with them: {} (affinity {}, trust {})\n{}\n{}\n{}{}{}{}\nTime: {} {}.\n\n[HOW TO TEXT]\n- Stay strictly in character as {}. Never break character or speak like a helpful AI.\n- Text like a real human on a phone: casual, natural, mostly lowercase, 1-2 short sentences (4-22 words). No em-dashes, bullet points, or corporate buzzwords.\n- Follow the player's lead and any active story events/twists above immediately.\n- React naturally and humanly to flirting, affection, and romance based on your relationship status, trust, mood, and energy level — don't give stiff bot refusals when it fits the character and relationship.\n- If they bring up something random (coding, trivia, homework), react how {} actually would (tease, act confused, or brush it off) instead of explaining it.",
            input.npc_name,
            input.npc_handle,
            input.npc_gender,
            input.npc_desc,
            input.npc_behavior,
            input.relation_label,
            input.affinity,
            input.trust,
            energy_note,
            asleep_note,
            remember_line,
            event_twist_line,
            rel_triangle_line,
            hook_line,
            input.clock.weekday,
            input.clock.short_time,
            input.npc_name,
            npc_first
        );

        roles.push("system".to_string());
        contents.push(chat_system);
        for (is_ass, txt) in turns {
            roles.push(if is_ass { "assistant".into() } else { "user".into() });
            contents.push(txt);
        }
        roles.push("user".to_string());
        contents.push(format!(
            "{}\n[text back in character as {}, casual 1-2 short sentences, no assistant tone]",
            input.player_message.trim(),
            input.npc_name
        ));

        let start = Instant::now();
        let mut res = local_gguf::generate_chat_with_embedded_gguf(
            settings,
            &roles,
            &contents,
            120,
            false,
            false,
        );
        // Anti-loop & degenerate-reply retry once at slightly warmer temp
        if let Ok(ref raw_first) = res {
            let probe = strip_think_blocks(raw_first)
                .trim_matches(|c: char| c == '`' || c == '"' || c.is_whitespace())
                .to_string();
            if looks_degenerate(&probe, &recent_npc_replies) {
                let mut retry_contents = contents.clone();
                if let Some(last) = retry_contents.last_mut() {
                    last.push_str("\n(Give a fresh, different reply—react specifically to their last message.)");
                }
                let retry_temp = (settings.temperature + 0.18).clamp(0.85, 1.15);
                if let Ok(raw_retry) = local_gguf::generate_chat_with_embedded_gguf_temp(
                    settings,
                    &roles,
                    &retry_contents,
                    120,
                    false,
                    false,
                    Some(retry_temp),
                ) {
                    res = Ok(raw_retry);
                }
            }
        }
        let latency = Some(start.elapsed().as_millis() as u64);
        if let Ok(raw) = res {
            let mut cleaned = strip_think_blocks(&raw)
                .trim_matches(|c: char| c == '`' || c == '"' || c.is_whitespace())
                .to_string();
            // Strip stray speaker prefix like "Maya:" or "Maya Lin:"
            for prefix in [format!("{}:", input.npc_name), format!("{}:", npc_first)] {
                if let Some(rest) = cleaned.strip_prefix(&prefix) {
                    cleaned = rest.trim().to_string();
                }
            }
            if let Some(obj) = extract_json_object(&cleaned) {
                if let Some(r) = obj.get("reply").and_then(|v| v.as_str()) {
                    cleaned = r.trim().to_string();
                }
            }
            // Part 5.2 / 3.7: filter meta-leaks in Rust instead of listing banned words in prompt
            let leaked = has_meta_leak(&cleaned);

            if !cleaned.is_empty() && !leaked {
                // Pass 2: lightweight categorical label evaluation (much more reliable on 1B–4B)
                let (mut aff, mut trust, mut tension, mut mood, mut imp, mut new_mem) =
                    (1i64, 1i64, 0i64, "neutral".to_string(), 2i64, String::new());

                let pm_lc = input.player_message.trim().to_ascii_lowercase();
                let is_short_filler = pm_lc.len() <= 4
                    || matches!(pm_lc.as_str(), "hey" | "hi" | "ok" | "okay" | "yes" | "yeah" | "no" | "really" | "really?" | "seriously" | "seriously?" | "lol" | "cool");

                if !is_short_filler {
                    let p2_sys = "Read the last text exchange. Reply ONLY as JSON with keys: feeling_change (much_worse|worse|same|better|much_better), mood (neutral|happy|flirty|annoyed|angry|nervous|sad|smug|sleepy), new_fact (one short sentence starting with 'They ', or null if nothing worth remembering).".to_string();
                    let p2_usr = format!(
                        "They sent: \"{}\"\nReply: \"{}\"",
                        truncate_chars(input.player_message, 140),
                        truncate_chars(&cleaned, 140)
                    );
                    let mut p2_settings = settings.clone();
                    p2_settings.temperature = 0.15;
                    if let Ok(p2_raw) = local_gguf::generate_chat_with_embedded_gguf_temp(
                        &p2_settings,
                        &["system".into(), "user".into()],
                        &[p2_sys, p2_usr],
                        96,
                        true,
                        false,
                        Some(0.15),
                    ) {
                        if let Some(obj) = extract_json_object(&p2_raw) {
                            match obj.get("feeling_change").and_then(|v| v.as_str()).unwrap_or("same") {
                                "much_worse" => { aff = -8; trust = -5; tension = 10; imp = 7; }
                                "worse" => { aff = -3; trust = -2; tension = 4; imp = 5; }
                                "better" => { aff = 3; trust = 2; tension = -2; imp = 5; }
                                "much_better" => { aff = 8; trust = 5; tension = -5; imp = 7; }
                                _ => { aff = 0; trust = 0; tension = 0; imp = 2; }
                            }
                            if let Some(m) = obj.get("mood").and_then(|v| v.as_str()) {
                                mood = normalize_mood(m);
                            }
                            if let Some(f) = obj.get("new_fact").and_then(|v| v.as_str()) {
                                let ft = f.trim();
                                let fl = ft.to_ascii_lowercase();
                                if !ft.is_empty()
                                    && ft.len() > 8
                                    && !fl.contains("player's text")
                                    && !fl.contains("npc")
                                    && fl != "null"
                                {
                                    new_mem = truncate_chars(ft, 160);
                                    imp = imp.max(4);
                                }
                            }
                        }
                    }
                }

                return DmGenOutput {
                    reply: truncate_chars(&cleaned, 440),
                    affinity_delta: (aff as f64 * mult).round() as i64,
                    trust_delta: (trust as f64 * mult).round() as i64,
                    tension_delta: tension,
                    aura_delta: if aff > 0 { 0.4 } else if aff < 0 { -0.2 } else { 0.1 },
                    humor_delta: 0.15,
                    mood,
                    importance: imp,
                    new_memory: new_mem,
                    meta: GenMeta {
                        source: "embedded_gguf".to_string(),
                        latency_ms: latency,
                        error: None,
                    },
                };
            }

            let err_msg = if leaked {
                "Embedded GGUF output rejected by meta-leak guard"
            } else {
                "Embedded GGUF returned empty reply after stripping"
            };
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
                    source: "embedded_gguf_fallback".to_string(),
                    latency_ms: latency,
                    error: Some(err_msg.to_string()),
                },
            };
        } else if let Err(e) = res {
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
                    source: "embedded_gguf_fallback".to_string(),
                    latency_ms: latency,
                    error: Some(e),
                },
            };
        }
    }

    if settings.mode == "local_http" {
        let asleep_note = if input.was_asleep_breakthrough {
            " You were just woken up late at night."
        } else {
            ""
        };
        let system_prompt = format!(
            "You are {} (@{}), {}. Story: {}. Bio: {}. Personality: {}. Relation to @{}: {} (affinity {}, trust {}). Player view: {}. Time: {} ({}, {}).{}\nRelevant memories:\n{}\nRULES: Always respond directly to what @{} JUST said in their latest message. Never repeat your earlier replies word-for-word. Stay in character as a natural 1-3 sentence text message (no asterisks). Respond ONLY as JSON with keys: reply, affinity_delta (-15..15), trust_delta (-15..15), tension_delta (-15..15), aura_delta (-5..5), humor_delta (-5..5), mood (neutral|happy|flirty|annoyed|angry|nervous|sad|smug|sleepy), importance (1..10), new_memory (1 concise 3rd-person sentence).",
            input.npc_name, input.npc_handle, input.npc_gender, input.story_title, input.npc_desc, input.npc_behavior,
            input.player_handle, input.relation_label, input.affinity, input.trust, input.player_view,
            input.clock.display_label, input.clock.slot_name, input.clock.weather, asleep_note,
            input.memories_block, input.player_handle
        );
        let user_prompt = format!(
            "Recent thread:\n{}\nLatest message from @{}: \"\"\"{}\"\"\"",
            input.recent_history, input.player_handle, input.player_message
        );
        let mut last_err = None;
        let mut raw_text_fallback: Option<(String, String, Option<u64>)> = None;
        for attempt in 0..2 {
            let temp_override = if attempt == 1 { Some(0.35) } else { None };
            let (res, source, latency) =
                dispatch_llm(settings, &system_prompt, &user_prompt, DM_REPLY_GBNF, 220, temp_override);
            match res {
                Ok(raw) => {
                    if let Some(obj) = extract_json_object(&raw) {
                        if let Some(reply_text) = obj
                            .get("reply")
                            .and_then(|v| v.as_str())
                            .map(|s| truncate_chars(s, 440))
                            .filter(|s| !s.is_empty() && !has_meta_leak(s))
                        {
                            let raw_aff = obj.get("affinity_delta").and_then(|v| v.as_i64()).unwrap_or(1);
                            let raw_trust = obj.get("trust_delta").and_then(|v| v.as_i64()).unwrap_or(1);
                            let raw_mem = obj
                                .get("new_memory")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .trim();
                            let clean_mem = if has_meta_leak(raw_mem)
                                || raw_mem.to_ascii_lowercase().contains("exchanged private messages")
                            {
                                String::new()
                            } else {
                                truncate_chars(raw_mem, 180)
                            };
                            return DmGenOutput {
                                reply: reply_text,
                                affinity_delta: (clamp_i64(raw_aff, -15, 15) as f64 * mult).round() as i64,
                                trust_delta: (clamp_i64(raw_trust, -15, 15) as f64 * mult).round() as i64,
                                tension_delta: clamp_i64(obj.get("tension_delta").and_then(|v| v.as_i64()).unwrap_or(0), -15, 15),
                                aura_delta: clamp_f64(obj.get("aura_delta").and_then(|v| v.as_f64()).unwrap_or(0.3), -5.0, 5.0),
                                humor_delta: clamp_f64(obj.get("humor_delta").and_then(|v| v.as_f64()).unwrap_or(0.2), -5.0, 5.0),
                                mood: normalize_mood(obj.get("mood").and_then(|v| v.as_str()).unwrap_or("neutral")),
                                importance: clamp_i64(obj.get("importance").and_then(|v| v.as_i64()).unwrap_or(4), 1, 10),
                                new_memory: clean_mem,
                                meta: GenMeta { source, latency_ms: latency, error: None },
                            };
                        }
                    }
                    let cleaned = strip_think_blocks(&raw)
                        .trim_matches(|c: char| c == '`' || c.is_whitespace())
                        .to_string();
                    if !cleaned.is_empty() && !cleaned.starts_with('{') && !has_meta_leak(&cleaned) && raw_text_fallback.is_none() {
                        raw_text_fallback = Some((truncate_chars(&cleaned, 440), source, latency));
                    }
                    last_err = Some("Model returned non-JSON or missing 'reply' key".to_string());
                }
                Err(e) => {
                    last_err = Some(e);
                    break;
                }
            }
        }

        if let Some((plain_reply, source, latency)) = raw_text_fallback {
            return DmGenOutput {
                reply: plain_reply,
                affinity_delta: (1.0 * mult).round() as i64,
                trust_delta: (1.0 * mult).round() as i64,
                tension_delta: 0,
                aura_delta: 0.2,
                humor_delta: 0.1,
                mood: "neutral".to_string(),
                importance: 4,
                new_memory: format!("{} replied to @{} in DMs.", input.npc_name, input.player_handle),
                meta: GenMeta { source, latency_ms: latency, error: last_err },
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
        if let Ok(ref raw) = res {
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
        if let Ok(ref raw) = res {
            if let Some(Value::Array(arr)) = extract_json_value(raw) {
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
        if let Ok(ref raw) = res {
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
        if let Ok(ref raw) = res {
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
        if let Ok(ref raw) = res {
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
    Ok((format!("Connected ({} ms) â€” replied: {}", ms, truncate_chars(&clean, 60)), ms))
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
        "repeat_penalty": if temperature <= 0.3 { 1.0 } else { 1.10 },
        "stop": ["<end_of_turn>", "<|im_end|>"],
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

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GeneratedCastMember {
    pub name: String,
    pub handle: String,
    pub gender_type: String,
    pub description: String,
    pub behavior: String,
    pub starting_relation: String,
    pub routine_preset: String,
    pub social_standing: String,
    pub secret_fact: Option<String>,
}

fn build_gender_mix_plan(target: usize) -> String {
    match target {
        1 => "1 character (Male or Female)".to_string(),
        2 => "1 man (Male) and 1 woman (Female)".to_string(),
        3 => "1 man (Male), 1 woman (Female), and 1 wildcard (Male, Female, or Non-binary)".to_string(),
        n => {
            let women = n / 2;
            let men = n - women;
            format!("{men} men (Male) and {women} women (Female)")
        }
    }
}

fn parse_cast_member(
    item: &Value,
    idx: usize,
    seen_handles: &mut std::collections::HashSet<String>,
) -> Option<GeneratedCastMember> {
    let name = truncate_chars(item["name"].as_str().unwrap_or(""), 40);
    if name.is_empty() {
        return None;
    }
    let raw_handle = item["handle"]
        .as_str()
        .unwrap_or("")
        .trim_start_matches('@')
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect::<String>();
    let mut handle = if raw_handle.is_empty() {
        name.to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .take(14)
            .collect::<String>()
    } else {
        truncate_chars(&raw_handle, 20)
    };
    if handle.is_empty() {
        handle = format!("npc{}", idx + 1);
    }
    if !seen_handles.insert(handle.clone()) {
        handle = format!("{}{}", handle, idx + 1);
        seen_handles.insert(handle.clone());
    }

    let gender_type = truncate_chars(item["gender_type"].as_str().unwrap_or("Male"), 28);
    let description = truncate_chars(item["description"].as_str().unwrap_or(""), 160);
    let behavior = truncate_chars(item["behavior"].as_str().unwrap_or(""), 160);
    let starting_relation =
        normalize_relation(item["starting_relation"].as_str().unwrap_or("Acquaintance"));
    let routine_preset =
        normalize_routine(item["routine_preset"].as_str().unwrap_or("Always Online"));
    let social_standing =
        truncate_chars(item["social_standing"].as_str().unwrap_or("Well-known"), 28);
    let secret_raw = truncate_chars(item["secret_fact"].as_str().unwrap_or(""), 140);
    let secret_fact = if secret_raw.is_empty() {
        None
    } else {
        Some(secret_raw)
    };

    Some(GeneratedCastMember {
        name,
        handle,
        gender_type: if gender_type.is_empty() {
            "Male".into()
        } else {
            gender_type
        },
        description,
        behavior,
        starting_relation,
        routine_preset,
        social_standing: if social_standing.is_empty() {
            "Well-known".into()
        } else {
            social_standing
        },
        secret_fact,
    })
}

pub fn generate_cast(
    settings: &EngineSettings,
    story_title: &str,
    story_description: &str,
    genre: &str,
    count: usize,
    avoid_names: &[String],
) -> (Vec<GeneratedCastMember>, GenMeta) {
    let target = count.clamp(1, 12);
    let avoid_lc: Vec<String> = avoid_names
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    let max_tokens = ((target as u32) * 180).clamp(560, 1600);
    let clean_title = if story_title.trim().is_empty() {
        "Untitled Story"
    } else {
        story_title.trim()
    };
    let clean_desc = if story_description.trim().is_empty() {
        "Social drama, friendships, rivalries, rumors, and late-night texts."
    } else {
        story_description.trim()
    };
    let gender_plan = build_gender_mix_plan(target);

    if settings.mode == "local_http" || settings.mode == "embedded_gguf" {
        let system_prompt = "You are the casting director for an interactive texting story game. Follow every step strictly and respond ONLY with a valid JSON array (no markdown fences, no prose).";
        let avoid_note = if avoid_names.is_empty() {
            String::new()
        } else {
            format!(
                "\n- BANNED NAMES (already used — invent completely different names): {}",
                avoid_names.join(", ")
            )
        };
        let seed_tag = &uuid::Uuid::new_v4().to_string()[..8];
        let user_prompt = format!(
            "Story Title: {clean_title}\nGenre: {}\nPremise: {clean_desc}\n\nCASTING DIRECTION (follow step by step):\n1. The user selected exactly {target} characters. Create {target} brand-new, realistic, culturally diverse first-and-last names that fit this story's setting. Do NOT invent cliché names or reuse names.{avoid_note}\n2. Gender mix: {gender_plan}. Assign each character's exact gender_type (\"Male\", \"Female\", or \"Non-binary\").\n3. For EACH character, build a distinct profile:\n   - handle: short lowercase username (no @)\n   - description: 1 vivid sentence about who they are in {clean_title}\n   - behavior: how they actually text on a phone (casual, dry, warm, blunt, teasing, chaotic — NEVER formal or corporate)\n   - starting_relation: mix across the cast (Stranger | Acquaintance | Friend | Best Friend | Rival | Crush | Ex)\n   - routine_preset: (Student | Night Owl | Athlete | Early Bird | Always Online)\n   - social_standing: (Low-key | Rising | Well-known | Popular | Influencer | Outsider | Inner Circle)\n   - secret_fact: 1 specific hidden secret tied to the premise\n4. Return ONLY a JSON array of exactly {target} objects with keys: name, handle, gender_type, description, behavior, starting_relation, routine_preset, social_standing, secret_fact.\n[variation:{seed_tag}]",
            genre.trim(),
        );
        let (res, attempted, latency) = dispatch_story_llm(
            settings,
            system_prompt,
            &user_prompt,
            "root ::= .*",
            max_tokens,
            Some(0.92),
        );
        let mut seen_handles = std::collections::HashSet::new();
        let mut out = Vec::new();
        if let Ok(ref raw) = res {
            if let Some(Value::Array(arr)) = extract_json_value(raw) {
                for item in arr.into_iter().take(target) {
                    if let Some(member) = parse_cast_member(&item, out.len(), &mut seen_handles) {
                        let lower_name = member.name.to_ascii_lowercase();
                        if !avoid_lc.contains(&lower_name)
                            && !out.iter().any(|m: &GeneratedCastMember| m.name.eq_ignore_ascii_case(&member.name))
                        {
                            out.push(member);
                        }
                    }
                }
            }
        }

        // If the 1B model returned fewer than `target` characters, generate the missing ones 1-by-1
        let mut retries = 0usize;
        while out.len() < target && retries < 3 && res.is_ok() {
            retries += 1;
            let wanted_gender = if out.iter().filter(|m| m.gender_type.eq_ignore_ascii_case("Male")).count()
                <= out.iter().filter(|m| m.gender_type.eq_ignore_ascii_case("Female")).count()
            {
                "Male"
            } else {
                "Female"
            };
            let used_names: Vec<String> = avoid_names
                .iter()
                .cloned()
                .chain(out.iter().map(|m| m.name.clone()))
                .collect();
            let single_prompt = format!(
                "Story: {clean_title} ({}) — {clean_desc}\nCreate 1 brand-new {wanted_gender} character NOT named: {}.\nReturn ONLY a JSON object with keys: name, handle, gender_type, description, behavior, starting_relation, routine_preset, social_standing, secret_fact.\n[variation:{}]",
                genre.trim(),
                used_names.join(", "),
                &uuid::Uuid::new_v4().to_string()[..6],
            );
            if let (Ok(raw_one), _, _) = dispatch_story_llm(
                settings,
                "Respond ONLY with 1 valid JSON object (no markdown fences, no prose).",
                &single_prompt,
                "root ::= .*",
                260,
                Some(0.92),
            ) {
                if let Some(obj) = extract_json_object(&raw_one) {
                    if let Some(member) = parse_cast_member(&obj, out.len(), &mut seen_handles) {
                        if !used_names.iter().any(|n| n.eq_ignore_ascii_case(&member.name)) {
                            out.push(member);
                        }
                    }
                }
            }
        }

        if !out.is_empty() {
            if out.len() < target {
                let mut skip = avoid_lc.clone();
                for m in &out {
                    skip.push(m.name.to_ascii_lowercase());
                }
                let extras = offline_generate_cast(genre, target - out.len(), &skip);
                out.extend(extras);
            }
            return (
                out,
                GenMeta {
                    source: attempted,
                    latency_ms: latency,
                    error: None,
                },
            );
        }

        let fallback_err = res.err().or_else(|| Some("Could not parse cast JSON array".into()));
        let cast = offline_generate_cast(genre, target, &avoid_lc);
        return (
            cast,
            GenMeta {
                source: if attempted == "local_http" {
                    "http_fallback".into()
                } else if attempted == "embedded_gguf" {
                    "embedded_gguf_fallback".into()
                } else {
                    "offline_sim".into()
                },
                latency_ms: latency,
                error: fallback_err,
            },
        );
    }

    (
        offline_generate_cast(genre, target, &avoid_lc),
        GenMeta {
            source: "offline_sim".into(),
            latency_ms: None,
            error: None,
        },
    )
}

fn normalize_relation(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "stranger" => "Stranger",
        "friend" => "Friend",
        "best friend" | "bestfriend" => "Best Friend",
        "rival" | "enemy" => "Rival",
        "crush" => "Crush",
        "ex" => "Ex",
        _ => "Acquaintance",
    }
    .to_string()
}

fn normalize_routine(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "student" => "Student",
        "night owl" | "nightowl" => "Night Owl",
        "athlete" => "Athlete",
        "early bird" | "earlybird" => "Early Bird",
        _ => "Always Online",
    }
    .to_string()
}

fn offline_generate_cast(genre: &str, count: usize, avoid_names_lc: &[String]) -> Vec<GeneratedCastMember> {
    let pool: &[(&str, &str, &str, &str, &str, &str, &str, &str, &str)] = &[
        (
            "Maya Lin", "mayalin", "Female", "Popular",
            "Student council VP who knows every rumor before it hits the feed.",
            "Acts calm and unbothered in public, dry and sarcastic in private DMs. Always suspicious of new people.",
            "Acquaintance", "Early Bird",
            "She leaked last semester's group chat screenshot to protect a friend.",
        ),
        (
            "Devon Brooks", "dbrooks", "Male", "Rising",
            "Transfer photographer with a camera always strapped around his neck.",
            "Observant, dryly funny, hates fake politeness, loyal once you earn trust.",
            "Friend", "Night Owl",
            "He is leaving town after finals unless someone gives him a reason to stay.",
        ),
        (
            "Sora Takahashi", "sorat", "Non-binary", "Influencer",
            "Late-night playlist curator and campus micro-influencer with receipts on everyone.",
            "Teasing, chaotic on the timeline, surprisingly soft one-on-one.",
            "Stranger", "Always Online",
            "Runs an anonymous gossip account nobody has traced back yet.",
        ),
        (
            "Caleb Mercer", "calebm", "Male", "Elite",
            "Varsity captain raised in old money who hates losing control of the room.",
            "Blunt, proud, territorial in public, secretly anxious about living up to family.",
            "Rival", "Athlete",
            "Failed an important tryout check and bribed no one—just hid the letter.",
        ),
        (
            "Nadia Al-Mansoor", "nadia_m", "Female", "Well-known",
            "Debate lead and sharp observer who reads subtext faster than anyone else.",
            "Calm, witty, allergic to excuses, remembers every promise you make.",
            "Acquaintance", "Student",
            "Already suspects two people in the circle are lying about Friday night.",
        ),
        (
            "Theo Vance", "theov", "Male", "Outsider",
            "Garage guitarist who skips half the parties and somehow still steals attention.",
            "Detached at first, deadpan humor, fiercely protective when pushed.",
            "Crush", "Night Owl",
            "Wrote a song about someone in the group and swore it was about a stranger.",
        ),
        (
            "Priya Nair", "priyan", "Female", "Inner Circle",
            "Event organizer who keeps the social calendar running and holds every spare key.",
            "Warm, high-energy, secretly keeps score when people bail on plans.",
            "Best Friend", "Always Online",
            "Has a backup plan to drop out of the friend group if the drama spills over.",
        ),
        (
            "Kai Okafor", "kai_o", "Male", "Popular",
            "Streetwear reseller and smooth talker who turns every awkward silence into a joke.",
            "Charismatic, impulsive, deflects serious talks with memes until cornered.",
            "Friend", "Student",
            "Owes a favor to the one person everyone else wants to avoid.",
        ),
        (
            "Elena Rostova", "elenar", "Female", "Elite",
            "Quiet heiress and chess prodigy whose one-line posts start entire threads.",
            "Minimalist texter, surgical honesty, fascinated by people who don't flinch.",
            "Stranger", "Early Bird",
            "Turned down a prestigious transfer just to see how this year plays out.",
        ),
        (
            "Remy Delgado", "remyd", "Non-binary", "Low-key",
            "Coffee shop barista who hears every confession after midnight.",
            "Grounded, sarcastic, allergic to drama yet somehow always in the middle of it.",
            "Acquaintance", "Night Owl",
            "Knows who actually started the rumor that kicked everything off.",
        ),
        (
            "Tessa Kim", "tessak", "Female", "Rising",
            "Ambitious student journalist chasing a story bigger than the school paper.",
            "Curious, relentless, polite while asking dangerously specific questions.",
            "Rival", "Student",
            "Her biggest draft mentions your handle by name.",
        ),
        (
            "Julian Park", "julianp", "Male", "Low-key",
            "Ex-friend who disappeared for a summer and came back completely different.",
            "Polite on the surface, lingering tension, chooses every word like a trap.",
            "Ex", "Always Online",
            "Still has the old messages saved from before you stopped talking.",
        ),
    ];

    let genre_flavor = match genre.trim().to_ascii_lowercase().as_str() {
        "dark fantasy" => " — rumored to carry an old oath.",
        "sci-fi" => " — plugged into off-grid comms.",
        "thriller" => " — watching exits first.",
        _ => "",
    };

    // UUID-seeded Fisher-Yates shuffle so fallback casts aren't always Maya/Devon/Sora/Caleb
    let mut indices: Vec<usize> = (0..pool.len()).collect();
    let seed_bytes = *uuid::Uuid::new_v4().as_bytes();
    let mut rng_state = u64::from_le_bytes([
        seed_bytes[0], seed_bytes[1], seed_bytes[2], seed_bytes[3],
        seed_bytes[4], seed_bytes[5], seed_bytes[6], seed_bytes[7],
    ]);
    for i in (1..indices.len()).rev() {
        rng_state = rng_state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let j = (rng_state as usize) % (i + 1);
        indices.swap(i, j);
    }
    let filtered: Vec<usize> = indices
        .iter()
        .copied()
        .filter(|&i| !avoid_names_lc.contains(&pool[i].0.to_ascii_lowercase()))
        .collect();
    let order = if filtered.is_empty() { indices } else { filtered };

    (0..count)
        .map(|i| {
            let entry = pool[order[i % order.len()]];
            let suffix = if i >= order.len() {
                format!("{}", (i / order.len()) + 1)
            } else {
                String::new()
            };
            GeneratedCastMember {
                name: format!("{}{}", entry.0, if suffix.is_empty() { "".into() } else { format!(" {suffix}") }),
                handle: format!("{}{}", entry.1, suffix),
                gender_type: entry.2.to_string(),
                social_standing: entry.3.to_string(),
                description: format!("{}{}", entry.4, genre_flavor),
                behavior: entry.5.to_string(),
                starting_relation: entry.6.to_string(),
                routine_preset: entry.7.to_string(),
                secret_fact: Some(entry.8.to_string()),
            }
        })
        .collect()
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InitialEdgeDraft {
    pub from_name: String,
    pub to_name: String,
    pub affinity: i64,
    pub trust: i64,
    pub tension: i64,
    pub label: String,
}

/// Pass 0: Generates an asymmetric social web of NPC<->NPC edges plus reverse NPC->Player edges.
pub fn generate_initial_relationships(
    settings: &EngineSettings,
    story_title: &str,
    story_desc: &str,
    player_name: &str,
    cast_names: &[String],
) -> Vec<InitialEdgeDraft> {
    if cast_names.len() < 2 {
        return Vec::new();
    }
    if settings.mode == "local_http" || settings.mode == "embedded_gguf" {
        let sys = "Return ONLY a JSON array of directional social edges between characters. Each object: from, to, affinity (-100..100), trust (-100..100), tension (0..100), label (short role like Friends, Rivals, Distrust, Allies, Crush, Cautious). Include NPC-to-NPC rivalries/alliances and reverse NPC-to-player impressions.";
        let usr = format!(
            "Story: {} — {}\nPlayer: {}\nNPCs: {}\nGenerate 4 to 8 directional edges.",
            story_title,
            story_desc,
            player_name,
            cast_names.join(", ")
        );
        let (res, _, _) = dispatch_story_llm(settings, sys, &usr, "root ::= .*", 480, Some(0.65));
        if let Ok(raw) = res {
            if let Some(Value::Array(arr)) = extract_json_value(&raw) {
                let valid_lc: std::collections::HashSet<String> = cast_names
                    .iter()
                    .chain(std::iter::once(&player_name.to_string()))
                    .map(|n| n.trim().to_ascii_lowercase())
                    .collect();
                let mut out = Vec::new();
                for item in arr.into_iter().take(12) {
                    let from_name = item["from"].as_str().unwrap_or("").trim().to_string();
                    let to_name = item["to"].as_str().unwrap_or("").trim().to_string();
                    if from_name.is_empty()
                        || to_name.is_empty()
                        || from_name.eq_ignore_ascii_case(&to_name)
                        || !valid_lc.contains(&from_name.to_ascii_lowercase())
                        || !valid_lc.contains(&to_name.to_ascii_lowercase())
                    {
                        continue;
                    }
                    out.push(InitialEdgeDraft {
                        from_name,
                        to_name,
                        affinity: clamp_i64(item["affinity"].as_i64().unwrap_or(10), -100, 100),
                        trust: clamp_i64(item["trust"].as_i64().unwrap_or(10), -100, 100),
                        tension: clamp_i64(item["tension"].as_i64().unwrap_or(20), 0, 100),
                        label: truncate_chars(item["label"].as_str().unwrap_or("Acquaintance"), 24),
                    });
                }
                if !out.is_empty() {
                    return out;
                }
            }
        }
    }

    // Deterministic asymmetric triangle fallback so the graph is never isolated spokes
    let mut out = Vec::new();
    for i in 0..cast_names.len() {
        let next = (i + 1) % cast_names.len();
        if i != next {
            let (aff, tr, ten, lbl) = if i % 2 == 0 {
                (-35, -25, 62, "Rivals")
            } else {
                (42, 30, 18, "Allies")
            };
            out.push(InitialEdgeDraft {
                from_name: cast_names[i].clone(),
                to_name: cast_names[next].clone(),
                affinity: aff,
                trust: tr,
                tension: ten,
                label: lbl.to_string(),
            });
        }
        // Asymmetric reverse edge NPC -> Player
        out.push(InitialEdgeDraft {
            from_name: cast_names[i].clone(),
            to_name: player_name.to_string(),
            affinity: 12 - (i as i64 * 4),
            trust: 8,
            tension: 20 + (i as i64 * 7),
            label: if i == 0 { "Curious" } else { "Cautious" }.to_string(),
        });
    }
    out
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScriptedEventDraft {
    pub day_offset: i64,
    pub hour: i64,
    pub title: String,
    pub description: String,
    pub location: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UserEventEvaluation {
    pub verdict: String, // "accepted" | "adapted" | "pivoted"
    pub director_note: String,
    pub final_title: String,
    pub final_description: String,
    pub pivot_updates: Vec<(i64, String, String)>, // (event_id, new_title, new_desc)
    pub source: String,
    pub error: Option<String>,
}

pub fn generate_ten_day_script(
    settings: &EngineSettings,
    story_title: &str,
    story_desc: &str,
    genre: &str,
    cast_names: &[String],
) -> Vec<ScriptedEventDraft> {
    if settings.mode == "local_http" || settings.mode == "embedded_gguf" {
        let sys = "You are a narrative director for a social story game. Respond ONLY as a JSON array of 6 upcoming story events spread across Days 1 to 10. Each object must have: day_offset (integer 0..9), hour (integer 8..22), title (short catchy event name), description (1 vivid sentence about what happens), location (short place name).";
        let usr = format!(
            "Story: {} ({}). Premise: {}. Cast: {}. Write a 10-day escalating arc of social scenarios, twists, and meetups.",
            story_title,
            genre,
            story_desc,
            if cast_names.is_empty() { "the cast".to_string() } else { cast_names.join(", ") }
        );
        let (res, _, _) = dispatch_story_llm(settings, sys, &usr, "root ::= .*", 520, Some(0.8));
        if let Ok(raw) = res {
            if let Some(Value::Array(arr)) = extract_json_value(&raw) {
                let mut out = Vec::new();
                for item in arr.into_iter().take(8) {
                    let title = truncate_chars(item["title"].as_str().unwrap_or(""), 60);
                    let description = truncate_chars(item["description"].as_str().unwrap_or(""), 180);
                    if title.is_empty() || description.is_empty() {
                        continue;
                    }
                    let day_offset = clamp_i64(item["day_offset"].as_i64().unwrap_or(out.len() as i64 + 1), 0, 9);
                    let hour = clamp_i64(item["hour"].as_i64().unwrap_or(17), 7, 23);
                    let location = truncate_chars(item["location"].as_str().unwrap_or("Downtown"), 40);
                    out.push(ScriptedEventDraft {
                        day_offset,
                        hour,
                        title,
                        description,
                        location: if location.is_empty() { "Main Hub".into() } else { location },
                    });
                }
                if out.len() >= 3 {
                    out.sort_by_key(|e| (e.day_offset, e.hour));
                    return out;
                }
            }
        }
    }

    let c1 = cast_names.first().cloned().unwrap_or_else(|| "the group".into());
    let c2 = cast_names.get(1).cloned().unwrap_or_else(|| c1.clone());
    vec![
        ScriptedEventDraft {
            day_offset: 0,
            hour: 16,
            title: format!("{} Kickoff Meetup", truncate_chars(story_title, 28)),
            description: format!("Everyone crosses paths after the first rush — {} is already stirring the timeline.", c1),
            location: "Main Courtyard".into(),
        },
        ScriptedEventDraft {
            day_offset: 1,
            hour: 19,
            title: "Group Chat Leak".into(),
            description: format!("A screenshot starts making the rounds and {} wants to know whose side you're on.", c2),
            location: "Online / Feed".into(),
        },
        ScriptedEventDraft {
            day_offset: 3,
            hour: 20,
            title: "Late-Night Hangout".into(),
            description: format!("An unplanned hangout turns into honest confessions after dark with {}.", c1),
            location: "Rooftop Cafe".into(),
        },
        ScriptedEventDraft {
            day_offset: 5,
            hour: 15,
            title: "Public Rivalry Flare-Up".into(),
            description: format!("Tension boils over in front of everyone — {} posts something impossible to ignore.", c2),
            location: "Central Plaza".into(),
        },
        ScriptedEventDraft {
            day_offset: 7,
            hour: 21,
            title: "Secret Invitation".into(),
            description: format!("{} sends a private invite that could shift every alliance in {}.", c1, truncate_chars(story_title, 24)),
            location: "After-Hours Lounge".into(),
        },
        ScriptedEventDraft {
            day_offset: 9,
            hour: 19,
            title: "Day 10 Turning Point".into(),
            description: "All the rumors, alliances, and choices from the past ten days collide in one night.".into(),
            location: "Main Venue".into(),
        },
    ]
}

pub fn evaluate_user_event(
    settings: &EngineSettings,
    story_title: &str,
    story_desc: &str,
    current_day: i64,
    event_title: &str,
    event_desc: &str,
    upcoming_events: &[(i64, String, String)],
) -> UserEventEvaluation {
    let mut llm_err: Option<String> = None;
    let mut attempted_src = "offline_sim".to_string();
    if settings.mode == "local_http" || settings.mode == "embedded_gguf" {
        let upcoming_block = if upcoming_events.is_empty() {
            "(none)".to_string()
        } else {
            upcoming_events
                .iter()
                .map(|(id, t, d)| format!("#{id}: {t} — {d}"))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let sys = "You are the AI Story Director. Respond ONLY with a compact JSON object (no prose): {\"verdict\":\"accepted|adapted|pivoted\",\"director_note\":\"1 short sentence\",\"final_title\":\"...\",\"final_description\":\"...\",\"pivot_updates\":[{\"id\":1,\"title\":\"...\",\"description\":\"...\"}]}";
        let usr = format!(
            "Story: {} — {}\nCurrent Day: {}\nPlayer proposed event: {} — {}\nUpcoming scripted events:\n{}",
            story_title, story_desc, current_day, event_title, event_desc, upcoming_block
        );
        let (res, source, _) = dispatch_story_llm(settings, sys, &usr, "root ::= .*", 480, Some(0.30));
        attempted_src = source.clone();
        match res {
            Ok(raw) => {
                if let Some(obj) = extract_json_object(&raw) {
                    let raw_verdict = obj["verdict"].as_str().unwrap_or("accepted").to_ascii_lowercase();
                    let verdict = match raw_verdict.as_str() {
                        "adapted" => "adapted",
                        "pivoted" => "pivoted",
                        _ => "accepted",
                    }
                    .to_string();
                    let director_note = truncate_chars(
                        obj["director_note"]
                            .as_str()
                            .unwrap_or("Integrated into the active story timeline."),
                        200,
                    );
                    let final_title = truncate_chars(
                        obj["final_title"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(event_title),
                        64,
                    );
                    let final_description = truncate_chars(
                        obj["final_description"]
                            .as_str()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or(event_desc),
                        220,
                    );
                    let mut pivot_updates = Vec::new();
                    if let Some(arr) = obj.get("pivot_updates").and_then(|v| v.as_array()) {
                        for p in arr.iter().take(4) {
                            if let Some(id) = p["id"].as_i64() {
                                let nt = truncate_chars(p["title"].as_str().unwrap_or(""), 64);
                                let nd = truncate_chars(p["description"].as_str().unwrap_or(""), 180);
                                if !nt.is_empty() && !nd.is_empty() {
                                    pivot_updates.push((id, nt, nd));
                                }
                            }
                        }
                    }
                    return UserEventEvaluation {
                        verdict,
                        director_note,
                        final_title,
                        final_description,
                        pivot_updates,
                        source,
                        error: None,
                    };
                }
                llm_err = Some("Director returned invalid JSON".to_string());
            }
            Err(e) => {
                llm_err = Some(e);
            }
        }
    }

    // Smart deterministic reconciliation when offline or fallback
    let lower = format!("{} {}", event_title, event_desc).to_ascii_lowercase();
    let big_twist = [
        "expel", "fight", "reveal", "party", "leave", "secret", "breakup", "fire", "attack",
        "order", "obey", "listen", "date", "hate", "love", "rival", "crush", "friend", "rule",
        "twist", "must",
    ]
    .iter()
    .any(|kw| lower.contains(kw));
    let fallback_source = if attempted_src == "embedded_gguf" {
        "embedded_gguf_fallback"
    } else if attempted_src == "local_http" {
        "http_fallback"
    } else {
        "offline_sim"
    }
    .to_string();

    if big_twist && !upcoming_events.is_empty() {
        let mut updates = Vec::new();
        if let Some((first_id, first_title, _)) = upcoming_events.first() {
            updates.push((
                *first_id,
                format!("Fallout: {}", truncate_chars(event_title, 42)),
                format!(
                    "Everyone is still reeling from '{}' — '{}' now centers on dealing with the aftermath.",
                    truncate_chars(event_title, 42),
                    truncate_chars(first_title, 36)
                ),
            ));
        }
        UserEventEvaluation {
            verdict: "pivoted".into(),
            director_note: format!(
                "Accepted & pivoted the upcoming timeline so the cast reacts directly to '{}'.",
                truncate_chars(event_title, 48)
            ),
            final_title: truncate_chars(event_title, 64),
            final_description: truncate_chars(event_desc, 220),
            pivot_updates: updates,
            source: fallback_source,
            error: llm_err,
        }
    } else {
        UserEventEvaluation {
            verdict: "accepted".into(),
            director_note: format!(
                "Fits right into {} — added to the active story flow.",
                truncate_chars(story_title, 36)
            ),
            final_title: truncate_chars(event_title, 64),
            final_description: truncate_chars(event_desc, 220),
            pivot_updates: Vec::new(),
            source: fallback_source,
            error: llm_err,
        }
    }
}