use std::fs;
use std::path::Path;

use rusqlite::{params, Connection};
use tauri::State;
use uuid::Uuid;

use crate::ai::engine::{generate_story_beats, GeneratedBeat};
use crate::db::memory::{insert_memory, record_raw_event, NewMemory};
use crate::db::open_story_db;
use crate::db::sanitize::{clean_handle, slugify_handle};
use crate::error::{AppError, AppResult};
use crate::models::{CharacterDraft, CreateStoryPayload, PlayerDraft, StorySummary};
use crate::sim::clock::{compute_clock, current_clock, real_unix_now, roll_weather};
use crate::sim::director::seed_opening_posts;
use crate::sim::schedules::seed_routine_for_character;
use crate::sim::stats::starting_relation_values;
use crate::state::{ActiveStory, AppState};

pub fn read_story_summary(conn: &Connection, story_id: &str) -> AppResult<StorySummary> {
    let (title, description, genre, difficulty, start_iso, elapsed, weather, current_beat_id, updated_at): (
        String, String, String, String, String, i64, String, i64, i64,
    ) = conn.query_row(
        "SELECT title, description, genre, difficulty, start_iso, elapsed_minutes, weather, current_beat_id, updated_at_real
         FROM story_meta LIMIT 1",
        [],
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
                r.get(6)?,
                r.get(7)?,
                r.get(8)?,
            ))
        },
    )?;

    let beat_title: String = conn
        .query_row(
            "SELECT title FROM beats WHERE id = ?1",
            params![current_beat_id],
            |r| r.get(0),
        )
        .unwrap_or_else(|_| "Opening".to_string());

    let npc_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM characters WHERE is_player = 0",
        [],
        |r| r.get(0),
    )?;

    let (player_name, player_handle, player_desc, is_blank_int): (String, String, String, i64) =
        conn.query_row(
            "SELECT name, handle, description, is_blank_slate FROM characters WHERE is_player = 1 LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;

    let unread_dms: i64 = conn
        .query_row("SELECT COALESCE(SUM(unread_count), 0) FROM dm_threads", [], |r| r.get(0))
        .unwrap_or(0);
    let unread_notifications: i64 = conn
        .query_row("SELECT COUNT(*) FROM notifications WHERE is_read = 0", [], |r| r.get(0))
        .unwrap_or(0);

    let clock = compute_clock(&start_iso, elapsed, &weather);
    let tagline = if is_blank_int == 1 {
        "Blank slate — reputation evolves from play".to_string()
    } else if player_desc.trim().is_empty() {
        description.chars().take(68).collect()
    } else {
        player_desc.chars().take(68).collect()
    };

    Ok(StorySummary {
        id: story_id.to_string(),
        title,
        description,
        genre,
        difficulty,
        current_beat_id,
        current_beat_title: beat_title,
        npc_count,
        player_name,
        player_handle,
        player_tagline: tagline,
        is_blank_slate: is_blank_int == 1,
        clock,
        unread_dms,
        unread_notifications,
        updated_at_real: updated_at,
    })
}

pub fn initialize_story_db(
    db_path: &Path,
    story_id: &str,
    payload: &CreateStoryPayload,
    custom_beats: Option<&[GeneratedBeat]>,
    script_events: Option<&[crate::ai::engine::ScriptedEventDraft]>,
    initial_edges: Option<&[crate::ai::engine::InitialEdgeDraft]>,
) -> AppResult<Connection> {
    if payload.title.trim().is_empty() {
        return Err(AppError::Validation("Story title is required.".into()));
    }
    if payload.characters.is_empty() {
        return Err(AppError::Validation("Add at least one character.".into()));
    }
    let conn = open_story_db(db_path)?;
    let now_real = real_unix_now();
    let start_iso = if payload.start_iso.trim().is_empty() {
        "2026-09-07T07:30:00".to_string()
    } else if payload.start_iso.len() == 16 {
        format!("{}:00", payload.start_iso)
    } else {
        payload.start_iso.clone()
    };
    let weather = roll_weather(1);
    let clock = compute_clock(&start_iso, 0, weather);

    conn.execute(
        "INSERT INTO story_meta (
            id, title, description, genre, difficulty, start_iso,
            elapsed_minutes, current_beat_id, weather, player_action_count,
            last_consolidation_day, created_at_real, updated_at_real
        ) VALUES (?1,?2,?3,?4,?5,?6,0,1,?7,0,0,?8,?8)",
        params![
            story_id,
            payload.title.trim(),
            payload.description.trim(),
            payload.genre.trim(),
            if payload.difficulty.is_empty() { "Standard" } else { payload.difficulty.as_str() },
            start_iso,
            weather,
            now_real
        ],
    )?;

    let mut used_handles: Vec<String> = Vec::new();
    let player_id = "player".to_string();
    let player_name = if payload.player.is_blank_slate || payload.player.name.trim().is_empty() {
        "You".to_string()
    } else {
        payload.player.name.trim().to_string()
    };
    let player_handle = if payload.player.handle.trim().is_empty() {
        slugify_handle(
            if payload.player.is_blank_slate { "newcomer" } else { &player_name },
            &used_handles,
        )
    } else {
        clean_handle(&payload.player.handle)
    };
    used_handles.push(player_handle.clone());

    let player_gender = if payload.player.gender_type.trim().is_empty() {
        "Unspecified".to_string()
    } else {
        payload.player.gender_type.trim().to_string()
    };

    conn.execute(
        "INSERT INTO characters (
            id, is_player, is_blank_slate, name, handle, gender_type,
            description, behavior, inferred_profile, is_verified,
            aura, humor, drama, followers, routine_preset, current_mood, current_location
        ) VALUES (?1,1,?2,?3,?4,?5,?6,?7,?8,1,18.0,14.0,10.0,?9,'Always Online','neutral','Here')",
        params![
            player_id,
            if payload.player.is_blank_slate { 1 } else { 0 },
            player_name,
            player_handle,
            player_gender,
            if payload.player.is_blank_slate { "" } else { payload.player.description.trim() },
            if payload.player.is_blank_slate { "" } else { payload.player.behavior.trim() },
            if payload.player.is_blank_slate {
                Some("Unknown newcomer — play to shape how everyone views you.")
            } else {
                None
            },
            payload.player.starting_followers.max(50),
        ],
    )?;

    let mut first_npc_id = None;
    let mut first_npc_name = None;
    let mut name_to_id: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    name_to_id.insert(player_name.to_ascii_lowercase(), player_id.clone());
    name_to_id.insert("player".to_string(), player_id.clone());
    name_to_id.insert("you".to_string(), player_id.clone());

    for (idx, c) in payload.characters.iter().enumerate() {
        if c.name.trim().is_empty() {
            continue;
        }
        let cid = format!("npc_{}", idx + 1);
        let handle = if c.handle.trim().is_empty() {
            slugify_handle(c.name.trim(), &used_handles)
        } else {
            let h = clean_handle(&c.handle);
            if used_handles.iter().any(|u| u.eq_ignore_ascii_case(&h)) {
                slugify_handle(&h, &used_handles)
            } else {
                h
            }
        };
        used_handles.push(handle.clone());
        let gender = if c.gender_type.trim().is_empty() {
            "Unspecified"
        } else {
            c.gender_type.trim()
        };
        let routine = if c.routine_preset.trim().is_empty() {
            "Student"
        } else {
            c.routine_preset.trim()
        };
        let followers = 450 + (idx as i64 + 1) * 920;

        conn.execute(
            "INSERT INTO characters (
                id, is_player, is_blank_slate, name, handle, gender_type,
                description, behavior, secret_fact, is_verified,
                aura, humor, drama, followers, routine_preset, current_mood, current_location
            ) VALUES (?1,0,0,?2,?3,?4,?5,?6,?7,1,?8,?9,?10,?11,?12,'neutral','Campus')",
            params![
                cid,
                c.name.trim(),
                handle,
                gender,
                c.description.trim(),
                c.behavior.trim(),
                c.secret_fact.as_deref().map(str::trim).filter(|s| !s.is_empty()),
                28.0 + (idx as f64) * 6.5,
                22.0 + ((idx % 3) as f64) * 7.0,
                18.0 + (idx as f64) * 8.0,
                followers,
                routine
            ],
        )?;
        seed_routine_for_character(&conn, &cid, routine)?;

        let (aff, trust, tension, romance) = starting_relation_values(&c.starting_relation);
        let rel_label = if c.starting_relation.trim().is_empty() {
            "Acquaintance"
        } else {
            c.starting_relation.trim()
        };
        conn.execute(
            "INSERT INTO relationships (char_a_id, char_b_id, affinity, trust, tension, label, romance_state, last_interaction_min)
             VALUES (?1,?2,?3,?4,?5,?6,?7,0)",
            params![player_id, cid, aff, trust, tension, rel_label, romance],
        )?;

        let core_mem = format!(
            "{} ({}) — {}. Behavior: {}.",
            c.name.trim(),
            gender,
            c.description.trim(),
            c.behavior.trim()
        );
        insert_memory(
            &conn,
            NewMemory {
                owner_char_id: &cid,
                subject_char_id: Some(&cid),
                clock: &clock,
                location: Some("Origin"),
                memory_kind: "pinned",
                visibility: "private_pair",
                confidence: 1.0,
                importance: 10,
                emotional_salience: 0.4,
                is_pinned: true,
                source_event_id: None,
                source_type: "event",
                memory_text: &core_mem,
            },
        )?;

        if let Some(secret) = c.secret_fact.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            insert_memory(
                &conn,
                NewMemory {
                    owner_char_id: &cid,
                    subject_char_id: Some(&cid),
                    clock: &clock,
                    location: Some("Private Secret"),
                    memory_kind: "pinned",
                    visibility: "private_pair",
                    confidence: 1.0,
                    importance: 9,
                    emotional_salience: 0.75,
                    is_pinned: true,
                    source_event_id: None,
                    source_type: "event",
                    memory_text: &format!("Secret: {}", secret),
                },
            )?;
        }

        if !payload.player.is_blank_slate && !payload.player.description.trim().is_empty() {
            insert_memory(
                &conn,
                NewMemory {
                    owner_char_id: &cid,
                    subject_char_id: Some(&player_id),
                    clock: &clock,
                    location: Some("Reputation"),
                    memory_kind: "pinned",
                    visibility: "public",
                    confidence: 0.9,
                    importance: 8,
                    emotional_salience: 0.5,
                    is_pinned: true,
                    source_event_id: None,
                    source_type: "event",
                    memory_text: &format!(
                        "First impression of @{}: {}",
                        player_handle,
                        payload.player.description.trim()
                    ),
                },
            )?;
        }

        if first_npc_id.is_none() {
            first_npc_id = Some(cid.clone());
            first_npc_name = Some(c.name.trim().to_string());
        }
        name_to_id.insert(c.name.trim().to_ascii_lowercase(), cid.clone());
    }

    // Pass 0: seed NPC<->NPC edges & asymmetric reverse NPC->Player edges
    if let Some(edges) = initial_edges {
        for e in edges {
            let from_id = name_to_id.get(&e.from_name.trim().to_ascii_lowercase());
            let to_id = name_to_id.get(&e.to_name.trim().to_ascii_lowercase());
            if let (Some(fid), Some(tid)) = (from_id, to_id) {
                let _ = crate::db::relationships::upsert_relationship_edge(
                    &conn,
                    fid,
                    tid,
                    e.affinity,
                    e.trust,
                    e.tension,
                    Some(&e.label),
                    "none",
                    0,
                );
            }
        }
    }

    let npc_ref = first_npc_name.unwrap_or_else(|| "your rival".to_string());
    let fallback_beats = vec![
        GeneratedBeat {
            title: "First Bell".to_string(),
            blurb: format!(
                "Everyone at {} is watching your opening move before the first schedule block wraps up.",
                payload.title.trim()
            ),
            objective_text: format!("Build rapport or spark tension with {} in DMs or on the timeline.", npc_ref),
            alt_path_label: Some(format!("Side with {} before the rumor hits", npc_ref)),
            cinematic_prompt: format!("cinematic {} opening scene, {}, dramatic lighting, no text", payload.genre.to_lowercase(), payload.title.trim()),
        },
        GeneratedBeat {
            title: "Whispers on the Feed".to_string(),
            blurb: "Screenshots and rumors start circulating. Private alliances get tested in public threads.".to_string(),
            objective_text: "Decide whether to keep things quiet or call someone out publicly.".to_string(),
            alt_path_label: Some("Leak a private truth to flip the feed".to_string()),
            cinematic_prompt: format!("moody {} evening scene, glowing phone screen light, tension, no text", payload.genre.to_lowercase()),
        },
        GeneratedBeat {
            title: "After Hours".to_string(),
            blurb: "The story reaches its turning point once night settles and everyone shows where they really stand.".to_string(),
            objective_text: "Lock in your standing and resolve the main conflict.".to_string(),
            alt_path_label: None,
            cinematic_prompt: format!("dramatic late night {} climax scene, streetlights in rain, no text", payload.genre.to_lowercase()),
        },
    ];
    let beats_to_seed = custom_beats.unwrap_or(&fallback_beats);

    for (i, b) in beats_to_seed.iter().enumerate() {
        let id = (i + 1) as i64;
        let status = if id == 1 { "active" } else { "locked" };
        let pct = if id == 1 { 15 } else { 0 };
        conn.execute(
            "INSERT INTO beats (id, title, blurb, objective_text, progress_pct, status, cinematic_prompt, unlocked_at_min)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                id,
                b.title,
                b.blurb,
                b.objective_text,
                pct,
                status,
                b.cinematic_prompt,
                if id == 1 { Some(0i64) } else { None::<i64> }
            ],
        )?;
        if let Some(lbl) = &b.alt_path_label {
            if !lbl.trim().is_empty() {
                conn.execute(
                    "INSERT INTO beat_paths (beat_id, label, condition_hint, target_beat_id, is_taken)
                     VALUES (?1,?2,'Build tension above 50 or trigger a late-night event',?3,0)",
                    params![id, lbl, id + 1],
                )?;
            }
        }
    }

    let participants = serde_json::to_string(&first_npc_id.iter().cloned().collect::<Vec<_>>())?;
    let cast_names: Vec<String> = payload
        .characters
        .iter()
        .map(|c| c.name.trim().to_string())
        .filter(|n| !n.is_empty())
        .collect();
    let owned_fallback;
    let events_slice: &[crate::ai::engine::ScriptedEventDraft] = match script_events {
        Some(list) if !list.is_empty() => list,
        _ => {
            let default_settings = crate::models::EngineSettings {
                mode: "offline_sim".into(),
                ..Default::default()
            };
            owned_fallback = crate::ai::engine::generate_ten_day_script(
                &default_settings,
                payload.title.trim(),
                payload.description.trim(),
                payload.genre.trim(),
                &cast_names,
            );
            &owned_fallback
        }
    };
    // Subtract story start minute-of-day so Day 0 16:00 from 07:30 shows ~8h 30m (not 15h 30m)
    let start_mod: i64 = chrono::NaiveDateTime::parse_from_str(&start_iso, "%Y-%m-%dT%H:%M:%S")
        .map(|dt| {
            use chrono::Timelike;
            (dt.hour() as i64) * 60 + (dt.minute() as i64)
        })
        .unwrap_or(7 * 60 + 30);
    for ev in events_slice {
        let raw_min = (ev.day_offset * 1440) + (ev.hour * 60) - start_mod;
        let trigger_min = raw_min.max(if ev.day_offset == 0 { 15 } else { 0 });
        conn.execute(
            "INSERT INTO scheduled_events (title, description, location, trigger_at_min, participants_json, is_fired)
             VALUES (?1,?2,?3,?4,?5,0)",
            params![ev.title, ev.description, ev.location, trigger_min, participants],
        )?;
    }

    conn.execute(
        "INSERT INTO story_recap (beat_id, game_day, game_time_label, created_at_min, bullet_text)
         VALUES (1,?1,?2,0,?3)",
        params![
            clock.game_day,
            clock.display_label,
            format!("Story started — {}.", payload.title.trim())
        ],
    )?;

    record_raw_event(
        &conn,
        &clock,
        "scene",
        Some(&player_id),
        "public",
        Some("Origin"),
        &serde_json::json!({ "title": payload.title, "event": "story_created" }).to_string(),
    )?;

    seed_opening_posts(&conn, &clock, &player_id, &player_handle)?;
    Ok(conn)
}

#[tauri::command]
pub fn list_stories(state: State<'_, AppState>) -> AppResult<Vec<StorySummary>> {
    let mut out = Vec::new();
    if let Ok(entries) = fs::read_dir(&state.stories_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let db_path = path.join("story.db");
            if !db_path.exists() {
                continue;
            }
            let Some(id) = path.file_name().and_then(|s| s.to_str()).map(|s| s.to_string()) else {
                continue;
            };
            if let Ok(conn) = open_story_db(&db_path) {
                if let Ok(summary) = read_story_summary(&conn, &id) {
                    out.push(summary);
                }
            }
        }
    }
    out.sort_by(|a, b| b.updated_at_real.cmp(&a.updated_at_real));
    Ok(out)
}

#[tauri::command]
pub fn create_story(
    state: State<'_, AppState>,
    payload: CreateStoryPayload,
) -> AppResult<StorySummary> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("State lock poisoned".into()))?
        .clone();

    let cast_names_for_ai: Vec<String> = payload
        .characters
        .iter()
        .filter(|c| !c.name.trim().is_empty())
        .map(|c| c.name.trim().to_string())
        .collect();

    // Generate beats & 10-day scenario script OUTSIDE any DB Mutex using the real loaded AI settings
    let generated_beats = if payload.auto_beats {
        Some(generate_story_beats(
            &settings,
            payload.title.trim(),
            payload.description.trim(),
            payload.genre.trim(),
            &cast_names_for_ai,
        ))
    } else {
        None
    };

    let ten_day_script = crate::ai::engine::generate_ten_day_script(
        &settings,
        payload.title.trim(),
        payload.description.trim(),
        payload.genre.trim(),
        &cast_names_for_ai,
    );

    let player_name_for_ai = if payload.player.is_blank_slate || payload.player.name.trim().is_empty() {
        "You"
    } else {
        payload.player.name.trim()
    };
    let initial_edges = crate::ai::engine::generate_initial_relationships(
        &settings,
        payload.title.trim(),
        payload.description.trim(),
        player_name_for_ai,
        &cast_names_for_ai,
    );

    let story_id = Uuid::new_v4().to_string();
    let db_path = state.story_db_path(&story_id);
    let _ = fs::create_dir_all(state.story_assets_dir(&story_id));
    let conn = initialize_story_db(
        &db_path,
        &story_id,
        &payload,
        generated_beats.as_deref(),
        Some(&ten_day_script),
        Some(&initial_edges),
    )?;
    let summary = read_story_summary(&conn, &story_id)?;
    let _ = crate::db::markdown_sync::sync_story_markdown(&conn, &state.story_dir(&story_id));
    let mut guard = state
        .active
        .lock()
        .map_err(|_| AppError::Engine("State lock poisoned".into()))?;
    *guard = Some(ActiveStory {
        story_id,
        db_path,
        conn,
    });
    Ok(summary)
}

#[tauri::command]
pub fn load_story(state: State<'_, AppState>, story_id: String) -> AppResult<StorySummary> {
    let db_path = state.story_db_path(&story_id);
    if !db_path.exists() {
        return Err(AppError::NotFound(format!("Story '{}' not found.", story_id)));
    }
    let conn = open_story_db(&db_path)?;
    let _clock = current_clock(&conn)?;
    let summary = read_story_summary(&conn, &story_id)?;
    let _ = crate::db::markdown_sync::sync_story_markdown(&conn, &state.story_dir(&story_id));
    let mut guard = state
        .active
        .lock()
        .map_err(|_| AppError::Engine("State lock poisoned".into()))?;
    *guard = Some(ActiveStory {
        story_id,
        db_path,
        conn,
    });
    Ok(summary)
}

#[tauri::command]
pub fn delete_story(state: State<'_, AppState>, story_id: String) -> AppResult<()> {
    {
        let mut guard = state
            .active
            .lock()
            .map_err(|_| AppError::Engine("State lock poisoned".into()))?;
        if guard.as_ref().map(|a| a.story_id.as_str()) == Some(story_id.as_str()) {
            *guard = None;
        }
    }
    let dir = state.story_dir(&story_id);
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    Ok(())
}

#[tauri::command]
pub fn seed_starter_pack(
    state: State<'_, AppState>,
    pack_id: String,
) -> AppResult<StorySummary> {
    let payload = match pack_id.as_str() {
        "shadow_academy" => CreateStoryPayload {
            title: "Shadow Academy".into(),
            description: "Secret houses, late-night library deals, and old rivalries at a secluded gothic boarding school.".into(),
            genre: "Dark Fantasy".into(),
            start_iso: "2026-10-12T18:15:00".into(),
            difficulty: "Standard".into(),
            auto_beats: false,
            characters: vec![
                CharacterDraft {
                    name: "Rowan Vale".into(),
                    handle: "rowanv".into(),
                    gender_type: "Non-binary".into(),
                    description: "Top archivist, keeps banned scrolls hidden behind polite smiles.".into(),
                    behavior: "Measured, witty, guarded about motives, texts at midnight.".into(),
                    starting_relation: "Acquaintance".into(),
                    routine_preset: "Night Owl".into(),
                    secret_fact: Some("Knows who stole the founder's ring.".into()),
                },
                CharacterDraft {
                    name: "Caspian Rook".into(),
                    handle: "caspianr".into(),
                    gender_type: "Male".into(),
                    description: "Head prefect from an old legacy house, fierce rival to outsiders.".into(),
                    behavior: "Sharp, dry sarcasm in public, surprisingly fair in private.".into(),
                    starting_relation: "Rival".into(),
                    routine_preset: "Student".into(),
                    secret_fact: None,
                },
                CharacterDraft {
                    name: "Mina Vance".into(),
                    handle: "minav".into(),
                    gender_type: "Female".into(),
                    description: "Runs the campus rumor bulletin and hears everything first.".into(),
                    behavior: "Warm, teasing, fast typer, loves bold moves.".into(),
                    starting_relation: "Friend".into(),
                    routine_preset: "Always Online".into(),
                    secret_fact: None,
                },
            ],
            player: PlayerDraft {
                is_blank_slate: true,
                name: String::new(),
                handle: String::new(),
                gender_type: "Unspecified".into(),
                behavior: String::new(),
                description: String::new(),
                starting_followers: 180,
            },
        },
        _ => CreateStoryPayload {
            title: "Westbridge High".into(),
            description: "Rivalries, late-night texts, and team drama at Westbridge High.".into(),
            genre: "School".into(),
            start_iso: "2026-09-07T07:30:00".into(),
            difficulty: "Standard".into(),
            auto_beats: false,
            characters: vec![
                CharacterDraft {
                    name: "Lia Zhang".into(),
                    handle: "liaz".into(),
                    gender_type: "Female".into(),
                    description: "Varsity captain, guarded, popular, takes practice seriously.".into(),
                    behavior: "Dry humor in public, fiercely loyal in DMs, hates being ignored.".into(),
                    starting_relation: "Acquaintance".into(),
                    routine_preset: "Athlete".into(),
                    secret_fact: Some("Thinking about transferring next semester.".into()),
                },
                CharacterDraft {
                    name: "Jared Alexander".into(),
                    handle: "jareda".into(),
                    gender_type: "Male".into(),
                    description: "Loud star player used to running the hallway and winning arguments.".into(),
                    behavior: "Competitive, petty on the timeline, respects people who stand their ground.".into(),
                    starting_relation: "Rival".into(),
                    routine_preset: "Athlete".into(),
                    secret_fact: None,
                },
                CharacterDraft {
                    name: "Eden Mccroy".into(),
                    handle: "edenm".into(),
                    gender_type: "Female".into(),
                    description: "Always knows where the drama is before anyone else posts.".into(),
                    behavior: "Expressive, chaotic energy, loyal if you keep her in the loop.".into(),
                    starting_relation: "Friend".into(),
                    routine_preset: "Night Owl".into(),
                    secret_fact: None,
                },
                CharacterDraft {
                    name: "Enzo".into(),
                    handle: "enzok".into(),
                    gender_type: "Male".into(),
                    description: "Quiet artist who sits near the back and notices every small detail.".into(),
                    behavior: "Calm, blunt, zero tolerance for fake energy.".into(),
                    starting_relation: "Stranger".into(),
                    routine_preset: "Student".into(),
                    secret_fact: None,
                },
            ],
            player: PlayerDraft {
                is_blank_slate: false,
                name: "Jace".into(),
                handle: "JaceHale".into(),
                gender_type: "Male".into(),
                behavior: "Calm, sharp, observant, flirty when challenged".into(),
                description: "New transfer student, rumored trouble, hard to rattle".into(),
                starting_followers: 6500,
            },
        },
    };
    let story_id = Uuid::new_v4().to_string();
    let db_path = state.story_db_path(&story_id);
    let _ = fs::create_dir_all(state.story_assets_dir(&story_id));
    let conn = initialize_story_db(&db_path, &story_id, &payload, None, None, None)?;
    let summary = read_story_summary(&conn, &story_id)?;
    let _ = crate::db::markdown_sync::sync_story_markdown(&conn, &state.story_dir(&story_id));
    let mut guard = state
        .active
        .lock()
        .map_err(|_| AppError::Engine("State lock poisoned".into()))?;
    *guard = Some(ActiveStory {
        story_id,
        db_path,
        conn,
    });
    Ok(summary)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CastGenResponse {
    pub cast: Vec<crate::ai::engine::GeneratedCastMember>,
    pub source: String,
    pub error: Option<String>,
    pub latency_ms: Option<u64>,
}

#[tauri::command]
pub fn generate_story_cast(
    state: State<'_, AppState>,
    title: String,
    description: String,
    genre: String,
    count: usize,
    avoid_names: Option<Vec<String>>,
) -> AppResult<CastGenResponse> {
    let settings = state
        .settings
        .lock()
        .map_err(|_| AppError::Engine("Lock poisoned".into()))?
        .clone();
    let avoid = avoid_names.unwrap_or_default();
    let (cast, meta) = crate::ai::engine::generate_cast(&settings, &title, &description, &genre, count, &avoid);
    if let Ok(mut coord) = state.coordinator.lock() {
        coord.record_call(&meta.source, meta.latency_ms, meta.error.clone());
    }
    Ok(CastGenResponse {
        cast,
        source: meta.source,
        error: meta.error,
        latency_ms: meta.latency_ms,
    })
}