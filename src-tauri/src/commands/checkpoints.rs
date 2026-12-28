use std::fs;
use std::path::PathBuf;

use rusqlite::params;
use tauri::State;
use uuid::Uuid;

use crate::commands::stories::read_story_summary;
use crate::db::{checkpoint_vacuum_into, open_story_db};
use crate::error::{AppError, AppResult};
use crate::models::{CheckpointView, StorySummary};
use crate::sim::clock::{current_clock, real_unix_now};
use crate::state::{ActiveStory, AppState};

#[tauri::command]
pub fn list_checkpoints(state: State<'_, AppState>) -> AppResult<Vec<CheckpointView>> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let mut stmt = active.conn.prepare(
        "SELECT id, label, game_day, game_time_label, is_auto, created_at_real
         FROM checkpoints ORDER BY created_at_real DESC LIMIT 20",
    )?;
    let mut out = Vec::new();
    let rows = stmt.query_map([], |r| {
        Ok(CheckpointView {
            id: r.get(0)?,
            label: r.get(1)?,
            game_day: r.get(2)?,
            game_time_label: r.get(3)?,
            is_auto: r.get::<_, i64>(4)? == 1,
            created_at_real: r.get(5)?,
        })
    })?;
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

#[tauri::command]
pub fn create_checkpoint(
    state: State<'_, AppState>,
    label: Option<String>,
    is_auto: Option<bool>,
) -> AppResult<CheckpointView> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let clock = current_clock(&active.conn)?;
    let id = Uuid::new_v4().to_string();
    let lbl = label
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("Save · {}", clock.display_label));
    let auto_flag = is_auto.unwrap_or(false);
    let snap_path = state.checkpoints_dir(&active.story_id).join(format!("{}.db", id));
    checkpoint_vacuum_into(&active.conn, &snap_path)?;
    let now = real_unix_now();
    active.conn.execute(
        "INSERT INTO checkpoints (id, label, game_day, game_time_label, snapshot_path, is_auto, created_at_real)
         VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![
            id,
            lbl,
            clock.game_day,
            clock.display_label,
            snap_path.to_string_lossy().to_string(),
            if auto_flag { 1 } else { 0 },
            now
        ],
    )?;
    Ok(CheckpointView {
        id,
        label: lbl,
        game_day: clock.game_day,
        game_time_label: clock.display_label,
        is_auto: auto_flag,
        created_at_real: now,
    })
}

#[tauri::command]
pub fn restore_checkpoint(
    state: State<'_, AppState>,
    checkpoint_id: String,
) -> AppResult<StorySummary> {
    let (story_id, db_path, snap_path) = {
        let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
        let sp: String = active.conn.query_row(
            "SELECT snapshot_path FROM checkpoints WHERE id = ?1",
            params![checkpoint_id],
            |r| r.get(0),
        )?;
        (active.story_id.clone(), active.db_path.clone(), PathBuf::from(sp))
    };

    if !snap_path.exists() {
        return Err(AppError::NotFound("Checkpoint snapshot file missing.".into()));
    }

    // Close active handle, overwrite DB cleanly, reopen
    {
        let mut guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
        *guard = None;
    }
    let _ = fs::remove_file(db_path.with_extension("db-wal"));
    let _ = fs::remove_file(db_path.with_extension("db-shm"));
    fs::copy(&snap_path, &db_path)?;

    let conn = open_story_db(&db_path)?;
    let summary = read_story_summary(&conn, &story_id)?;
    let mut guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    *guard = Some(ActiveStory {
        story_id,
        db_path,
        conn,
    });
    Ok(summary)
}

#[tauri::command]
pub fn undo_last_turn(state: State<'_, AppState>) -> AppResult<String> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;
    let last_ev: Option<(i64, String, i64, String)> = conn
        .query_row(
            "SELECT id, event_type, created_at_min, payload_json FROM raw_event_vault ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok();
    let Some((ev_id, ev_type, ev_min, payload_str)) = last_ev else {
        return Ok("Nothing to undo.".into());
    };
    match ev_type.as_str() {
        "dm" => {
            let payload: serde_json::Value = serde_json::from_str(&payload_str).unwrap_or_default();
            if let Some(tid) = payload.get("thread_id").and_then(|v| v.as_str()) {
                conn.execute(
                    "DELETE FROM dm_messages WHERE thread_id = ?1 AND created_at_min >= ?2",
                    params![tid, ev_min],
                )?;
                conn.execute(
                    "DELETE FROM character_memories WHERE source_type = 'dm' AND created_at_min >= ?1",
                    params![ev_min],
                )?;
                let latest: Option<(String, i64)> = conn
                    .query_row(
                        "SELECT content, created_at_min FROM dm_messages WHERE thread_id = ?1 ORDER BY id DESC LIMIT 1",
                        params![tid],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .ok();
                if let Some((prev, pmin)) = latest {
                    conn.execute(
                        "UPDATE dm_threads SET last_preview = ?1, last_message_min = ?2, pending_reply_at_min = NULL WHERE id = ?3",
                        params![prev, pmin, tid],
                    )?;
                } else {
                    conn.execute(
                        "UPDATE dm_threads SET last_preview = 'Start a conversation', pending_reply_at_min = NULL WHERE id = ?1",
                        params![tid],
                    )?;
                }
            }
            let _ = conn.execute(
                "UPDATE story_meta SET player_action_count = MAX(0, player_action_count - 1)",
                [],
            );
        }
        "post" => {
            let payload: serde_json::Value = serde_json::from_str(&payload_str).unwrap_or_default();
            if let Some(pid) = payload.get("post_id").and_then(|v| v.as_i64()) {
                conn.execute("DELETE FROM posts WHERE id = ?1", params![pid])?;
            }
            conn.execute(
                "DELETE FROM character_memories WHERE source_event_id = ?1",
                params![ev_id],
            )?;
            let _ = conn.execute(
                "UPDATE story_meta SET player_action_count = MAX(0, player_action_count - 1)",
                [],
            );
        }
        "reply" => {
            let payload: serde_json::Value = serde_json::from_str(&payload_str).unwrap_or_default();
            if let Some(rid) = payload.get("reply_id").and_then(|v| v.as_i64()) {
                conn.execute("DELETE FROM post_replies WHERE id = ?1", params![rid])?;
            }
            conn.execute(
                "DELETE FROM character_memories WHERE source_event_id = ?1",
                params![ev_id],
            )?;
        }
        _ => {}
    }
    conn.execute("DELETE FROM raw_event_vault WHERE id = ?1", params![ev_id])?;
    Ok(format!("Undid latest {} action.", ev_type))
}
