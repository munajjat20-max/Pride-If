use rusqlite::params;
use tauri::State;

use crate::db::memory::list_memories_for_inspector;
use crate::error::{AppError, AppResult};
use crate::models::MemoryItemView;
use crate::state::AppState;

#[tauri::command]
pub fn inspect_character_memory(
    state: State<'_, AppState>,
    char_id: String,
    filter: Option<String>,
) -> AppResult<Vec<MemoryItemView>> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    list_memories_for_inspector(&active.conn, &char_id, filter.as_deref().unwrap_or("all"))
}

#[tauri::command]
pub fn pin_memory(state: State<'_, AppState>, memory_id: i64, pinned: bool) -> AppResult<()> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    active.conn.execute(
        "UPDATE character_memories SET is_pinned = ?1, memory_kind = ?2 WHERE id = ?3",
        params![if pinned { 1 } else { 0 }, if pinned { "pinned" } else { "episodic" }, memory_id],
    )?;
    Ok(())
}

#[tauri::command]
pub fn edit_memory(state: State<'_, AppState>, memory_id: i64, new_text: String) -> AppResult<()> {
    if new_text.trim().is_empty() {
        return Err(AppError::Validation("Memory text cannot be empty.".into()));
    }
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    active.conn.execute(
        "UPDATE character_memories SET memory_text = ?1 WHERE id = ?2",
        params![new_text.trim(), memory_id],
    )?;
    Ok(())
}

#[tauri::command]
pub fn delete_memory(state: State<'_, AppState>, memory_id: i64) -> AppResult<()> {
    let guard = state.active.lock().map_err(|_| AppError::Engine("Lock poisoned".into()))?;
    let active = guard.as_ref().ok_or(AppError::NoActiveStory)?;
    active.conn.execute("DELETE FROM character_memories WHERE id = ?1", params![memory_id])?;
    Ok(())
}
