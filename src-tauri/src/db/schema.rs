pub const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS story_meta (
    id                      TEXT PRIMARY KEY,
    title                   TEXT NOT NULL,
    description             TEXT NOT NULL,
    genre                   TEXT NOT NULL DEFAULT 'Drama',
    difficulty              TEXT NOT NULL DEFAULT 'Standard',
    start_iso               TEXT NOT NULL,
    elapsed_minutes         INTEGER NOT NULL DEFAULT 0,
    current_beat_id         INTEGER NOT NULL DEFAULT 1,
    weather                 TEXT NOT NULL DEFAULT 'Clear',
    player_action_count     INTEGER NOT NULL DEFAULT 0,
    last_consolidation_day  INTEGER NOT NULL DEFAULT 0,
    created_at_real         INTEGER NOT NULL,
    updated_at_real         INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS characters (
    id                      TEXT PRIMARY KEY,
    is_player               INTEGER NOT NULL DEFAULT 0,
    is_blank_slate          INTEGER NOT NULL DEFAULT 0,
    name                    TEXT NOT NULL,
    handle                  TEXT NOT NULL UNIQUE COLLATE NOCASE,
    gender_type             TEXT NOT NULL,
    description             TEXT NOT NULL DEFAULT '',
    behavior                TEXT NOT NULL DEFAULT '',
    secret_fact             TEXT,
    inferred_profile        TEXT,
    is_verified             INTEGER NOT NULL DEFAULT 1,
    aura                    REAL NOT NULL DEFAULT 12.0,
    humor                   REAL NOT NULL DEFAULT 10.0,
    drama                   REAL NOT NULL DEFAULT 10.0,
    followers               INTEGER NOT NULL DEFAULT 120,
    routine_preset          TEXT NOT NULL DEFAULT 'Student',
    current_mood            TEXT NOT NULL DEFAULT 'neutral',
    current_location        TEXT NOT NULL DEFAULT 'Campus',
    last_posted_min         INTEGER NOT NULL DEFAULT -999,
    last_dmed_min           INTEGER NOT NULL DEFAULT -999
);

CREATE TABLE IF NOT EXISTS npc_schedules (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    character_id            TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    day_kind                TEXT NOT NULL,
    start_minute_of_day     INTEGER NOT NULL,
    end_minute_of_day       INTEGER NOT NULL,
    activity                TEXT NOT NULL,
    availability            TEXT NOT NULL,
    location                TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS relationships (
    char_a_id               TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    char_b_id               TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    affinity                INTEGER NOT NULL DEFAULT 0,
    trust                   INTEGER NOT NULL DEFAULT 0,
    tension                 INTEGER NOT NULL DEFAULT 0,
    label                   TEXT NOT NULL DEFAULT 'Acquaintance',
    romance_state           TEXT NOT NULL DEFAULT 'none',
    last_interaction_min    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (char_a_id, char_b_id)
);

CREATE TABLE IF NOT EXISTS character_knowledge_flags (
    owner_char_id           TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    fact_key                TEXT NOT NULL,
    fact_value              TEXT NOT NULL,
    confidence              REAL NOT NULL DEFAULT 1.0,
    learned_at_min          INTEGER NOT NULL,
    PRIMARY KEY (owner_char_id, fact_key)
);

CREATE TABLE IF NOT EXISTS character_memories (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    owner_char_id           TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    subject_char_id         TEXT REFERENCES characters(id) ON DELETE SET NULL,
    game_day                INTEGER NOT NULL,
    game_iso_stamp          TEXT NOT NULL,
    game_time_label         TEXT NOT NULL,
    created_at_min          INTEGER NOT NULL,
    last_recalled_min       INTEGER NOT NULL,
    location                TEXT,
    memory_kind             TEXT NOT NULL,
    visibility              TEXT NOT NULL,
    confidence              REAL NOT NULL DEFAULT 1.0,
    importance              INTEGER NOT NULL,
    emotional_salience      REAL NOT NULL DEFAULT 0.3,
    is_pinned               INTEGER NOT NULL DEFAULT 0,
    superseded_by_id        INTEGER REFERENCES character_memories(id),
    source_event_id         INTEGER,
    source_type             TEXT NOT NULL,
    memory_text             TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_mem_owner_active
    ON character_memories(owner_char_id, superseded_by_id, created_at_min DESC);
CREATE INDEX IF NOT EXISTS idx_mem_owner_imp
    ON character_memories(owner_char_id, superseded_by_id, importance DESC);

CREATE VIRTUAL TABLE IF NOT EXISTS character_memories_fts USING fts5(
    memory_text,
    content='character_memories',
    content_rowid='id',
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS mem_ai AFTER INSERT ON character_memories BEGIN
    INSERT INTO character_memories_fts(rowid, memory_text) VALUES (new.id, new.memory_text);
END;

CREATE TRIGGER IF NOT EXISTS mem_ad AFTER DELETE ON character_memories BEGIN
    INSERT INTO character_memories_fts(character_memories_fts, rowid, memory_text)
    VALUES ('delete', old.id, old.memory_text);
END;

CREATE TRIGGER IF NOT EXISTS mem_au AFTER UPDATE OF memory_text ON character_memories BEGIN
    INSERT INTO character_memories_fts(character_memories_fts, rowid, memory_text)
    VALUES ('delete', old.id, old.memory_text);
    INSERT INTO character_memories_fts(rowid, memory_text) VALUES (new.id, new.memory_text);
END;

CREATE TABLE IF NOT EXISTS posts (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    author_id               TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    content                 TEXT NOT NULL,
    mood                    TEXT,
    topic_tag               TEXT,
    target_char_id          TEXT REFERENCES characters(id) ON DELETE SET NULL,
    game_day                INTEGER NOT NULL,
    game_time_label         TEXT NOT NULL,
    created_at_min          INTEGER NOT NULL,
    likes_count             INTEGER NOT NULL DEFAULT 0,
    reposts_count           INTEGER NOT NULL DEFAULT 0,
    is_bookmarked           INTEGER NOT NULL DEFAULT 0,
    is_player_liked         INTEGER NOT NULL DEFAULT 0,
    is_player_reposted      INTEGER NOT NULL DEFAULT 0,
    is_gossip_post          INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS post_replies (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    post_id                 INTEGER NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    author_id               TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    content                 TEXT NOT NULL,
    game_day                INTEGER NOT NULL,
    game_time_label         TEXT NOT NULL,
    created_at_min          INTEGER NOT NULL,
    likes_count             INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS dm_threads (
    id                      TEXT PRIMARY KEY,
    npc_id                  TEXT NOT NULL UNIQUE REFERENCES characters(id) ON DELETE CASCADE,
    unread_count            INTEGER NOT NULL DEFAULT 0,
    last_message_min        INTEGER NOT NULL DEFAULT 0,
    last_preview            TEXT NOT NULL DEFAULT '',
    pending_reply_at_min    INTEGER
);

CREATE TABLE IF NOT EXISTS dm_messages (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    thread_id               TEXT NOT NULL REFERENCES dm_threads(id) ON DELETE CASCADE,
    sender_id               TEXT NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    content                 TEXT NOT NULL,
    delivery_state          TEXT NOT NULL DEFAULT 'read',
    game_day                INTEGER NOT NULL,
    game_time_label         TEXT NOT NULL,
    created_at_min          INTEGER NOT NULL,
    memory_saved_label      TEXT,
    memory_saved_id         INTEGER
);

CREATE TABLE IF NOT EXISTS notifications (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    kind                    TEXT NOT NULL,
    actor_names_json        TEXT NOT NULL,
    target_post_id          INTEGER REFERENCES posts(id) ON DELETE CASCADE,
    preview_text            TEXT NOT NULL,
    game_day                INTEGER NOT NULL,
    game_time_label         TEXT NOT NULL,
    created_at_min          INTEGER NOT NULL,
    is_read                 INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS beats (
    id                      INTEGER PRIMARY KEY,
    title                   TEXT NOT NULL,
    blurb                   TEXT NOT NULL,
    objective_text          TEXT NOT NULL,
    progress_pct            INTEGER NOT NULL DEFAULT 0,
    status                  TEXT NOT NULL DEFAULT 'locked',
    cinematic_prompt        TEXT,
    unlocked_at_min         INTEGER
);

CREATE TABLE IF NOT EXISTS beat_paths (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    beat_id                 INTEGER NOT NULL REFERENCES beats(id) ON DELETE CASCADE,
    label                   TEXT NOT NULL,
    condition_hint          TEXT NOT NULL,
    target_beat_id          INTEGER,
    is_taken                INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS scheduled_events (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    title                   TEXT NOT NULL,
    description             TEXT NOT NULL,
    location                TEXT,
    trigger_at_min          INTEGER NOT NULL,
    participants_json       TEXT NOT NULL,
    is_fired                INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS raw_event_vault (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    game_day                INTEGER NOT NULL,
    game_time_label         TEXT NOT NULL,
    created_at_min          INTEGER NOT NULL,
    event_type              TEXT NOT NULL,
    actor_id                TEXT,
    visibility              TEXT NOT NULL,
    location                TEXT,
    payload_json            TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS story_recap (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    beat_id                 INTEGER,
    game_day                INTEGER NOT NULL,
    game_time_label         TEXT NOT NULL,
    created_at_min          INTEGER NOT NULL,
    bullet_text             TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS checkpoints (
    id                      TEXT PRIMARY KEY,
    label                   TEXT NOT NULL,
    game_day                INTEGER NOT NULL,
    game_time_label         TEXT NOT NULL,
    snapshot_path           TEXT NOT NULL,
    is_auto                 INTEGER NOT NULL DEFAULT 1,
    created_at_real         INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS assets (
    id                      TEXT PRIMARY KEY,
    kind                    TEXT NOT NULL,
    file_path               TEXT NOT NULL,
    prompt_used             TEXT NOT NULL,
    seed                    INTEGER NOT NULL DEFAULT 0,
    created_at_real         INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS pending_jobs (
    id                      TEXT PRIMARY KEY,
    job_kind                TEXT NOT NULL,
    payload_json            TEXT NOT NULL,
    status                  TEXT NOT NULL DEFAULT 'pending',
    retries                 INTEGER NOT NULL DEFAULT 0,
    created_at_real         INTEGER NOT NULL
);
"#;
