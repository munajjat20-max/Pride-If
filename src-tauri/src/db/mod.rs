pub mod markdown_sync;
pub mod memory;
pub mod relationships;
pub mod sanitize;
pub mod schema;

use std::path::Path;

use rusqlite::Connection;

use crate::error::AppResult;

pub fn open_story_db(path: &Path) -> AppResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA busy_timeout = 5000;
        PRAGMA temp_store = MEMORY;
        PRAGMA cache_size = -8000;
        ",
    )?;
    conn.execute_batch(schema::SCHEMA_SQL)?;
    run_migrations(&conn);
    Ok(conn)
}

fn run_migrations(conn: &Connection) {
    // Safe idempotent column migrations for v1.0.0 databases
    let _ = conn.execute("ALTER TABLE beats ADD COLUMN cinematic_prompt TEXT", []);
}

pub fn checkpoint_vacuum_into(conn: &Connection, dest_path: &Path) -> AppResult<()> {
    if let Some(parent) = dest_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if dest_path.exists() {
        std::fs::remove_file(dest_path)?;
    }
    let path_str = dest_path.to_string_lossy().replace('\'', "''");
    conn.execute_batch(&format!("VACUUM INTO '{}';", path_str))?;
    Ok(())
}
