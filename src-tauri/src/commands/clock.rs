use rusqlite::{params, Connection};
use tauri::State;

use crate::db::memory::{insert_memory, record_raw_event, NewMemory};
use crate::error::{AppError, AppResult};
use crate::models::{ClockState, EngineSettings, TimeAdvanceResult};
use crate::sim::clock::{
    current_clock, minutes_until_morning_8am, minutes_until_next_slot, real_unix_now,
    set_elapsed_minutes,
};
use crate::sim::consolidation::run_sleep_consolidation;
use crate::sim::director::offline_generate_dm_reply;
use crate::sim::schedules::get_live_availability;
use crate::sim::stats::compute_post_engagement;
use crate::ai::engine::generate_social_post;
use crate::state::AppState;

pub fn advance_clock_and_simulate(
    conn: &Connection,
    settings: &EngineSettings,
    minutes: i64,
) -> AppResult<TimeAdvanceResult> {
    let old_clock = current_clock(conn)?;
    let new_elapsed = old_clock.elapsed_minutes + minutes.max(1);
    let clock = set_elapsed_minutes(conn, new_elapsed, real_unix_now())?;

    record_raw_event(
        conn,
        &clock,
        "time_jump",
        None,
        "public",
        None,
        &serde_json::json!({ "from_min": old_clock.elapsed_minutes, "to_min": clock.elapsed_minutes }).to_string(),
    )?;

    // 1. Fire pending delayed DM replies whose NPC woke up or became free
    let mut delivered_pending = 0i64;
    let player_id: String = conn.query_row(
        "SELECT id FROM characters WHERE is_player = 1 LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let mut pending_threads: Vec<(String, String, String, String, String)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT t.id, t.npc_id, c.name, c.behavior, r.label
             FROM dm_threads t
             JOIN characters c ON c.id = t.npc_id
             LEFT JOIN relationships r ON r.char_a_id = ?1 AND r.char_b_id = t.npc_id
             WHERE t.pending_reply_at_min IS NOT NULL AND t.pending_reply_at_min <= ?2",
        )?;
        let rows = stmt.query_map(params![player_id, clock.elapsed_minutes], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get::<_, Option<String>>(4)?.unwrap_or_else(|| "Acquaintance".into()),
            ))
        })?;
        for r in rows {
            pending_threads.push(r?);
        }
    }

    for (thread_id, npc_id, npc_name, behavior, rel_label) in pending_threads {
        let last_player_msg: String = conn
            .query_row(
                "SELECT content FROM dm_messages WHERE thread_id = ?1 AND sender_id = ?2 ORDER BY id DESC LIMIT 1",
                params![thread_id, player_id],
                |r| r.get(0),
            )
            .unwrap_or_else(|_| "hey".into());
        let (reply, _, _, _, _, _, _, imp, mem_note) = offline_generate_dm_reply(
            &npc_name,
            &behavior,
            &last_player_msg,
            &rel_label,
            10,
            &clock,
            None,
            false,
        );
        let full_reply = format!("sorry just saw this — {}", reply);
        conn.execute(
            "INSERT INTO dm_messages (thread_id, sender_id, content, delivery_state, game_day, game_time_label, created_at_min)
             VALUES (?1,?2,?3,'read',?4,?5,?6)",
            params![thread_id, npc_id, full_reply, clock.game_day, clock.display_label, clock.elapsed_minutes],
        )?;
        conn.execute(
            "UPDATE dm_threads SET pending_reply_at_min = NULL, unread_count = unread_count + 1, last_message_min = ?1, last_preview = ?2 WHERE id = ?3",
            params![clock.elapsed_minutes, full_reply, thread_id],
        )?;
        insert_memory(
            conn,
            NewMemory {
                owner_char_id: &npc_id,
                subject_char_id: Some(&player_id),
                clock: &clock,
                location: Some("DM"),
                memory_kind: "episodic",
                visibility: "private_pair",
                confidence: 1.0,
                importance: imp,
                emotional_salience: 0.35,
                is_pinned: false,
                source_event_id: None,
                source_type: "dm",
                memory_text: &mem_note,
            },
        )?;
        delivered_pending += 1;
    }

    // 2. Fire scheduled events whose trigger time passed
    let mut fired_events = Vec::new();
    let mut due_events: Vec<(i64, String, String)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, title, description FROM scheduled_events WHERE is_fired = 0 AND trigger_at_min <= ?1",
        )?;
        let rows = stmt.query_map(params![clock.elapsed_minutes], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?;
        for r in rows {
            due_events.push(r?);
        }
    }
    for (eid, title, desc) in due_events {
        conn.execute("UPDATE scheduled_events SET is_fired = 1 WHERE id = ?1", params![eid])?;
        let actors = serde_json::to_string(&vec!["Story Event"])?;
        conn.execute(
            "INSERT INTO notifications (kind, actor_names_json, preview_text, game_day, game_time_label, created_at_min, is_read)
             VALUES ('event', ?1, ?2, ?3, ?4, ?5, 0)",
            params![actors, format!("{} — {}", title, desc), clock.game_day, clock.display_label, clock.elapsed_minutes],
        )?;
        conn.execute(
            "INSERT INTO story_recap (beat_id, game_day, game_time_label, created_at_min, bullet_text)
             VALUES (1, ?1, ?2, ?3, ?4)",
            params![clock.game_day, clock.display_label, clock.elapsed_minutes, format!("{}: {}", title, desc)],
        )?;
        fired_events.push(title);
    }

    // 3. Sleep consolidation if day advanced
    let consolidated = if clock.game_day > old_clock.game_day {
        run_sleep_consolidation(conn, &clock)?
    } else {
        0
    };

    // 4. Generate 1 ambient feed post when jumping >= 60m
    let mut new_posts = 0i64;
    if minutes >= 60 {
        let (story_title, player_handle): (String, String) = (
            conn.query_row("SELECT title FROM story_meta LIMIT 1", [], |r| r.get(0))?,
            conn.query_row("SELECT handle FROM characters WHERE is_player = 1 LIMIT 1", [], |r| r.get(0))?,
        );
        let npc: Option<(String, String, String, String, String, i64, f64)> = conn
            .query_row(
                "SELECT id, name, handle, gender_type, behavior, followers, aura
                 FROM characters WHERE is_player = 0 ORDER BY last_posted_min ASC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
            )
            .ok();
        if let Some((nid, name, handle, gender, behavior, followers, aura)) = npc {
            let avail = get_live_availability(conn, &nid, &clock);
            if avail.availability != "asleep" || minutes >= 180 {
                let (content, mood, tag) = generate_social_post(
                    settings,
                    &story_title,
                    &name,
                    &handle,
                    &gender,
                    &behavior,
                    &player_handle,
                    &clock,
                    clock.elapsed_minutes,
                    None,
                );
                let (likes, reposts) = compute_post_engagement(followers, aura, &mood, clock.elapsed_minutes + 3);
                conn.execute(
                    "INSERT INTO posts (author_id, content, mood, topic_tag, game_day, game_time_label, created_at_min, likes_count, reposts_count, is_gossip_post)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,0)",
                    params![nid, content, mood, tag, clock.game_day, clock.display_label, clock.elapsed_minutes, likes, reposts],
                )?;
                conn.execute(
                    "UPDATE characters SET last_posted_min = ?1 WHERE id = ?2",
                    params![clock.elapsed_minutes, nid],
                )?;
                new_posts = 1;
            }
        }
    }

    Ok(TimeAdvanceResult {
        clock,
        delivered_pending_replies: delivered_pending,
        fired_events,
        consolidated_reflections: consolidated,
        new_posts_generated: new_posts,
    })
}

#[tauri::command]
pub fn get_clock(state: State<'_, AppState>) -> AppResult<ClockState> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    current_clock(&active.conn)
}

#[tauri::command]
pub fn advance_time(
    state: State<'_, AppState>,
    minutes: i64,
    mode: Option<String>,
) -> AppResult<TimeAdvanceResult> {
    let settings = state.settings.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?.clone();
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let clock = current_clock(&active.conn)?;
    let delta = match mode.as_deref() {
        Some("next_slot") => minutes_until_next_slot(&clock),
        Some("sleep") => minutes_until_morning_8am(&clock),
        _ => minutes.clamp(1, 1440),
    };
    advance_clock_and_simulate(&active.conn, &settings, delta)
}

#[tauri::command]
pub fn sleep_to_morning(state: State<'_, AppState>) -> AppResult<TimeAdvanceResult> {
    advance_time(state, 0, Some("sleep".to_string()))
}
