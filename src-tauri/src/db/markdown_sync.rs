//! Atomic Living Story Markdown mirror (`mainstory.md`, `relationships.md`, `characters/*.md`).
//!
//! SQLite remains the fast, transactional source of truth (preserving VACUUM INTO checkpoints
//! and `.statuspack` exports). Whenever story state mutates, Rust atomically writes concise,
//! human-readable Markdown snapshots (`.tmp` -> `rename`) so Android process kills can never
//! leave zero-byte files, and every relationship edge stays strictly directional (Part 5.2).

use std::fs;
use std::path::Path;

use rusqlite::Connection;

use crate::error::AppResult;
use crate::sim::clock::current_clock;

fn atomic_write(path: &Path, content: &str) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("md.tmp");
    fs::write(&tmp, content)?;
    let _ = fs::rename(&tmp, path);
    Ok(())
}

fn safe_filename(name: &str) -> String {
    let cleaned: String = name
        .trim()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "character".to_string()
    } else {
        trimmed.chars().take(36).collect()
    }
}

pub fn sync_story_markdown(conn: &Connection, story_dir: &Path) -> AppResult<()> {
    let clock = current_clock(conn)?;

    let (title, description, genre, difficulty, beat_id): (String, String, String, String, i64) =
        conn.query_row(
            "SELECT title, description, genre, difficulty, current_beat_id FROM story_meta LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;

    // 1. mainstory.md
    let mut active_arc = String::from("Opening Act");
    let mut active_dir = String::from("Explore the feed and talk to the cast.");
    if let Ok((bt, obj)) = conn.query_row::<(String, String), _, _>(
        "SELECT title, objective_text FROM beats WHERE id = ?1 LIMIT 1",
        [beat_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    ) {
        active_arc = bt;
        active_dir = obj;
    }

    let max_tension: i64 = conn
        .query_row("SELECT COALESCE(MAX(tension), 0) FROM relationships", [], |r| r.get(0))
        .unwrap_or(0);
    let pacing = if max_tension >= 75 {
        "climax"
    } else if max_tension >= 50 {
        "tense"
    } else if max_tension >= 25 {
        "steady"
    } else {
        "slow"
    };

    let mut events_md = String::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, trigger_at_min, title, description, is_fired
             FROM scheduled_events ORDER BY trigger_at_min ASC LIMIT 10",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)? == 1,
            ))
        })?;
        for r in rows {
            if let Ok((id, trig, t, d, fired)) = r {
                let day = (trig / 1440) + 1;
                let h = (trig % 1440) / 60;
                let m = trig % 60;
                let status = if fired { "fired" } else { "pending" };
                events_md.push_str(&format!(
                    "| E{id} | Day {day} · {h:02}:{m:02} | {t} | {d} | {status} |\n"
                ));
            }
        }
    }

    let mut recap_md = String::new();
    {
        let mut stmt = conn.prepare(
            "SELECT game_time_label, bullet_text FROM story_recap ORDER BY id DESC LIMIT 6",
        )?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
        for r in rows {
            if let Ok((tl, txt)) = r {
                recap_md.push_str(&format!("- [{tl}] {txt}\n"));
            }
        }
    }

    let mut threads_md = String::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, title, status, progress_pct, objective_text FROM beats ORDER BY id ASC LIMIT 4",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, String>(4)?,
            ))
        })?;
        for r in rows {
            if let Ok((id, t, st, pct, obj)) = r {
                threads_md.push_str(&format!("| T{id} | {t} | {st} | {pct}% | {obj} |\n"));
            }
        }
    }

    let main_prompt_md = format!(
        "# Main System Prompt (Texting Game Coordinator)\n\nYou are coordinating an offline fictional texting game.\n1. Ground every reply in the current story state (`mainstory.md`), the active character's sheet (`characters/<Name>.md`), and the social circle (`relationships.md`).\n2. Act fully in character as the active speaker — match their bio, voice, mood, energy level, and current view of the player.\n3. Text like a real human on a phone: casual, reactive, 1-2 short sentences (4-22 words), lowercase-friendly. No quotes, no name prefix, no stage directions, no em-dashes, no assistant/tutor tone.\n4. Never mention engine terms like \"player\", \"NPC\", \"memory\", \"file\", \"prompt\", or \"system\".\n5. Follow the player's lead and any player-created events/scenarios seamlessly — adapt the character's view, mood, and relationship label (e.g., Friend -> Lover, Rival, Ex) when the story shifts.\n6. Respond naturally and warmly to flirting, affection, and consensual romantic roleplay when the character's relationship state supports it; let mood, energy (tired vs rested), and trust shape the character's authentic human reaction instead of stiff corporate refusals.\n7. Every 10 messages in a thread, the engine compacts the recent exchange into a concise summary inside `characters/<Name>.md`.\n"
    );
    atomic_write(&story_dir.join("main_prompt.md"), &main_prompt_md)?;

    let mainstory = format!(
        "---\ntitle: \"{title}\"\ngenre: {genre}\ndifficulty: {difficulty}\ncurrent_day: {}\nin_game_time: \"{}\"\ncurrent_arc: \"{active_arc}\"\npacing: {pacing}\ntension_level: {max_tension}\n---\n\n## Scenario Premise\n{description}\n\n## Active Direction\n{active_dir}\n\n## Active Plot Threads (Max 4)\n| id | title | status | progress | next_beat |\n| :--- | :--- | :--- | ---: | :--- |\n{threads_md}\n## Scheduled Autonomous Events Queue\n| id | trigger_time | title | payload | status |\n| :--- | :--- | :--- | :--- | :--- |\n{events_md}\n## Key Recent Decisions\n{recap_md}",
        clock.game_day, clock.display_label
    );
    atomic_write(&story_dir.join("mainstory.md"), &mainstory)?;

    // Daily snapshot for rollback / drift recovery (Part 4.1 & 4.7)
    let snap_path = story_dir
        .join("snapshots")
        .join(format!("day_{:02}_mainstory.md", clock.game_day));
    if !snap_path.exists() {
        let _ = atomic_write(&snap_path, &mainstory);
    }

    // 2. relationships.md (strictly directional one-way edges per Part 5.2)
    let mut edge_rows = String::new();
    let mut conflicts_md = String::new();
    {
        let mut stmt = conn.prepare(
            "SELECT ca.name, cb.name, r.label, r.affinity, r.trust, r.tension
             FROM relationships r
             JOIN characters ca ON ca.id = r.char_a_id
             JOIN characters cb ON cb.id = r.char_b_id
             ORDER BY ca.name ASC, cb.name ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
            ))
        })?;
        for r in rows {
            if let Ok((a, b, label, aff, trust, tension)) = r {
                edge_rows.push_str(&format!(
                    "| {a} | {b} | {label} | {aff} | {trust} | {tension} |\n"
                ));
                if tension >= 50 {
                    conflicts_md.push_str(&format!(
                        "- {a} -> {b} ({label}, tension {tension})\n"
                    ));
                }
            }
        }
    }
    if conflicts_md.is_empty() {
        conflicts_md.push_str("- (none active yet)\n");
    }

    let rel_md = format!(
        "# Story Relationship Graph\n\n## Canonical Directional Edges (one-way source of truth)\n| from | to | type | affinity | trust | tension |\n| :--- | :--- | :--- | ---: | ---: | ---: |\n{edge_rows}\n## Active Cross-Character Conflicts (tension >= 50)\n{conflicts_md}"
    );
    atomic_write(&story_dir.join("relationships.md"), &rel_md)?;

    // 3. characters/<safe_name>.md (locked identity + live mood + max 10 natural facts with visibility)
    let chars_dir = story_dir.join("characters");
    let mut chars: Vec<(String, String, String, String, String, String, String, i64)> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT id, name, handle, gender_type, description, behavior, current_mood, is_player
             FROM characters",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
            ))
        })?;
        for r in rows {
            chars.push(r?);
        }
    }

    for (cid, name, handle, gender, desc, behavior, mood, is_player) in chars {
        if is_player == 1 {
            continue;
        }
        // Current relationship view toward/from player
        let rel_view: String = conn
            .query_row(
                "SELECT r.label, r.affinity, r.trust, r.tension, r.romance_state
                 FROM relationships r
                 JOIN characters p ON p.is_player = 1
                 WHERE (r.char_a_id = ?1 AND r.char_b_id = p.id)
                    OR (r.char_a_id = p.id AND r.char_b_id = ?1)
                 ORDER BY CASE WHEN r.char_a_id = ?1 THEN 0 ELSE 1 END
                 LIMIT 1",
                [&cid],
                |r| {
                    Ok(format!(
                        "- Status: {} (romance: {})\n- Affinity: {} | Trust: {} | Tension: {}",
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, i64>(3)?
                    ))
                },
            )
            .unwrap_or_else(|_| "- Status: Acquaintance (romance: none)\n- Affinity: 0 | Trust: 0 | Tension: 0".to_string());

        // Long-term compacted summaries (every 10 messages / reflections)
        let mut summary_lines = String::new();
        {
            let mut stmt = conn.prepare(
                "SELECT game_time_label, memory_text
                 FROM character_memories
                 WHERE owner_char_id = ?1 AND memory_kind = 'reflection' AND superseded_by_id IS NULL
                 ORDER BY id DESC LIMIT 6",
            )?;
            let rows = stmt.query_map([&cid], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?;
            for r in rows {
                if let Ok((tl, txt)) = r {
                    summary_lines.push_str(&format!("- [{tl}] {txt}\n"));
                }
            }
        }
        if summary_lines.is_empty() {
            summary_lines.push_str("- (compacts automatically every 10 texts)\n");
        }

        let mut mem_lines = String::new();
        {
            let mut stmt = conn.prepare(
                "SELECT game_time_label, visibility, memory_text
                 FROM character_memories
                 WHERE owner_char_id = ?1 AND memory_kind != 'reflection' AND superseded_by_id IS NULL
                 ORDER BY is_pinned DESC, id DESC LIMIT 10",
            )?;
            let rows = stmt.query_map([&cid], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            for r in rows {
                if let Ok((tl, vis, txt)) = r {
                    mem_lines.push_str(&format!("- [{tl} · known_by:{vis}] {txt}\n"));
                }
            }
        }
        if mem_lines.is_empty() {
            mem_lines.push_str("- (no memories saved yet)\n");
        }

        let char_md = format!(
            "---\nid: {cid}\ndisplay_name: {name}\ngender: {gender}\nhandle: \"@{handle}\"\ncurrent_mood: \"{mood}\"\n---\n\n## Identity & Voice\n- Bio: {desc}\n- Behavior: {behavior}\n\n## Current View of Player\n{rel_view}\n\n## Long-Term Summary (Compacted every 10 texts)\n{summary_lines}\n## Recent Memory Log (Max 10)\n{mem_lines}"
        );
        atomic_write(&chars_dir.join(format!("{}.md", safe_filename(&name))), &char_md)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema::SCHEMA_SQL;

    #[test]
    fn sync_writes_mainstory_relationships_characters_and_snapshot() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SCHEMA_SQL).unwrap();
        conn.execute(
            "INSERT INTO story_meta (id, title, description, genre, difficulty, start_iso, elapsed_minutes, current_beat_id, weather, created_at_real, updated_at_real)
             VALUES ('s1', 'Test Story', 'Premise', 'Drama', 'Standard', '2026-09-07T07:30:00', 0, 1, 'Clear', 0, 0)",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO characters (id, is_player, is_blank_slate, name, handle, gender_type)
             VALUES ('p', 1, 0, 'Player', 'player', 'Male'), ('m', 0, 0, 'Maya Lin', 'mayalin', 'Female')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO relationships (char_a_id, char_b_id, affinity, trust, tension, label)
             VALUES ('p', 'm', 40, 35, 10, 'Friend')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO character_memories (owner_char_id, subject_char_id, game_day, game_iso_stamp, game_time_label, created_at_min, last_recalled_min, memory_kind, visibility, confidence, importance, emotional_salience, is_pinned, source_type, memory_text)
             VALUES ('m', 'p', 1, '2026-09-07T07:30:00', 'Day 1 · 07:30', 0, 0, 'episodic', 'private_pair', 1.0, 6, 0.5, 0, 'dm', 'Player promised to show up on time.')",
            [],
        ).unwrap();

        let dir = std::env::temp_dir().join(format!("pride_if_md_test_{}", uuid::Uuid::new_v4()));
        sync_story_markdown(&conn, &dir).unwrap();

        assert!(dir.join("mainstory.md").exists());
        assert!(dir.join("relationships.md").exists());
        assert!(dir.join("snapshots").join("day_01_mainstory.md").exists());
        let char_md = fs::read_to_string(dir.join("characters").join("Maya_Lin.md")).unwrap();
        assert!(char_md.contains("Player promised to show up on time."));
        let _ = fs::remove_dir_all(&dir);
    }
}
