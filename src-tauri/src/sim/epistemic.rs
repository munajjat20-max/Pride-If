use rusqlite::{params, Connection};

use crate::db::memory::{insert_memory, NewMemory};
use crate::error::AppResult;
use crate::models::ClockState;
use crate::sim::schedules::get_live_availability;
use crate::sim::stats::deterministic_roll;

/// Routes a public post memory to author + target + up to 2 currently online NPCs.
pub fn fanout_public_memory(
    conn: &Connection,
    author_id: &str,
    target_id: Option<&str>,
    clock: &ClockState,
    location: &str,
    importance: i64,
    source_event_id: Option<i64>,
    source_type: &str,
    text: &str,
) -> AppResult<()> {
    let mut recipients = vec![author_id.to_string()];
    if let Some(t) = target_id {
        if !recipients.contains(&t.to_string()) {
            recipients.push(t.to_string());
        }
    }
    let mut npc_ids = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT id FROM characters WHERE is_player = 0")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for r in rows {
            npc_ids.push(r?);
        }
    }
    let mut online_added = 0;
    for id in npc_ids {
        if recipients.contains(&id) {
            continue;
        }
        let avail = get_live_availability(conn, &id, clock);
        if avail.availability == "online" && online_added < 2 {
            recipients.push(id);
            online_added += 1;
        }
    }
    for owner in recipients {
        insert_memory(
            conn,
            NewMemory {
                owner_char_id: &owner,
                subject_char_id: target_id.or(Some(author_id)),
                clock,
                location: Some(location),
                memory_kind: "episodic",
                visibility: "public",
                confidence: 1.0,
                importance,
                emotional_salience: if importance >= 6 { 0.65 } else { 0.3 },
                is_pinned: false,
                source_event_id,
                source_type,
                memory_text: text,
            },
        )?;
    }
    Ok(())
}

/// Probabilistically leaks a high-importance private interaction as a low-confidence rumor
/// to a single rival or other NPC (plus creates a gossip feed notification).
pub fn maybe_leak_rumor(
    conn: &Connection,
    player_id: &str,
    npc_id: &str,
    npc_name: &str,
    player_handle: &str,
    clock: &ClockState,
    importance: i64,
    difficulty: &str,
    fact_summary: &str,
) -> AppResult<bool> {
    if importance < 7 {
        return Ok(false);
    }
    let leak_chance = match difficulty {
        "Chill" => 0.10,
        "Chaos" => 0.38,
        _ => 0.22,
    };
    let roll = deterministic_roll(clock.elapsed_minutes + importance * 19, 0.0, 1.0);
    if roll > leak_chance {
        return Ok(false);
    }
    let other_npc: Option<(String, String)> = conn
        .query_row(
            "SELECT id, name FROM characters WHERE is_player = 0 AND id != ?1 ORDER BY drama DESC LIMIT 1",
            params![npc_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok();
    if let Some((other_id, other_name)) = other_npc {
        let rumor_text = format!(
            "Heard rumors involving @{} and {}: {}",
            player_handle, npc_name, fact_summary
        );
        insert_memory(
            conn,
            NewMemory {
                owner_char_id: &other_id,
                subject_char_id: Some(player_id),
                clock,
                location: Some("Timeline"),
                memory_kind: "rumor",
                visibility: "rumor",
                confidence: 0.55,
                importance: (importance - 1).max(4),
                emotional_salience: 0.65,
                is_pinned: false,
                source_event_id: None,
                source_type: "event",
                memory_text: &rumor_text,
            },
        )?;
        let actors = serde_json::to_string(&vec![other_name])?;
        conn.execute(
            "INSERT INTO notifications (kind, actor_names_json, preview_text, game_day, game_time_label, created_at_min, is_read)
             VALUES ('gossip', ?1, ?2, ?3, ?4, ?5, 0)",
            params![
                actors,
                format!("New rumor about @{} and {} is circulating.", player_handle, npc_name),
                clock.game_day,
                clock.display_label,
                clock.elapsed_minutes
            ],
        )?;
        return Ok(true);
    }
    Ok(false)
}
