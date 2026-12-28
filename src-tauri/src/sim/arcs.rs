use std::path::Path;

use rusqlite::{params, Connection};

use crate::db::checkpoint_vacuum_into;
use crate::error::AppResult;
use crate::models::ClockState;
use crate::sim::clock::real_unix_now;

/// Logs optional recap text and advances the active beat cleanly when progress reaches 100%,
/// creating an automatic `VACUUM INTO` checkpoint right before transitioning.
pub fn check_and_advance_beat(
    conn: &Connection,
    checkpoints_dir: &Path,
    clock: &ClockState,
    delta_progress: i64,
    recap_note: Option<&str>,
    trigger_alt_path: bool,
) -> AppResult<Option<i64>> {
    let active_beat_id: Option<i64> = conn
        .query_row(
            "SELECT id FROM beats WHERE status = 'active' LIMIT 1",
            [],
            |r| r.get(0),
        )
        .ok();

    if let Some(note) = recap_note {
        let trimmed = note.trim();
        if !trimmed.is_empty() {
            conn.execute(
                "INSERT INTO story_recap (beat_id, game_day, game_time_label, created_at_min, bullet_text)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    active_beat_id.unwrap_or(1),
                    clock.game_day,
                    clock.display_label,
                    clock.elapsed_minutes,
                    trimmed
                ],
            )?;
        }
    }

    let Some(bid) = active_beat_id else {
        return Ok(None);
    };

    if delta_progress > 0 {
        conn.execute(
            "UPDATE beats SET progress_pct = MIN(100, progress_pct + ?1) WHERE id = ?2",
            params![delta_progress, bid],
        )?;
    }

    if trigger_alt_path {
        let _ = conn.execute(
            "UPDATE beat_paths SET is_taken = 1 WHERE beat_id = ?1 AND is_taken = 0",
            params![bid],
        );
    }

    let pct: i64 = conn
        .query_row(
            "SELECT progress_pct FROM beats WHERE id = ?1",
            params![bid],
            |r| r.get(0),
        )
        .unwrap_or(0);

    if pct < 100 {
        return Ok(None);
    }

    let next_info: Option<(i64, String)> = conn
        .query_row(
            "SELECT id, title FROM beats WHERE id = ?1",
            params![bid + 1],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();

    let Some((next_id, next_title)) = next_info else {
        return Ok(None);
    };

    // Auto-checkpoint before shifting beats for safe alternate-path replay
    let cp_id = format!("auto_beat_{}_{}", bid, clock.elapsed_minutes);
    let snap_path = checkpoints_dir.join(format!("{}.db", cp_id));
    if checkpoint_vacuum_into(conn, &snap_path).is_ok() {
        let _ = conn.execute(
            "INSERT OR IGNORE INTO checkpoints (id, label, game_day, game_time_label, snapshot_path, is_auto, created_at_real)
             VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6)",
            params![
                cp_id,
                format!("Auto · Before Beat {}", next_id),
                clock.game_day,
                clock.display_label,
                snap_path.to_string_lossy().to_string(),
                real_unix_now()
            ],
        );
    }

    conn.execute("UPDATE beats SET status = 'completed' WHERE id = ?1", params![bid])?;
    conn.execute(
        "UPDATE beats SET status = 'active', unlocked_at_min = ?1 WHERE id = ?2",
        params![clock.elapsed_minutes, next_id],
    )?;
    conn.execute(
        "UPDATE story_meta SET current_beat_id = ?1",
        params![next_id],
    )?;

    let actors = serde_json::to_string(&vec!["Story Arc"])?;
    conn.execute(
        "INSERT INTO notifications (kind, actor_names_json, preview_text, game_day, game_time_label, created_at_min, is_read)
         VALUES ('event', ?1, ?2, ?3, ?4, ?5, 0)",
        params![
            actors,
            format!("Beat {} unlocked: {}", next_id, next_title),
            clock.game_day,
            clock.display_label,
            clock.elapsed_minutes
        ],
    )?;
    conn.execute(
        "INSERT INTO story_recap (beat_id, game_day, game_time_label, created_at_min, bullet_text)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            next_id,
            clock.game_day,
            clock.display_label,
            clock.elapsed_minutes,
            format!("Beat {} unlocked — {}.", next_id, next_title)
        ],
    )?;

    Ok(Some(next_id))
}
