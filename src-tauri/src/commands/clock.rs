use rusqlite::params;
use tauri::State;

use crate::ai::engine::{
    generate_blank_slate_profile, generate_day_reflection, generate_dm_reply, generate_social_post,
    DmGenInput,
};
use crate::db::memory::{format_memories_for_prompt, insert_memory, record_raw_event, retrieve_scored_memories, NewMemory};
use crate::error::{AppError, AppResult};
use crate::models::{ClockState, EngineSettings, TimeAdvanceResult};
use crate::sim::clock::{
    current_clock, minutes_until_morning_8am, minutes_until_next_slot, real_unix_now,
    set_elapsed_minutes,
};
use crate::sim::consolidation::{
    collect_blank_slate_context, collect_consolidation_inputs, commit_blank_slate_profile,
    commit_consolidation_reflections,
};
use crate::sim::director::get_recent_post_openers;
use crate::sim::epistemic::{fanout_public_memory, maybe_leak_rumor};
use crate::sim::schedules::get_live_availability;
use crate::sim::stats::{compute_post_engagement, derive_relationship_label};
use crate::state::AppState;

struct PendingReplyJob {
    thread_id: String,
    npc_id: String,
    npc_name: String,
    npc_handle: String,
    npc_gender: String,
    npc_desc: String,
    npc_behavior: String,
    affinity: i64,
    trust: i64,
    tension: i64,
    romance_state: String,
    rel_label: String,
    last_player_msg: String,
    memories_block: String,
    first_mem_hint: Option<String>,
    recent_history: String,
}

struct AmbientPostJob {
    npc_id: String,
    npc_name: String,
    npc_handle: String,
    npc_gender: String,
    npc_behavior: String,
    followers: i64,
    aura: f64,
}

pub fn run_advance_time_inner(
    state: &AppState,
    settings: &EngineSettings,
    minutes_opt: i64,
    mode: Option<&str>,
) -> AppResult<TimeAdvanceResult> {
    // Phase 1: lock DB, advance clock, fire scheduled events, gather LLM jobs
    let (
        clock,
        story_title,
        difficulty,
        player_id,
        player_handle,
        player_view,
        fired_events,
        pending_jobs,
        consolidation_batch,
        blank_slate_ctx,
        ambient_job,
        recent_openers,
    ) = {
        let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
        let conn = &active.conn;

        let old_clock = current_clock(conn)?;
        let delta = match mode {
            Some("next_slot") => minutes_until_next_slot(&old_clock),
            Some("sleep") => minutes_until_morning_8am(&old_clock),
            _ => minutes_opt.clamp(1, 1440),
        };
        let clock = set_elapsed_minutes(conn, old_clock.elapsed_minutes + delta, real_unix_now())?;

        record_raw_event(
            conn,
            &clock,
            "time_jump",
            None,
            "public",
            None,
            &serde_json::json!({ "from_min": old_clock.elapsed_minutes, "to_min": clock.elapsed_minutes }).to_string(),
        )?;

        let (story_title, difficulty): (String, String) = conn.query_row(
            "SELECT title, difficulty FROM story_meta LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (player_id, player_handle, player_desc, is_blank, inferred): (
            String, String, String, i64, Option<String>,
        ) = conn.query_row(
            "SELECT id, handle, description, is_blank_slate, inferred_profile FROM characters WHERE is_player = 1 LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;
        let player_view = if is_blank == 1 {
            inferred.unwrap_or_else(|| "Unknown newcomer".into())
        } else {
            player_desc
        };

        // Collect pending delayed DM replies with REAL relationship & memory context
        let mut raw_pending: Vec<(String, String, String, String, String, String, String, i64, i64, i64, String, String)> = Vec::new();
        {
            let mut stmt = conn.prepare(
                "SELECT t.id, t.npc_id, c.name, c.handle, c.gender_type, c.description, c.behavior,
                        COALESCE(r.affinity, 10), COALESCE(r.trust, 8), COALESCE(r.tension, 10),
                        COALESCE(r.romance_state, 'none'), COALESCE(r.label, 'Acquaintance')
                 FROM dm_threads t
                 JOIN characters c ON c.id = t.npc_id
                 LEFT JOIN relationships r ON r.char_a_id = ?1 AND r.char_b_id = t.npc_id
                 WHERE t.pending_reply_at_min IS NOT NULL AND t.pending_reply_at_min <= ?2",
            )?;
            let rows = stmt.query_map(params![player_id, clock.elapsed_minutes], |r| {
                Ok((
                    r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?,
                    r.get(6)?, r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?, r.get(11)?,
                ))
            })?;
            for r in rows {
                raw_pending.push(r?);
            }
        }

        let mut pending_jobs = Vec::new();
        for (thread_id, npc_id, npc_name, npc_handle, npc_gender, npc_desc, npc_behavior, affinity, trust, tension, romance_state, rel_label) in raw_pending {
            let last_player_msg: String = conn
                .query_row(
                    "SELECT content FROM dm_messages WHERE thread_id = ?1 AND sender_id = ?2 ORDER BY id DESC LIMIT 1",
                    params![thread_id, player_id],
                    |r| r.get(0),
                )
                .unwrap_or_else(|_| "hey".into());
            let scored = retrieve_scored_memories(conn, &npc_id, &last_player_msg, clock.elapsed_minutes, 5)?;
            let memories_block = format_memories_for_prompt(&scored);
            let first_mem_hint = scored.iter().find(|m| !m.is_pinned).map(|m| m.memory_text.clone());

            let mut hist_lines = Vec::new();
            {
                let mut stmt = conn.prepare(
                    "SELECT c.name, m.content FROM dm_messages m JOIN characters c ON c.id = m.sender_id
                     WHERE m.thread_id = ?1 ORDER BY m.id DESC LIMIT 6",
                )?;
                let rows = stmt.query_map(params![thread_id], |r| {
                    Ok(format!("{}: {}", r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })?;
                for r in rows {
                    hist_lines.push(r?);
                }
            }
            hist_lines.reverse();

            pending_jobs.push(PendingReplyJob {
                thread_id,
                npc_id,
                npc_name,
                npc_handle,
                npc_gender,
                npc_desc,
                npc_behavior,
                affinity,
                trust,
                tension,
                romance_state,
                rel_label,
                last_player_msg,
                memories_block,
                first_mem_hint,
                recent_history: hist_lines.join("\n"),
            });
        }

        // Fire due scheduled events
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
        let current_beat_id: i64 = conn
            .query_row("SELECT current_beat_id FROM story_meta LIMIT 1", [], |r| r.get(0))
            .unwrap_or(1);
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
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![current_beat_id, clock.game_day, clock.display_label, clock.elapsed_minutes, format!("{}: {}", title, desc)],
            )?;
            // EVENT_FEED_POST: let an NPC react to the fired scenario on the in-game Home feed
            if let Ok(npc_id) = conn.query_row::<String, _, _>(
                "SELECT id FROM characters WHERE is_player = 0 ORDER BY RANDOM() LIMIT 1",
                [],
                |r| r.get(0),
            ) {
                let _ = conn.execute(
                    "INSERT INTO posts (author_id, content, mood, topic_tag, game_day, game_time_label, created_at_min, likes_count, replies_count, reposts_count, is_player_liked, is_player_reposted, is_player_bookmarked)
                     VALUES (?1, ?2, 'excited', 'Happening', ?3, ?4, ?5, 11, 0, 1, 0, 0, 0)",
                    params![npc_id, format!("{}: {}", title, desc), clock.game_day, clock.display_label, clock.elapsed_minutes],
                );
            }
            fired_events.push(title);
        }

        let consolidation_batch = if clock.game_day > old_clock.game_day {
            collect_consolidation_inputs(conn, &clock)?
        } else {
            None
        };
        let blank_slate_ctx = if clock.game_day > old_clock.game_day {
            collect_blank_slate_context(conn)?
        } else {
            None
        };

        let ambient_job = if delta >= 60 {
            let npc: Option<(String, String, String, String, String, i64, f64)> = conn
                .query_row(
                    "SELECT id, name, handle, gender_type, behavior, followers, aura
                     FROM characters WHERE is_player = 0 ORDER BY last_posted_min ASC LIMIT 1",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
                )
                .ok();
            npc.and_then(|(npc_id, npc_name, npc_handle, npc_gender, npc_behavior, followers, aura)| {
                let avail = get_live_availability(conn, &npc_id, &clock);
                if avail.availability != "asleep" || delta >= 180 {
                    Some(AmbientPostJob {
                        npc_id,
                        npc_name,
                        npc_handle,
                        npc_gender,
                        npc_behavior,
                        followers,
                        aura,
                    })
                } else {
                    None
                }
            })
        } else {
            None
        };
        let recent_openers = get_recent_post_openers(conn, 6);

        (
            clock, story_title, difficulty, player_id, player_handle, player_view,
            fired_events, pending_jobs, consolidation_batch, blank_slate_ctx, ambient_job, recent_openers,
        )
    };

    // Phase 2: execute ALL LLM / HTTP calls OUTSIDE DB Mutex
    let mut last_source = "offline_sim".to_string();
    let mut last_latency = None;
    let mut last_error = None;

    let mut pending_outputs = Vec::new();
    for job in pending_jobs {
        let gen = generate_dm_reply(
            settings,
            DmGenInput {
                story_title: &story_title,
                npc_name: &job.npc_name,
                npc_handle: &job.npc_handle,
                npc_gender: &job.npc_gender,
                npc_desc: &job.npc_desc,
                npc_behavior: &job.npc_behavior,
                player_handle: &player_handle,
                player_view: &player_view,
                relation_label: &job.rel_label,
                affinity: job.affinity,
                trust: job.trust,
                difficulty: &difficulty,
                clock: &clock,
                memories_block: &job.memories_block,
                first_memory_hint: job.first_mem_hint.as_deref(),
                recent_history: &job.recent_history,
                player_message: &job.last_player_msg,
                was_asleep_breakthrough: false,
                story_direction_slice: "",
                rel_triangle_slice: "",
            },
        );
        last_source = gen.meta.source.clone();
        last_latency = gen.meta.latency_ms;
        if gen.meta.error.is_some() {
            last_error = gen.meta.error.clone();
        }
        pending_outputs.push((job, gen));
    }

    let reflection_outputs = consolidation_batch.map(|batch| {
        let items: Vec<(String, String, i64)> = batch
            .npcs
            .into_iter()
            .map(|(nid, nname, highlights)| {
                let (summary, imp) =
                    generate_day_reflection(settings, &nname, batch.target_day, &highlights);
                (nid, summary, imp)
            })
            .collect();
        (batch.target_day, items)
    });

    let blank_profile_update = blank_slate_ctx.map(|ctx| {
        let text = generate_blank_slate_profile(settings, &ctx.recent_actions, &ctx.fallback_profile);
        (ctx.player_id, text)
    });

    let ambient_output = ambient_job.map(|job| {
        let out = generate_social_post(
            settings,
            &story_title,
            &job.npc_name,
            &job.npc_handle,
            &job.npc_gender,
            &job.npc_behavior,
            &player_handle,
            &clock,
            clock.elapsed_minutes,
            None,
            &recent_openers,
        );
        last_source = out.meta.source.clone();
        last_latency = out.meta.latency_ms;
        if out.meta.error.is_some() {
            last_error = out.meta.error.clone();
        }
        (job, out)
    });

    state.record_telemetry(&last_source, last_latency, last_error);

    // Phase 3: commit atomically
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;

    let mut delivered_pending = 0i64;
    for (job, gen) in pending_outputs {
        let new_aff = (job.affinity + gen.affinity_delta).clamp(-100, 100);
        let new_trust = (job.trust + gen.trust_delta).clamp(-100, 100);
        let new_tension = (job.tension + gen.tension_delta).clamp(0, 100);
        let new_label = derive_relationship_label(new_aff, new_trust, new_tension, &job.romance_state);

        conn.execute(
            "UPDATE relationships SET affinity = ?1, trust = ?2, tension = ?3, label = ?4, last_interaction_min = ?5
             WHERE char_a_id = ?6 AND char_b_id = ?7",
            params![new_aff, new_trust, new_tension, new_label, clock.elapsed_minutes, player_id, job.npc_id],
        )?;
        conn.execute(
            "UPDATE characters SET aura = MIN(100.0, MAX(0.0, aura + ?1)), humor = MIN(100.0, MAX(0.0, humor + ?2)) WHERE id = ?3",
            params![gen.aura_delta, gen.humor_delta, player_id],
        )?;
        conn.execute(
            "UPDATE characters SET current_mood = ?1, last_dmed_min = ?2 WHERE id = ?3",
            params![gen.mood, clock.elapsed_minutes, job.npc_id],
        )?;

        let trimmed_mem = gen.new_memory.trim();
        let mem_lc = trimmed_mem.to_ascii_lowercase();
        let is_bad_mem = trimmed_mem.is_empty()
            || mem_lc.contains("player's text")
            || mem_lc.contains("exchanged private messages");
        let saved_mem_id = if gen.importance >= 4 && !is_bad_mem {
            let mid = insert_memory(
                conn,
                NewMemory {
                    owner_char_id: &job.npc_id,
                    subject_char_id: Some(&player_id),
                    clock: &clock,
                    location: Some("DM"),
                    memory_kind: "episodic",
                    visibility: "private_pair",
                    confidence: 1.0,
                    importance: gen.importance,
                    emotional_salience: if gen.importance >= 6 { 0.7 } else { 0.35 },
                    is_pinned: false,
                    source_event_id: None,
                    source_type: "dm",
                    memory_text: &gen.new_memory,
                },
            )?;
            let _ = insert_memory(
                conn,
                NewMemory {
                    owner_char_id: &player_id,
                    subject_char_id: Some(&job.npc_id),
                    clock: &clock,
                    location: Some("DM"),
                    memory_kind: "episodic",
                    visibility: "private_pair",
                    confidence: 1.0,
                    importance: gen.importance,
                    emotional_salience: 0.35,
                    is_pinned: false,
                    source_event_id: None,
                    source_type: "dm",
                    memory_text: &gen.new_memory,
                },
            )?;
            Some(mid)
        } else {
            None
        };

        let mem_label = saved_mem_id.map(|_| {
            format!("Memory saved · Day {} {} · Private", clock.game_day, clock.short_time)
        });
        let full_reply = if gen.reply.to_lowercase().starts_with("sorry") {
            gen.reply.clone()
        } else {
            format!("sorry just saw this — {}", gen.reply)
        };
        conn.execute(
            "INSERT INTO dm_messages (thread_id, sender_id, content, delivery_state, game_day, game_time_label, created_at_min, memory_saved_label, memory_saved_id)
             VALUES (?1,?2,?3,'read',?4,?5,?6,?7,?8)",
            params![
                job.thread_id, job.npc_id, full_reply, clock.game_day, clock.display_label,
                clock.elapsed_minutes, mem_label, saved_mem_id
            ],
        )?;
        conn.execute(
            "UPDATE dm_threads SET pending_reply_at_min = NULL, unread_count = unread_count + 1, last_message_min = ?1, last_preview = ?2 WHERE id = ?3",
            params![clock.elapsed_minutes, full_reply, job.thread_id],
        )?;
        let _ = maybe_leak_rumor(
            conn,
            &player_id,
            &job.npc_id,
            &job.npc_name,
            &player_handle,
            &clock,
            gen.importance,
            &difficulty,
            &gen.new_memory,
        )?;
        delivered_pending += 1;
    }

    let consolidated = if let Some((target_day, items)) = reflection_outputs {
        commit_consolidation_reflections(conn, &clock, target_day, &items)?
    } else {
        0
    };

    if let Some((pid, text)) = blank_profile_update {
        commit_blank_slate_profile(conn, &pid, &text)?;
    }

    let mut new_posts = 0i64;
    if let Some((job, out)) = ambient_output {
        let (likes, reposts) = compute_post_engagement(job.followers, job.aura, &out.mood, clock.elapsed_minutes + 3);
        conn.execute(
            "INSERT INTO posts (author_id, content, mood, topic_tag, game_day, game_time_label, created_at_min, likes_count, reposts_count, is_gossip_post)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,0)",
            params![
                job.npc_id, out.content, out.mood, out.topic_tag, clock.game_day,
                clock.display_label, clock.elapsed_minutes, likes, reposts
            ],
        )?;
        conn.execute(
            "UPDATE characters SET last_posted_min = ?1 WHERE id = ?2",
            params![clock.elapsed_minutes, job.npc_id],
        )?;
        fanout_public_memory(
            conn,
            &job.npc_id,
            None,
            &clock,
            "Feed",
            out.importance,
            None,
            "post",
            &out.memory_note,
        )?;
        new_posts = 1;
    }

    // Keep the condition-driven beat deck flowing if no pending scripted event remains
    let pending_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM scheduled_events WHERE is_fired = 0", [], |r| r.get(0))
        .unwrap_or(0);
    if pending_count == 0 {
        if let Ok((npc_id, npc_name)) = conn.query_row::<(String, String), _, _>(
            "SELECT id, name FROM characters WHERE is_player = 0 ORDER BY RANDOM() LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        ) {
            let (aff, tension): (i64, i64) = conn
                .query_row(
                    "SELECT affinity, tension FROM relationships WHERE char_b_id = ?1 LIMIT 1",
                    params![npc_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap_or((10, 20));
            if let Some((bt, bd, loc)) = crate::sim::beat_deck::pick_next_beat(
                &clock,
                tension,
                aff,
                &npc_name,
                clock.elapsed_minutes as usize,
            ) {
                let trig = clock.elapsed_minutes + 180;
                let participants = serde_json::to_string(&vec![npc_id]).unwrap_or_else(|_| "[]".into());
                let _ = conn.execute(
                    "INSERT INTO scheduled_events (title, description, location, trigger_at_min, participants_json, is_fired)
                     VALUES (?1,?2,?3,?4,?5,0)",
                    params![bt, bd, loc, trig, participants],
                );
            }
        }
    }

    let _ = crate::db::markdown_sync::sync_story_markdown(conn, &state.story_dir(&active.story_id));

    Ok(TimeAdvanceResult {
        clock,
        delivered_pending_replies: delivered_pending,
        fired_events,
        consolidated_reflections: consolidated,
        new_posts_generated: new_posts,
        engine_source: last_source,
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
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();
    run_advance_time_inner(&state, &settings, minutes, mode.as_deref())
}

#[tauri::command]
pub fn sleep_to_morning(state: State<'_, AppState>) -> AppResult<TimeAdvanceResult> {
    advance_time(state, 0, Some("sleep".to_string()))
}
