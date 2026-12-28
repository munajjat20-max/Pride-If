use rusqlite::{params, Connection};

use crate::db::memory::{insert_memory, NewMemory};
use crate::error::AppResult;
use crate::models::ClockState;

pub struct ConsolidationBatch {
    pub target_day: i64,
    pub npcs: Vec<(String, String, Vec<String>)>, // (npc_id, npc_name, highlights)
}

pub struct BlankSlateContext {
    pub player_id: String,
    pub fallback_profile: String,
    pub recent_actions: Vec<String>,
}

pub fn collect_consolidation_inputs(
    conn: &Connection,
    clock: &ClockState,
) -> AppResult<Option<ConsolidationBatch>> {
    let last_day: i64 = conn.query_row(
        "SELECT last_consolidation_day FROM story_meta LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let target_day = clock.game_day - 1;
    if target_day <= last_day || target_day < 1 {
        return Ok(None);
    }

    let mut npc_rows: Vec<(String, String)> = Vec::new();
    {
        let mut stmt = conn.prepare("SELECT id, name FROM characters WHERE is_player = 0")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        for r in rows {
            npc_rows.push(r?);
        }
    }

    let mut batch = Vec::new();
    for (npc_id, npc_name) in npc_rows {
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
                     ORDER BY importance DESC LIMIT 4",
                )?;
                let rows = stmt.query_map(params![npc_id, target_day], |r| r.get::<_, String>(0))?;
                for r in rows {
                    highlights.push(r?);
                }
            }
            batch.push((npc_id, npc_name, highlights));
        }
    }

    Ok(Some(ConsolidationBatch {
        target_day,
        npcs: batch,
    }))
}

pub fn commit_consolidation_reflections(
    conn: &Connection,
    clock: &ClockState,
    target_day: i64,
    reflections: &[(String, String, i64)], // (npc_id, summary_text, importance)
) -> AppResult<i64> {
    let mut created = 0i64;
    for (npc_id, summary, imp) in reflections {
        insert_memory(
            conn,
            NewMemory {
                owner_char_id: npc_id,
                subject_char_id: None,
                clock,
                location: Some("Sleep Reflection"),
                memory_kind: "reflection",
                visibility: "private_pair",
                confidence: 0.95,
                importance: *imp,
                emotional_salience: 0.5,
                is_pinned: false,
                source_event_id: None,
                source_type: "consolidation",
                memory_text: summary,
            },
        )?;
        created += 1;
    }
    conn.execute(
        "UPDATE story_meta SET last_consolidation_day = ?1",
        params![target_day],
    )?;
    Ok(created)
}

pub fn collect_blank_slate_context(conn: &Connection) -> AppResult<Option<BlankSlateContext>> {
    let row: Option<(String, i64, f64, f64, f64)> = conn
        .query_row(
            "SELECT id, is_blank_slate, aura, humor, drama FROM characters WHERE is_player = 1 LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .ok();
    let Some((player_id, is_blank, aura, humor, drama)) = row else {
        return Ok(None);
    };
    if is_blank != 1 {
        return Ok(None);
    }
    let actions: i64 = conn.query_row(
        "SELECT player_action_count FROM story_meta LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    if actions < 5 {
        return Ok(None);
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
    let fallback_profile = format!(
        "Observed across {} actions — {} (Aura {:.1}%, Humor {:.1}%).",
        actions, vibe, aura, humor
    );

    let mut recent_actions = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT payload_json FROM raw_event_vault
             WHERE actor_id = ?1 AND event_type IN ('dm','post','reply')
             ORDER BY id DESC LIMIT 10",
        )?;
        let rows = stmt.query_map(params![player_id], |r| r.get::<_, String>(0))?;
        for r in rows {
            recent_actions.push(r?);
        }
    }
    Ok(Some(BlankSlateContext {
        player_id,
        fallback_profile,
        recent_actions,
    }))
}

pub fn commit_blank_slate_profile(
    conn: &Connection,
    player_id: &str,
    profile_text: &str,
) -> AppResult<()> {
    conn.execute(
        "UPDATE characters SET inferred_profile = ?1 WHERE id = ?2",
        params![profile_text.trim(), player_id],
    )?;
    Ok(())
}

pub fn update_blank_slate_if_needed(conn: &Connection) -> AppResult<()> {
    if let Some(ctx) = collect_blank_slate_context(conn)? {
        commit_blank_slate_profile(conn, &ctx.player_id, &ctx.fallback_profile)?;
    }
    Ok(())
}
