use rusqlite::{params, Connection};

use crate::error::AppResult;
use crate::sim::stats::derive_relationship_label;

#[derive(Debug, Clone)]
pub struct EdgeRow {
    pub from_id: String,
    pub from_name: String,
    pub to_id: String,
    pub to_name: String,
    pub label: String,
    pub affinity: i64,
    pub trust: i64,
    pub tension: i64,
}

/// Inserts or updates a directional relationship edge, clamping affinity/trust to -100..100
/// and tension to 0..100.
pub fn upsert_relationship_edge(
    conn: &Connection,
    from_id: &str,
    to_id: &str,
    affinity: i64,
    trust: i64,
    tension: i64,
    label_override: Option<&str>,
    romance: &str,
    elapsed_min: i64,
) -> AppResult<()> {
    if from_id == to_id || from_id.is_empty() || to_id.is_empty() {
        return Ok(());
    }
    let aff = affinity.clamp(-100, 100);
    let tr = trust.clamp(-100, 100);
    let ten = tension.clamp(0, 100);
    let lbl = label_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| derive_relationship_label(aff, tr, ten, romance).to_string());

    conn.execute(
        "INSERT INTO relationships (char_a_id, char_b_id, affinity, trust, tension, label, romance_state, last_interaction_min)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(char_a_id, char_b_id) DO UPDATE SET
           affinity = excluded.affinity,
           trust = excluded.trust,
           tension = excluded.tension,
           label = excluded.label,
           romance_state = excluded.romance_state,
           last_interaction_min = excluded.last_interaction_min",
        params![from_id, to_id, aff, tr, ten, lbl, romance, elapsed_min],
    )?;
    Ok(())
}

/// Applies clamped per-turn deltas (±15) to a directional edge, creating it if absent.
pub fn apply_relationship_delta(
    conn: &Connection,
    from_id: &str,
    to_id: &str,
    d_aff: i64,
    d_trust: i64,
    d_tension: i64,
    label_override: Option<&str>,
    elapsed_min: i64,
) -> AppResult<()> {
    let (cur_aff, cur_trust, cur_ten, romance): (i64, i64, i64, String) = conn
        .query_row(
            "SELECT affinity, trust, tension, romance_state FROM relationships WHERE char_a_id = ?1 AND char_b_id = ?2",
            params![from_id, to_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap_or((0, 0, 0, "none".to_string()));

    upsert_relationship_edge(
        conn,
        from_id,
        to_id,
        cur_aff + d_aff.clamp(-15, 15),
        cur_trust + d_trust.clamp(-15, 15),
        cur_ten + d_tension.clamp(-15, 15),
        label_override,
        &romance,
        elapsed_min,
    )
}

/// Fetches direct edges touching `npc_id` UNION 1-hop triangle edges from `player_id`
/// to characters in `npc_id`'s circle, ordered by tension descending.
pub fn fetch_prompt_edges(
    conn: &Connection,
    player_id: &str,
    npc_id: &str,
    limit: usize,
) -> Vec<EdgeRow> {
    let mut out = Vec::new();
    let sql = "
        SELECT r.char_a_id, ca.name, r.char_b_id, cb.name, r.label, r.affinity, r.trust, r.tension
        FROM relationships r
        JOIN characters ca ON ca.id = r.char_a_id
        JOIN characters cb ON cb.id = r.char_b_id
        WHERE r.char_a_id = ?2
           OR r.char_b_id = ?2
           OR (r.char_a_id = ?1 AND r.char_b_id IN (
               SELECT char_b_id FROM relationships WHERE char_a_id = ?2
               UNION
               SELECT char_a_id FROM relationships WHERE char_b_id = ?2
           ))
        ORDER BY ABS(r.tension) DESC, ABS(r.affinity) DESC
        LIMIT ?3
    ";
    if let Ok(mut stmt) = conn.prepare(sql) {
        if let Ok(rows) = stmt.query_map(params![player_id, npc_id, limit as i64], |r| {
            Ok(EdgeRow {
                from_id: r.get(0)?,
                from_name: r.get(1)?,
                to_id: r.get(2)?,
                to_name: r.get(3)?,
                label: r.get(4)?,
                affinity: r.get(5)?,
                trust: r.get(6)?,
                tension: r.get(7)?,
            })
        }) {
            for r in rows.flatten() {
                out.push(r);
            }
        }
    }
    out
}

pub fn format_prompt_edges_compact(edges: &[EdgeRow]) -> String {
    if edges.is_empty() {
        return String::new();
    }
    edges
        .iter()
        .map(|e| format!("{} -> {} ({}, aff {}, ten {})", e.from_name, e.to_name, e.label, e.affinity, e.tension))
        .collect::<Vec<_>>()
        .join("; ")
}
