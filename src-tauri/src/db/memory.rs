use std::collections::HashMap;

use rusqlite::{params, Connection};

use crate::db::sanitize::build_safe_fts_query;
use crate::error::AppResult;
use crate::models::{ClockState, MemoryItemView};

pub struct NewMemory<'a> {
    pub owner_char_id: &'a str,
    pub subject_char_id: Option<&'a str>,
    pub clock: &'a ClockState,
    pub location: Option<&'a str>,
    pub memory_kind: &'a str,      // 'episodic'|'reflection'|'pinned'|'rumor'
    pub visibility: &'a str,       // 'public'|'private_pair'|'witnessed'|'rumor'
    pub confidence: f64,
    pub importance: i64,
    pub emotional_salience: f64,
    pub is_pinned: bool,
    pub source_event_id: Option<i64>,
    pub source_type: &'a str,
    pub memory_text: &'a str,
}

pub fn insert_memory(conn: &Connection, m: NewMemory<'_>) -> AppResult<i64> {
    conn.execute(
        "INSERT INTO character_memories (
            owner_char_id, subject_char_id, game_day, game_iso_stamp, game_time_label,
            created_at_min, last_recalled_min, location, memory_kind, visibility,
            confidence, importance, emotional_salience, is_pinned, source_event_id,
            source_type, memory_text
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)",
        params![
            m.owner_char_id,
            m.subject_char_id,
            m.clock.game_day,
            m.clock.current_iso,
            m.clock.display_label,
            m.clock.elapsed_minutes,
            m.clock.elapsed_minutes,
            m.location,
            m.memory_kind,
            m.visibility,
            m.confidence.clamp(0.1, 1.0),
            m.importance.clamp(1, 10),
            m.emotional_salience.clamp(0.0, 1.0),
            if m.is_pinned { 1 } else { 0 },
            m.source_event_id,
            m.source_type,
            m.memory_text.trim(),
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn record_raw_event(
    conn: &Connection,
    clock: &ClockState,
    event_type: &str,
    actor_id: Option<&str>,
    visibility: &str,
    location: Option<&str>,
    payload_json: &str,
) -> AppResult<i64> {
    conn.execute(
        "INSERT INTO raw_event_vault (
            game_day, game_time_label, created_at_min, event_type, actor_id,
            visibility, location, payload_json
        ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![
            clock.game_day,
            clock.display_label,
            clock.elapsed_minutes,
            event_type,
            actor_id,
            visibility,
            location,
            payload_json
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Hybrid 4-layer retrieval: Layer 1 pinned + scored Layer 3 candidates
/// Score = (0.30 * recency + 0.30 * importance + 0.30 * relevance + 0.10 * salience) * confidence
pub fn retrieve_scored_memories(
    conn: &Connection,
    owner_char_id: &str,
    query_text: &str,
    now_min: i64,
    limit: usize,
) -> AppResult<Vec<MemoryItemView>> {
    let mut candidates: HashMap<i64, (MemoryItemView, f64)> = HashMap::new();

    // 1. Pinned Layer 1 memories (always included, bypass decay)
    let mut pinned = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, owner_char_id, subject_char_id, game_day, game_time_label,
                    created_at_min, last_recalled_min, location, memory_kind, visibility,
                    confidence, importance, emotional_salience, is_pinned, superseded_by_id,
                    source_type, memory_text
             FROM character_memories
             WHERE owner_char_id = ?1 AND superseded_by_id IS NULL AND is_pinned = 1
             ORDER BY importance DESC, created_at_min DESC
             LIMIT 4",
        )?;
        let rows = stmt.query_map(params![owner_char_id], map_memory_row)?;
        for r in rows {
            pinned.push(r?);
        }
    }

    // 2. FTS5 keyword pool
    if let Some(fts_q) = build_safe_fts_query(query_text) {
        let mut stmt = conn.prepare(
            "SELECT m.id, m.owner_char_id, m.subject_char_id, m.game_day, m.game_time_label,
                    m.created_at_min, m.last_recalled_min, m.location, m.memory_kind, m.visibility,
                    m.confidence, m.importance, m.emotional_salience, m.is_pinned, m.superseded_by_id,
                    m.source_type, m.memory_text, bm25(character_memories_fts) AS rank
             FROM character_memories_fts
             JOIN character_memories m ON m.id = character_memories_fts.rowid
             WHERE character_memories_fts MATCH ?1
               AND m.owner_char_id = ?2
               AND m.superseded_by_id IS NULL
               AND m.is_pinned = 0
             ORDER BY rank ASC
             LIMIT 15",
        )?;
        let mut raw_hits: Vec<(MemoryItemView, f64)> = Vec::new();
        if let Ok(rows) = stmt.query_map(params![fts_q, owner_char_id], |row| {
            let item = map_memory_row(row)?;
            let rank: f64 = row.get(17)?;
            Ok((item, rank))
        }) {
            for r in rows.flatten() {
                raw_hits.push(r);
            }
        }
        if !raw_hits.is_empty() {
            let min_r = raw_hits.iter().map(|(_, r)| *r).fold(f64::INFINITY, f64::min);
            let max_r = raw_hits.iter().map(|(_, r)| *r).fold(f64::NEG_INFINITY, f64::max);
            let span = (max_r - min_r).abs().max(0.0001);
            for (item, rank) in raw_hits {
                let relevance = if (max_r - min_r).abs() < 0.0001 {
                    1.0
                } else {
                    1.0 - ((rank - min_r) / span).clamp(0.0, 1.0)
                };
                candidates.insert(item.id, (item, relevance));
            }
        }
    }

    // 3. Recent pool
    {
        let mut stmt = conn.prepare(
            "SELECT id, owner_char_id, subject_char_id, game_day, game_time_label,
                    created_at_min, last_recalled_min, location, memory_kind, visibility,
                    confidence, importance, emotional_salience, is_pinned, superseded_by_id,
                    source_type, memory_text
             FROM character_memories
             WHERE owner_char_id = ?1 AND superseded_by_id IS NULL AND is_pinned = 0
             ORDER BY created_at_min DESC
             LIMIT 6",
        )?;
        let rows = stmt.query_map(params![owner_char_id], map_memory_row)?;
        for r in rows {
            let item = r?;
            candidates.entry(item.id).or_insert((item, 0.2));
        }
    }

    // 4. Importance pool
    {
        let mut stmt = conn.prepare(
            "SELECT id, owner_char_id, subject_char_id, game_day, game_time_label,
                    created_at_min, last_recalled_min, location, memory_kind, visibility,
                    confidence, importance, emotional_salience, is_pinned, superseded_by_id,
                    source_type, memory_text
             FROM character_memories
             WHERE owner_char_id = ?1 AND superseded_by_id IS NULL AND is_pinned = 0
             ORDER BY importance DESC, created_at_min DESC
             LIMIT 6",
        )?;
        let rows = stmt.query_map(params![owner_char_id], map_memory_row)?;
        for r in rows {
            let item = r?;
            candidates.entry(item.id).or_insert((item, 0.15));
        }
    }

    let mut scored: Vec<MemoryItemView> = candidates
        .into_values()
        .map(|(mut item, rel)| {
            let hours = ((now_min - item.last_recalled_min).max(0) as f64) / 60.0;
            let recency = (-0.018 * hours).exp();
            let imp = (item.importance as f64) / 10.0;
            let sal = item.emotional_salience.clamp(0.0, 1.0);
            let score = (0.30 * recency + 0.30 * imp + 0.30 * rel + 0.10 * sal) * item.confidence;
            item.recall_score = Some((score * 100.0).round() / 100.0);
            item
        })
        .collect();

    scored.sort_by(|a, b| {
        b.recall_score
            .unwrap_or(0.0)
            .partial_cmp(&a.recall_score.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    scored.truncate(limit);

    // Update last_recalled_min for retrieved rows
    for m in &scored {
        let _ = conn.execute(
            "UPDATE character_memories SET last_recalled_min = ?1 WHERE id = ?2",
            params![now_min, m.id],
        );
    }

    pinned.extend(scored);
    Ok(pinned)
}

pub fn list_memories_for_inspector(
    conn: &Connection,
    owner_char_id: &str,
    filter: &str,
) -> AppResult<Vec<MemoryItemView>> {
    let sql = match filter {
        "pinned" => {
            "SELECT id, owner_char_id, subject_char_id, game_day, game_time_label,
                    created_at_min, last_recalled_min, location, memory_kind, visibility,
                    confidence, importance, emotional_salience, is_pinned, superseded_by_id,
                    source_type, memory_text
             FROM character_memories
             WHERE owner_char_id = ?1 AND is_pinned = 1 AND superseded_by_id IS NULL
             ORDER BY created_at_min DESC LIMIT 100"
        }
        "private_pair" | "public" | "rumor" | "witnessed" => {
            "SELECT id, owner_char_id, subject_char_id, game_day, game_time_label,
                    created_at_min, last_recalled_min, location, memory_kind, visibility,
                    confidence, importance, emotional_salience, is_pinned, superseded_by_id,
                    source_type, memory_text
             FROM character_memories
             WHERE owner_char_id = ?1 AND visibility = ?2 AND superseded_by_id IS NULL
             ORDER BY created_at_min DESC LIMIT 100"
        }
        "superseded" => {
            "SELECT id, owner_char_id, subject_char_id, game_day, game_time_label,
                    created_at_min, last_recalled_min, location, memory_kind, visibility,
                    confidence, importance, emotional_salience, is_pinned, superseded_by_id,
                    source_type, memory_text
             FROM character_memories
             WHERE owner_char_id = ?1 AND superseded_by_id IS NOT NULL
             ORDER BY created_at_min DESC LIMIT 100"
        }
        _ => {
            "SELECT id, owner_char_id, subject_char_id, game_day, game_time_label,
                    created_at_min, last_recalled_min, location, memory_kind, visibility,
                    confidence, importance, emotional_salience, is_pinned, superseded_by_id,
                    source_type, memory_text
             FROM character_memories
             WHERE owner_char_id = ?1 AND superseded_by_id IS NULL
             ORDER BY is_pinned DESC, created_at_min DESC LIMIT 100"
        }
    };

    let mut stmt = conn.prepare(sql)?;
    let mut out = Vec::new();
    match filter {
        "private_pair" | "public" | "rumor" | "witnessed" => {
            let rows = stmt.query_map(params![owner_char_id, filter], map_memory_row)?;
            for r in rows {
                out.push(r?);
            }
        }
        _ => {
            let rows = stmt.query_map(params![owner_char_id], map_memory_row)?;
            for r in rows {
                out.push(r?);
            }
        }
    }
    Ok(out)
}

pub fn format_memories_for_prompt(memories: &[MemoryItemView]) -> String {
    if memories.is_empty() {
        return "- No notable memories yet.".to_string();
    }
    memories
        .iter()
        .map(|m| {
            if m.confidence < 0.8 || m.visibility == "rumor" {
                format!("- [{} | RUMOR] {}", m.game_time_label, m.memory_text)
            } else if m.is_pinned {
                format!("- [PINNED] {}", m.memory_text)
            } else {
                format!("- [{}] {}", m.game_time_label, m.memory_text)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn map_memory_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryItemView> {
    let pinned_int: i64 = row.get(13)?;
    Ok(MemoryItemView {
        id: row.get(0)?,
        owner_char_id: row.get(1)?,
        subject_char_id: row.get(2)?,
        game_day: row.get(3)?,
        game_time_label: row.get(4)?,
        created_at_min: row.get(5)?,
        last_recalled_min: row.get(6)?,
        location: row.get(7)?,
        memory_kind: row.get(8)?,
        visibility: row.get(9)?,
        confidence: row.get(10)?,
        importance: row.get(11)?,
        emotional_salience: row.get(12)?,
        is_pinned: pinned_int == 1,
        superseded_by_id: row.get(14)?,
        source_type: row.get(15)?,
        memory_text: row.get(16)?,
        recall_score: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema::SCHEMA_SQL;
    use crate::sim::clock::compute_clock;

    #[test]
    fn memory_retrieval_isolates_owner() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA_SQL).unwrap();
        conn.execute(
            "INSERT INTO characters (id, is_player, is_blank_slate, name, handle, gender_type) VALUES ('p',1,0,'Jace','jace','Male'), ('a',0,0,'Lia','lia','Female'), ('b',0,0,'Jared','jared','Male')",
            [],
        ).unwrap();
        let clock = compute_clock("2026-09-07T07:30:00", 60, "Clear");
        insert_memory(&conn, NewMemory {
            owner_char_id: "a",
            subject_char_id: Some("p"),
            clock: &clock,
            location: Some("DM"),
            memory_kind: "episodic",
            visibility: "private_pair",
            confidence: 1.0,
            importance: 8,
            emotional_salience: 0.7,
            is_pinned: false,
            source_event_id: None,
            source_type: "dm",
            memory_text: "Player shared a private secret about quitting the team.",
        }).unwrap();
        let lia_hits = retrieve_scored_memories(&conn, "a", "secret team", 120, 5).unwrap();
        let jared_hits = retrieve_scored_memories(&conn, "b", "secret team", 120, 5).unwrap();
        assert_eq!(lia_hits.len(), 1);
        assert_eq!(jared_hits.len(), 0);
    }
}
