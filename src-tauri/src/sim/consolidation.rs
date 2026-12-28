use rusqlite::{params, Connection};

use crate::db::memory::{insert_memory, NewMemory};
use crate::error::AppResult;
use crate::models::ClockState;

/// Runs lightweight end-of-day Sleep Consolidation (synthesizes Layer 3 reflection rows)
/// and updates blank-slate inferred reputation when enough actions accumulate.
pub fn run_sleep_consolidation(conn: &Connection, clock: &ClockState) -> AppResult<i64> {
    let last_day: i64 = conn.query_row(
        "SELECT last_consolidation_day FROM story_meta LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let target_day = clock.game_day - 1;
    if target_day <= last_day || target_day < 1 {
        return Ok(0);
    }

    let mut npc_ids = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT id FROM characters WHERE is_player = 0")?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        for r in rows {
            npc_ids.push(r?);
        }
    }

    let mut reflections_created = 0i64;
    for npc_id in npc_ids {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM character_memories
             WHERE owner_char_id = ?1 AND game_day = ?2 AND memory_kind = 'episodic' AND superseded_by_id IS NULL",
            params![npc_id, target_day],
            |r| r.get(0),
        )?;
        if count >= 3 {
            let mut highlights = Vec::new();
            {
                let mut stmt = conn.prepare(
                    "SELECT memory_text FROM character_memories
                     WHERE owner_char_id = ?1 AND game_day = ?2 AND memory_kind = 'episodic' AND superseded_by_id IS NULL
                     ORDER BY importance DESC LIMIT 3",
                )?;
                let rows = stmt.query_map(params![npc_id, target_day], |r| r.get::<_, String>(0))?;
                for r in rows {
                    highlights.push(r?);
                }
            }
            let summary = format!(
                "Day {} summary ({} moments): {}",
                target_day,
                count,
                highlights.join(" | ")
            );
            insert_memory(
                conn,
                NewMemory {
                    owner_char_id: &npc_id,
                    subject_char_id: None,
                    clock,
                    location: Some("Sleep Reflection"),
                    memory_kind: "reflection",
                    visibility: "private_pair",
                    confidence: 0.95,
                    importance: 7,
                    emotional_salience: 0.5,
                    is_pinned: false,
                    source_event_id: None,
                    source_type: "consolidation",
                    memory_text: &summary,
                },
            )?;
            reflections_created += 1;
        }
    }

    // Update blank-slate player inferred profile if applicable
    update_blank_slate_if_needed(conn)?;

    conn.execute(
        "UPDATE story_meta SET last_consolidation_day = ?1",
        params![target_day],
    )?;
    Ok(reflections_created)
}

pub fn update_blank_slate_if_needed(conn: &Connection) -> AppResult<()> {
    let row: Option<(String, i64, f64, f64, f64)> = conn
        .query_row(
            "SELECT id, is_blank_slate, aura, humor, drama FROM characters WHERE is_player = 1 LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .ok();
    let Some((player_id, is_blank, aura, humor, drama)) = row else {
        return Ok(());
    };
    if is_blank != 1 {
        return Ok(());
    }
    let actions: i64 = conn.query_row(
        "SELECT player_action_count FROM story_meta LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    if actions < 5 {
        return Ok(());
    }
    let vibe = if aura >= humor + 8.0 {
        "Composed, hard to read, draws attention without trying"
    } else if humor >= aura + 8.0 {
        "Witty, quick with comebacks, breaks tension fast"
    } else if drama >= 35.0 {
        "Unpredictable, sparks whispers wherever they show up"
    } else {
        "Low-key observer still keeping everyone guessing"
    };
    let inferred = format!(
        "Observed across {} actions — {} (Aura {:.1}%, Humor {:.1}%).",
        actions, vibe, aura, humor
    );
    conn.execute(
        "UPDATE characters SET inferred_profile = ?1 WHERE id = ?2",
        params![inferred, player_id],
    )?;
    Ok(())
}
