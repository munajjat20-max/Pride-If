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

    let mainstory = format!(
        "---\ntitle: \"{title}\"\ngenre: {genre}\ndifficulty: {difficulty}\ncurrent_day: {}\nin_game_time: \"{}\"\ncurrent_arc: \"{active_arc}\"\npacing: {pacing}\ntension_level: {max_tension}\n---\n\n## Scenario Premise\n{description}\n\n## Active Direction\n{active_dir}\n\n## Scheduled Autonomous Events Queue\n| id | trigger_time | title | payload | status |\n| :--- | :--- | :--- | :--- | :--- |\n{events_md}\n## Key Recent Decisions\n{recap_md}",
        clock.game_day, clock.display_label
    );
    atomic_write(&story_dir.join("mainstory.md"), &mainstory)?;

    // 2. relationships.md (strictly directional one-way edges per Part 5.2)
    let mut edge_rows = String::new();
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
            }
        }
    }

    let rel_md = format!(
        "# Story Relationship Graph\n\n## Canonical Directional Edges (one-way source of truth)\n| from | to | type | affinity | trust | tension |\n| :--- | :--- | :--- | ---: | ---: | ---: |\n{edge_rows}"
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
        let mut mem_lines = String::new();
        {
            let mut stmt = conn.prepare(
                "SELECT game_time_label, visibility, memory_text
                 FROM memories
                 WHERE owner_char_id = ?1 AND superseded_by_id IS NULL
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
            "---\nid: {cid}\ndisplay_name: {name}\ngender: {gender}\nhandle: \"@{handle}\"\ncurrent_mood: \"{mood}\"\n---\n\n## Identity & Voice\n- Bio: {desc}\n- Behavior: {behavior}\n\n## Recent Memory Log (Max 10)\n{mem_lines}"
        );
        atomic_write(&chars_dir.join(format!("{}.md", safe_filename(&name))), &char_md)?;
    }

    Ok(())
}
