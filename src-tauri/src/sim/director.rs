use rusqlite::{params, Connection};

use crate::db::memory::{insert_memory, retrieve_scored_memories, NewMemory};
use crate::error::AppResult;
use crate::models::ClockState;
use crate::sim::stats::compute_post_engagement;

pub fn offline_generate_post(
    name: &str,
    behavior: &str,
    gender_type: &str,
    player_handle: &str,
    clock: &ClockState,
    seed: i64,
    topic_hint: Option<&str>,
) -> (String, String, String) {
    let slot = clock.slot_name.as_str();
    let lower_b = behavior.to_lowercase();
    let tone_sarcastic = lower_b.contains("sarcas") || lower_b.contains("dry") || lower_b.contains("petty");
    let tone_warm = lower_b.contains("warm") || lower_b.contains("loyal") || lower_b.contains("kind");

    let text = if let Some(topic) = topic_hint {
        format!(
            "{} — everyone acting shocked about it at {} in {} weather.",
            topic, clock.short_time, clock.weather.to_lowercase()
        )
    } else {
        let pool: Vec<String> = match slot {
            "Early Morning" => vec![
                format!("alarm went off way too early for a {} morning.", clock.weekday.to_lowercase()),
                format!("{} sky outside looks unreal today. barely awake though.", clock.weather.to_lowercase()),
                format!("if @{} actually shows up on time today i owe everyone snacks.", player_handle),
                format!("coffee first, drama second. nobody test me before 9am."),
                format!("already hearing rumors and it's barely {}.", clock.short_time),
                format!("new {} energy — let's see who actually keeps their word today.", clock.weekday.to_lowercase()),
                format!("someone tell @{} the whole group chat is already awake.", player_handle),
            ],
            "Late Night" | "Dead of Night" => vec![
                format!("why is half the timeline still awake at {}?", clock.short_time),
                format!("honestly {} nights hit different when nobody is performing for the crowd.", clock.weather.to_lowercase()),
                format!("subtweet of the night: you know who you are. @{}.", player_handle),
            ],
            "Afternoon" => vec![
                format!("team energy after lunch is either 100 or zero. no in-between."),
                format!("nobody talk to me until this {} slump passes.", clock.weekday.to_lowercase()),
                format!("some people talk loud in public and go quiet in DMs. wild."),
            ],
            _ => vec![
                format!("keeping quiet today and watching who tells on themselves first."),
                format!("{} {} vibes: chaos feels slightly behind schedule.", clock.weekday, clock.weather.to_lowercase()),
                format!("lowkey curious what @{} is actually planning next.", player_handle),
            ],
        };
        let idx = (seed.unsigned_abs() as usize) % pool.len();
        let mut chosen = pool[idx].clone();
        if tone_sarcastic && !chosen.contains("?") {
            chosen.push_str(" thrilling.");
        } else if tone_warm && slot == "Late Night" {
            chosen.push_str(" hope everyone gets some rest.");
        }
        let _ = (name, gender_type);
        chosen
    };

    let mood = if tone_sarcastic { "petty" } else if slot == "Late Night" { "vulnerable" } else { "neutral" };
    let tag = if text.contains('@') { "mention" } else { "daily" };
    (text, mood.to_string(), tag.to_string())
}

pub fn offline_generate_dm_reply(
    npc_name: &str,
    behavior: &str,
    player_msg: &str,
    relation_label: &str,
    affinity: i64,
    clock: &ClockState,
    memory_recall: Option<&str>,
    was_asleep_breakthrough: bool,
) -> (String, i64, i64, i64, f64, f64, String, i64, String) {
    let lower = player_msg.to_lowercase();
    let warm = lower.contains("sorry") || lower.contains("thanks") || lower.contains("care") || lower.contains("proud") || lower.contains("help");
    let teasing = lower.contains("?") && (lower.contains("scared") || lower.contains("mad") || lower.contains("actually"));
    let aggressive = lower.contains("shut up") || lower.contains("fake") || lower.contains("annoying") || lower.contains("hate") || lower.contains("back off");
    let sarcastic_npc = behavior.to_lowercase().contains("sarcas") || behavior.to_lowercase().contains("dry");

    let (reply, aff_d, trust_d, tension_d, aura_d, humor_d, mood, imp) = if was_asleep_breakthrough {
        (
            format!("it is {}... you are lucky i even checked my phone. what happened?", clock.short_time),
            1, 2, 6, 0.5, 0.0, "sleepy", 6
        )
    } else if aggressive {
        let r = if affinity < -10 || relation_label.contains("Rival") {
            "say that again face to face tomorrow instead of hiding behind a screen."
        } else {
            "wow. alright, noted. don't expect me to cover for you next time."
        };
        (r.to_string(), -9, -7, 14, -0.3, 0.0, "angry", 7)
    } else if warm {
        let r = if sarcastic_npc {
            "rare moment of honesty from you. i'll frame it and hang it up.".to_string()
        } else {
            "honestly didn't expect that from you. glad we're cool right now.".to_string()
        };
        (r, 7, 6, -5, 0.8, 0.3, "happy", 6)
    } else if teasing {
        let r = if clock.slot_name == "Late Night" {
            "bold question to ask at this hour. maybe both."
        } else {
            "don't read into it too much... unless you want to."
        };
        (r.to_string(), 4, 2, 5, 1.1, 0.9, "flirty", 5)
    } else if memory_recall.is_some() {
        (
            "got it. still keeping an eye on how things play out today — don't vanish on me.".to_string(),
            2, 1, 1, 0.4, 0.2, "neutral", 2
        )
    } else {
        (
            format!("heard you. {} weather matches the mood today — just don't slip up later.", clock.weather.to_lowercase()),
            2, 1, 0, 0.3, 0.4, "neutral", 2
        )
    };

    let _ = npc_name;
    let mem_note = if is_filler_dm(player_msg) {
        String::new()
    } else if aggressive {
        "They pushed back harshly over text.".to_string()
    } else if warm {
        "They said something surprisingly kind over text.".to_string()
    } else if teasing {
        "They teased over text and kept the banter light.".to_string()
    } else {
        let snippet = player_msg.trim().chars().take(64).collect::<String>();
        format!("They brought up: \"{}\".", snippet)
    };
    (reply, aff_d, trust_d, tension_d, aura_d, humor_d, mood.to_string(), imp, mem_note)
}

fn is_filler_dm(s: &str) -> bool {
    let clean = s
        .trim()
        .to_ascii_lowercase()
        .trim_matches(|c: char| !c.is_alphanumeric() && !c.is_whitespace())
        .to_string();
    if clean.len() <= 3 {
        return true;
    }
    matches!(
        clean.as_str(),
        "hey" | "hi" | "hello" | "yo" | "sup" | "ok" | "okay" | "yes" | "yeah" | "yep"
            | "no" | "nope" | "nah" | "really" | "seriously" | "lol" | "lmao" | "cool"
            | "nice" | "sure" | "true" | "same" | "huh" | "wait" | "what" | "wyd" | "idk"
    )
}

pub fn offline_generate_reply_to_post(
    npc_name: &str,
    behavior: &str,
    post_content: &str,
    clock: &ClockState,
) -> (String, i64, f64, f64, String) {
    let l = post_content.to_lowercase();
    let sarcastic = behavior.to_lowercase().contains("dry") || behavior.to_lowercase().contains("sarcas");
    let reply = if l.contains("practice") || l.contains("gym") || l.contains("team") {
        "just be on time tomorrow and we're good."
    } else if sarcastic {
        "big words for the timeline. let's see how this ages."
    } else if clock.slot_name == "Late Night" {
        "not this right before midnight lol"
    } else {
        "okay wait I actually respect this take."
    };
    let note = format!("{} replied to a post: \"{}\".", npc_name, post_content.chars().take(52).collect::<String>());
    (reply.to_string(), 3, 0.7, 0.6, note)
}

pub fn seed_opening_posts(conn: &Connection, clock: &ClockState, player_id: &str, player_handle: &str) -> AppResult<()> {
    let mut npcs: Vec<(String, String, String, String, i64, f64)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, name, behavior, gender_type, followers, aura FROM characters WHERE is_player = 0 LIMIT 4",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })?;
        for r in rows {
            npcs.push(r?);
        }
    }

    for (i, (id, name, behavior, gender, followers, aura)) in npcs.iter().enumerate() {
        let offset = ((npcs.len() - i) * 18) as i64;
        let post_min = (clock.elapsed_minutes - offset).max(0);
        let (content, mood, tag) = offline_generate_post(
            name,
            behavior,
            gender,
            player_handle,
            clock,
            post_min + i as i64 * 17,
            None,
        );
        let (likes, reposts) = compute_post_engagement(*followers, *aura, &mood, post_min + 9);
        conn.execute(
            "INSERT INTO posts (author_id, content, mood, topic_tag, target_char_id, game_day, game_time_label, created_at_min, likes_count, reposts_count, is_gossip_post)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,0)",
            params![
                id,
                content,
                mood,
                tag,
                if tag == "mention" { Some(player_id) } else { None },
                clock.game_day,
                clock.display_label,
                post_min,
                likes,
                reposts
            ],
        )?;
        let post_id = conn.last_insert_rowid();
        if i == 0 && npcs.len() > 1 {
            let (rep_id, rep_name, rep_beh, _, _, _) = &npcs[1];
            let (rtext, _, _, _, _) = offline_generate_reply_to_post(rep_name, rep_beh, &content, clock);
            conn.execute(
                "INSERT INTO post_replies (post_id, author_id, content, game_day, game_time_label, created_at_min, likes_count)
                 VALUES (?1,?2,?3,?4,?5,?6,12)",
                params![post_id, rep_id, rtext, clock.game_day, clock.display_label, post_min + 4],
            )?;
        }
        insert_memory(
            conn,
            NewMemory {
                owner_char_id: id,
                subject_char_id: Some(player_id),
                clock,
                location: Some("Feed"),
                memory_kind: "episodic",
                visibility: "public",
                confidence: 1.0,
                importance: 3,
                emotional_salience: 0.25,
                is_pinned: false,
                source_event_id: None,
                source_type: "post",
                memory_text: &format!("{} posted: {}", name, content),
            },
        )?;
    }

    // Seed welcome DM from first NPC so inbox is immediately alive
    if let Some((npc_id, npc_name, _, _, _, _)) = npcs.first() {
        let thread_id = format!("dm_{}", npc_id);
        let opener = format!(
            "hey @{}. just saw your name pop up. keep your head down before practice starts.",
            player_handle
        );
        conn.execute(
            "INSERT OR IGNORE INTO dm_threads (id, npc_id, unread_count, last_message_min, last_preview)
             VALUES (?1,?2,1,?3,?4)",
            params![thread_id, npc_id, clock.elapsed_minutes, opener],
        )?;
        conn.execute(
            "INSERT INTO dm_messages (thread_id, sender_id, content, delivery_state, game_day, game_time_label, created_at_min)
             VALUES (?1,?2,?3,'read',?4,?5,?6)",
            params![thread_id, npc_id, opener, clock.game_day, clock.display_label, clock.elapsed_minutes],
        )?;
        let actors = serde_json::to_string(&vec![npc_name])?;
        conn.execute(
            "INSERT INTO notifications (kind, actor_names_json, preview_text, game_day, game_time_label, created_at_min, is_read)
             VALUES ('mention', ?1, ?2, ?3, ?4, ?5, 0)",
            params![actors, opener, clock.game_day, clock.display_label, clock.elapsed_minutes],
        )?;
    }
    let _ = retrieve_scored_memories;
    Ok(())
}


pub fn get_recent_post_openers(conn: &Connection, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(mut stmt) = conn.prepare("SELECT content FROM posts ORDER BY id DESC LIMIT ?1") {
        if let Ok(rows) = stmt.query_map(params![limit as i64], |r| r.get::<_, String>(0)) {
            for r in rows.flatten() {
                out.push(r.chars().take(48).collect());
            }
        }
    }
    out
}
