use rusqlite::{params, Connection};
use tauri::State;

use crate::commands::social::query_posts;
use crate::db::memory::list_memories_for_inspector;
use crate::error::{AppError, AppResult};
use crate::models::{
    ActivityLogItem, ArcStateView, BeatPathView, BeatView, CharacterView, ProfileView,
    RecapBullet, RelationshipView, ScheduledEventView, UpdateProfilePayload,
};
use crate::sim::clock::{compute_clock, current_clock};
use crate::sim::schedules::{get_live_availability, list_schedule_slots};
use crate::state::AppState;

fn load_character_view(conn: &Connection, char_id: &str) -> AppResult<CharacterView> {
    let clock = current_clock(conn)?;
    let player_id: String = conn.query_row(
        "SELECT id FROM characters WHERE is_player = 1 LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let row = conn.query_row(
        "SELECT id, is_player, is_blank_slate, name, handle, gender_type, description,
                behavior, inferred_profile, is_verified, aura, humor, drama, followers,
                routine_preset, current_mood, current_location
         FROM characters WHERE id = ?1",
        params![char_id],
        |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)? == 1,
                r.get::<_, i64>(2)? == 1,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
                r.get::<_, String>(6)?,
                r.get::<_, String>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, i64>(9)? == 1,
                r.get::<_, f64>(10)?,
                r.get::<_, f64>(11)?,
                r.get::<_, f64>(12)?,
                r.get::<_, i64>(13)?,
                r.get::<_, String>(14)?,
                r.get::<_, String>(15)?,
                r.get::<_, String>(16)?,
            ))
        },
    )?;

    let avail = get_live_availability(conn, &row.0, &clock);
    let relationship = if !row.1 {
        conn.query_row(
            "SELECT affinity, trust, tension, label, romance_state FROM relationships WHERE char_a_id = ?1 AND char_b_id = ?2",
            params![player_id, row.0],
            |r| {
                Ok(RelationshipView {
                    affinity: r.get(0)?,
                    trust: r.get(1)?,
                    tension: r.get(2)?,
                    label: r.get(3)?,
                    romance_state: r.get(4)?,
                })
            },
        )
        .ok()
    } else {
        None
    };

    Ok(CharacterView {
        id: row.0,
        is_player: row.1,
        is_blank_slate: row.2,
        name: row.3,
        handle: row.4,
        gender_type: row.5,
        description: row.6,
        behavior: row.7,
        inferred_profile: row.8,
        is_verified: row.9,
        aura: row.10,
        humor: row.11,
        drama: row.12,
        followers: row.13,
        routine_preset: row.14,
        current_mood: row.15,
        current_location: avail.location,
        availability: avail.availability,
        activity: avail.activity,
        next_change_time: avail.next_change_time,
        relationship,
    })
}

#[tauri::command]
pub fn list_characters(state: State<'_, AppState>) -> AppResult<Vec<CharacterView>> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let mut ids = Vec::new();
    {
        let mut stmt = active.conn.prepare("SELECT id FROM characters ORDER BY is_player DESC, id ASC")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for r in rows {
            ids.push(r?);
        }
    }
    let mut out = Vec::new();
    for id in ids {
        out.push(load_character_view(&active.conn, &id)?);
    }
    Ok(out)
}

#[tauri::command]
pub fn get_profile(
    state: State<'_, AppState>,
    char_id: Option<String>,
) -> AppResult<ProfileView> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;
    let target_id = match char_id {
        Some(id) if !id.trim().is_empty() => id,
        _ => conn.query_row("SELECT id FROM characters WHERE is_player = 1 LIMIT 1", [], |r| r.get(0))?,
    };
    let character = load_character_view(conn, &target_id)?;
    let recent_memories = list_memories_for_inspector(conn, &target_id, "all")?;
    let posts = query_posts(conn, Some(&target_id), 25)?;
    let schedule = list_schedule_slots(conn, &target_id)?;
    let (difficulty, player_action_count): (String, i64) = conn.query_row(
        "SELECT difficulty, player_action_count FROM story_meta LIMIT 1",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok(ProfileView {
        character,
        recent_memories,
        posts,
        schedule,
        difficulty,
        player_action_count,
    })
}

#[tauri::command]
pub fn update_profile(
    state: State<'_, AppState>,
    payload: UpdateProfilePayload,
) -> AppResult<CharacterView> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    active.conn.execute(
        "UPDATE characters SET name = ?1, description = ?2, behavior = ?3 WHERE id = ?4",
        params![
            payload.name.trim(),
            payload.description.trim(),
            payload.behavior.trim(),
            payload.char_id
        ],
    )?;
    load_character_view(&active.conn, &payload.char_id)
}

#[tauri::command]
pub fn set_difficulty(state: State<'_, AppState>, difficulty: String) -> AppResult<String> {
    let clean = match difficulty.as_str() {
        "Chill" | "Chaos" | "Standard" => difficulty,
        _ => "Standard".to_string(),
    };
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    active.conn.execute("UPDATE story_meta SET difficulty = ?1", params![clean])?;
    Ok(clean)
}

pub fn load_beats_internal(conn: &Connection) -> AppResult<Vec<BeatView>> {
    let mut beats = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, title, blurb, objective_text, progress_pct, status, cinematic_prompt FROM beats ORDER BY id ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(BeatView {
                id: r.get(0)?,
                title: r.get(1)?,
                blurb: r.get(2)?,
                objective_text: r.get(3)?,
                progress_pct: r.get(4)?,
                status: r.get(5)?,
                cinematic_prompt: r.get(6)?,
                alt_paths: Vec::new(),
            })
        })?;
        for r in rows {
            beats.push(r?);
        }
    }
    for b in &mut beats {
        let mut stmt = conn.prepare(
            "SELECT id, beat_id, label, condition_hint, target_beat_id, is_taken FROM beat_paths WHERE beat_id = ?1",
        )?;
        let rows = stmt.query_map(params![b.id], |r| {
            Ok(BeatPathView {
                id: r.get(0)?,
                beat_id: r.get(1)?,
                label: r.get(2)?,
                condition_hint: r.get(3)?,
                target_beat_id: r.get(4)?,
                is_taken: r.get::<_, i64>(5)? == 1,
            })
        })?;
        for row in rows {
            b.alt_paths.push(row?);
        }
    }
    Ok(beats)
}

#[tauri::command]
pub fn get_all_beats(state: State<'_, AppState>) -> AppResult<Vec<BeatView>> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    load_beats_internal(&active.conn)
}

#[tauri::command]
pub fn get_arc_state(state: State<'_, AppState>) -> AppResult<ArcStateView> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;
    let clock = current_clock(conn)?;
    let all_beats = load_beats_internal(conn)?;
    let current_beat = all_beats
        .iter()
        .find(|b| b.status == "active")
        .cloned()
        .or_else(|| all_beats.first().cloned())
        .ok_or_else(|| AppError::NotFound("No beats in story".into()))?;

    let mut recap = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, game_day, game_time_label, bullet_text FROM story_recap ORDER BY id DESC LIMIT 12",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(RecapBullet {
                id: r.get(0)?,
                game_day: r.get(1)?,
                game_time_label: r.get(2)?,
                bullet_text: r.get(3)?,
            })
        })?;
        for r in rows {
            recap.push(r?);
        }
    }

    let next_event = conn
        .query_row(
            "SELECT id, title, description, location, trigger_at_min, is_fired
             FROM scheduled_events WHERE is_fired = 0 ORDER BY trigger_at_min ASC LIMIT 1",
            [],
            |r| {
                let trig: i64 = r.get(4)?;
                let tc = compute_clock(&clock.start_iso, trig, &clock.weather);
                Ok(ScheduledEventView {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    location: r.get(3)?,
                    trigger_at_min: trig,
                    trigger_label: tc.display_label,
                    is_fired: r.get::<_, i64>(5)? == 1,
                })
            },
        )
        .ok();

    let mut npc_ids = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT id FROM characters WHERE is_player = 0")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for r in rows {
            npc_ids.push(r?);
        }
    }
    let online_npc_count = npc_ids
        .iter()
        .filter(|id| get_live_availability(conn, id, &clock).availability == "online")
        .count() as i64;

    let hint_text = if let Some(ev) = &next_event {
        let delta = (ev.trigger_at_min - clock.elapsed_minutes).max(0);
        if delta < 60 {
            format!("{} in {}m · {} online", ev.title, delta, online_npc_count)
        } else {
            format!("{} in {}h {}m · {} online", ev.title, delta / 60, delta % 60, online_npc_count)
        }
    } else {
        format!("{} NPCs online · {} ({})", online_npc_count, clock.slot_name, clock.weather)
    };

    Ok(ArcStateView {
        current_beat,
        all_beats,
        recap,
        next_event,
        online_npc_count,
        hint_text,
        clock,
    })
}

#[tauri::command]
pub fn get_activity_log(state: State<'_, AppState>) -> AppResult<Vec<ActivityLogItem>> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let mut stmt = active.conn.prepare(
        "SELECT id, game_day, game_time_label, event_type, visibility, payload_json
         FROM raw_event_vault ORDER BY id DESC LIMIT 50",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map([], |r| {
        Ok(ActivityLogItem {
            id: r.get(0)?,
            game_day: r.get(1)?,
            game_time_label: r.get(2)?,
            event_type: r.get(3)?,
            visibility: r.get(4)?,
            summary: r.get(5)?,
        })
    })?;
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LivingCharacterDoc {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LivingStoryDocs {
    pub mainstory_md: String,
    pub relationships_md: String,
    pub character_files: Vec<LivingCharacterDoc>,
}

#[tauri::command]
pub fn get_living_story_docs(state: State<'_, AppState>) -> AppResult<LivingStoryDocs> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let dir = state.story_dir(&active.story_id);
    // Ensure files are freshly synced before displaying
    let _ = crate::db::markdown_sync::sync_story_markdown(&active.conn, &dir);

    let mainstory_md = std::fs::read_to_string(dir.join("mainstory.md"))
        .unwrap_or_else(|_| "(mainstory.md not generated yet)".to_string());
    let relationships_md = std::fs::read_to_string(dir.join("relationships.md"))
        .unwrap_or_else(|_| "(relationships.md not generated yet)".to_string());

    let mut character_files = Vec::new();
    let chars_dir = dir.join("characters");
    if let Ok(entries) = std::fs::read_dir(&chars_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("md") {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if let Ok(content) = std::fs::read_to_string(&path) {
                        character_files.push(LivingCharacterDoc {
                            name: name.to_string(),
                            content,
                        });
                    }
                }
            }
        }
    }
    character_files.sort_by(|a, b| a.name.cmp(&b.name));

    Ok(LivingStoryDocs {
        mainstory_md,
        relationships_md,
        character_files,
    })
}
