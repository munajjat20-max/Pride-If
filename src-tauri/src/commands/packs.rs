use std::io::{Cursor, Read, Write};

use base64::Engine;
use tauri::State;
use uuid::Uuid;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::commands::stories::{initialize_story_db, read_story_summary};
use crate::error::{AppError, AppResult};
use crate::models::{CharacterDraft, CreateStoryPayload, PlayerDraft, StorySummary};
use crate::state::{ActiveStory, AppState};

#[tauri::command]
pub fn export_statuspack_base64(state: State<'_, AppState>) -> AppResult<String> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    let conn = &active.conn;

    let (title, description, genre, difficulty, start_iso): (String, String, String, String, String) =
        conn.query_row(
            "SELECT title, description, genre, difficulty, start_iso FROM story_meta LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;

    let mut chars = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT name, handle, gender_type, description, behavior, routine_preset, secret_fact
             FROM characters WHERE is_player = 0",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(CharacterDraft {
                name: r.get(0)?,
                handle: r.get(1)?,
                gender_type: r.get(2)?,
                description: r.get(3)?,
                behavior: r.get(4)?,
                starting_relation: "Acquaintance".into(),
                routine_preset: r.get(5)?,
                secret_fact: r.get(6)?,
            })
        })?;
        for row in rows {
            chars.push(row?);
        }
    }

    let player = conn.query_row(
        "SELECT is_blank_slate, name, handle, gender_type, behavior, description, followers
         FROM characters WHERE is_player = 1 LIMIT 1",
        [],
        |r| {
            Ok(PlayerDraft {
                is_blank_slate: r.get::<_, i64>(0)? == 1,
                name: r.get(1)?,
                handle: r.get(2)?,
                gender_type: r.get(3)?,
                behavior: r.get(4)?,
                description: r.get(5)?,
                starting_followers: r.get(6)?,
            })
        },
    )?;

    let manifest = CreateStoryPayload {
        title,
        description,
        genre,
        start_iso,
        difficulty,
        auto_beats: false,
        characters: chars,
        player,
    };

    let manifest_json = serde_json::to_vec_pretty(&manifest)?;
    let mut buf = Vec::new();
    {
        let cursor = Cursor::new(&mut buf);
        let mut zip = ZipWriter::new(cursor);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("manifest.json", opts)?;
        zip.write_all(&manifest_json)?;
        zip.finish()?;
    }
    Ok(base64::engine::general_purpose::STANDARD.encode(buf))
}

#[tauri::command]
pub fn import_statuspack_base64(
    state: State<'_, AppState>,
    zip_base64: String,
) -> AppResult<StorySummary> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(zip_base64.trim())
        .map_err(|e| AppError::Validation(format!("Invalid base64 pack: {}", e)))?;
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut manifest_file = archive
        .by_name("manifest.json")
        .map_err(|_| AppError::Validation("Archive missing manifest.json".into()))?;
    let mut manifest_str = String::new();
    manifest_file.read_to_string(&mut manifest_str)?;
    let payload: CreateStoryPayload = serde_json::from_str(&manifest_str)?;

    let story_id = Uuid::new_v4().to_string();
    let db_path = state.story_db_path(&story_id);
    let conn = initialize_story_db(&db_path, &story_id, &payload, None, None, None)?;
    let summary = read_story_summary(&conn, &story_id)?;
    let mut guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    *guard = Some(ActiveStory {
        story_id,
        db_path,
        conn,
    });
    Ok(summary)
}
