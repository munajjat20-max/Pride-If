use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClockState {
    pub start_iso: String,
    pub current_iso: String,
    pub elapsed_minutes: i64,
    pub game_day: i64,
    pub weekday: String,
    pub is_weekend: bool,
    pub hour: u32,
    pub minute: u32,
    pub slot_name: String,
    pub weather: String,
    pub display_label: String,
    pub short_time: String,
    pub date_header: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorySummary {
    pub id: String,
    pub title: String,
    pub description: String,
    pub genre: String,
    pub difficulty: String,
    pub current_beat_id: i64,
    pub current_beat_title: String,
    pub npc_count: i64,
    pub player_name: String,
    pub player_handle: String,
    pub player_tagline: String,
    pub is_blank_slate: bool,
    pub clock: ClockState,
    pub unread_dms: i64,
    pub unread_notifications: i64,
    pub updated_at_real: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterDraft {
    pub name: String,
    pub handle: String,
    pub gender_type: String,
    pub description: String,
    pub behavior: String,
    pub starting_relation: String,
    pub routine_preset: String,
    pub secret_fact: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerDraft {
    pub is_blank_slate: bool,
    pub name: String,
    pub handle: String,
    pub gender_type: String,
    pub behavior: String,
    pub description: String,
    pub starting_followers: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateStoryPayload {
    pub title: String,
    pub description: String,
    pub genre: String,
    pub start_iso: String,
    pub difficulty: String,
    pub auto_beats: bool,
    pub characters: Vec<CharacterDraft>,
    pub player: PlayerDraft,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterView {
    pub id: String,
    pub is_player: bool,
    pub is_blank_slate: bool,
    pub name: String,
    pub handle: String,
    pub gender_type: String,
    pub description: String,
    pub behavior: String,
    pub inferred_profile: Option<String>,
    pub is_verified: bool,
    pub aura: f64,
    pub humor: f64,
    pub drama: f64,
    pub followers: i64,
    pub routine_preset: String,
    pub current_mood: String,
    pub current_location: String,
    pub availability: String,
    pub activity: String,
    pub next_change_time: String,
    pub relationship: Option<RelationshipView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationshipView {
    pub affinity: i64,
    pub trust: i64,
    pub tension: i64,
    pub label: String,
    pub romance_state: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostReplyView {
    pub id: i64,
    pub post_id: i64,
    pub author_id: String,
    pub author_name: String,
    pub author_handle: String,
    pub author_verified: bool,
    pub author_gender: String,
    pub content: String,
    pub game_day: i64,
    pub game_time_label: String,
    pub created_at_min: i64,
    pub likes_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostView {
    pub id: i64,
    pub author_id: String,
    pub author_name: String,
    pub author_handle: String,
    pub author_verified: bool,
    pub author_gender: String,
    pub content: String,
    pub mood: Option<String>,
    pub topic_tag: Option<String>,
    pub game_day: i64,
    pub game_time_label: String,
    pub created_at_min: i64,
    pub relative_label: String,
    pub likes_count: i64,
    pub reposts_count: i64,
    pub reply_count: i64,
    pub is_bookmarked: bool,
    pub is_player_liked: bool,
    pub is_player_reposted: bool,
    pub is_gossip_post: bool,
    pub latest_reply: Option<PostReplyView>,
    pub replies: Vec<PostReplyView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DmThreadView {
    pub id: String,
    pub npc_id: String,
    pub npc_name: String,
    pub npc_handle: String,
    pub npc_verified: bool,
    pub npc_gender: String,
    pub unread_count: i64,
    pub last_message_min: i64,
    pub last_time_label: String,
    pub last_preview: String,
    pub availability: String,
    pub activity: String,
    pub next_change_time: String,
    pub pending_reply_at_min: Option<i64>,
    pub relationship_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DmMessageView {
    pub id: i64,
    pub thread_id: String,
    pub sender_id: String,
    pub is_player: bool,
    pub sender_name: String,
    pub content: String,
    pub delivery_state: String,
    pub game_day: i64,
    pub game_time_label: String,
    pub date_header: String,
    pub short_time: String,
    pub created_at_min: i64,
    pub memory_saved_label: Option<String>,
    pub memory_saved_id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationView {
    pub id: i64,
    pub kind: String,
    pub actor_names: Vec<String>,
    pub target_post_id: Option<i64>,
    pub preview_text: String,
    pub game_day: i64,
    pub game_time_label: String,
    pub created_at_min: i64,
    pub is_read: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryItemView {
    pub id: i64,
    pub owner_char_id: String,
    pub subject_char_id: Option<String>,
    pub game_day: i64,
    pub game_time_label: String,
    pub created_at_min: i64,
    pub last_recalled_min: i64,
    pub location: Option<String>,
    pub memory_kind: String,
    pub visibility: String,
    pub confidence: f64,
    pub importance: i64,
    pub emotional_salience: f64,
    pub is_pinned: bool,
    pub superseded_by_id: Option<i64>,
    pub source_type: String,
    pub memory_text: String,
    pub recall_score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeatPathView {
    pub id: i64,
    pub beat_id: i64,
    pub label: String,
    pub condition_hint: String,
    pub target_beat_id: Option<i64>,
    pub is_taken: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeatView {
    pub id: i64,
    pub title: String,
    pub blurb: String,
    pub objective_text: String,
    pub progress_pct: i64,
    pub status: String,
    pub cinematic_prompt: Option<String>,
    pub alt_paths: Vec<BeatPathView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecapBullet {
    pub id: i64,
    pub game_day: i64,
    pub game_time_label: String,
    pub bullet_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledEventView {
    pub id: i64,
    pub title: String,
    pub description: String,
    pub location: Option<String>,
    pub trigger_at_min: i64,
    pub trigger_label: String,
    pub is_fired: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArcStateView {
    pub current_beat: BeatView,
    pub all_beats: Vec<BeatView>,
    pub recap: Vec<RecapBullet>,
    pub next_event: Option<ScheduledEventView>,
    pub online_npc_count: i64,
    pub hint_text: String,
    pub clock: ClockState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileView {
    pub character: CharacterView,
    pub recent_memories: Vec<MemoryItemView>,
    pub posts: Vec<PostView>,
    pub schedule: Vec<ScheduleSlotView>,
    pub difficulty: String,
    pub player_action_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleSlotView {
    pub day_kind: String,
    pub start_label: String,
    pub end_label: String,
    pub activity: String,
    pub availability: String,
    pub location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActivityLogItem {
    pub id: i64,
    pub game_day: i64,
    pub game_time_label: String,
    pub event_type: String,
    pub visibility: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CheckpointView {
    pub id: String,
    pub label: String,
    pub game_day: i64,
    pub game_time_label: String,
    pub is_auto: bool,
    pub created_at_real: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EngineSettings {
    pub mode: String, // "offline_sim" | "local_http" | "embedded_gguf"
    pub local_http_url: String,
    pub local_http_model: String,
    pub local_http_api_key: String,
    pub gguf_model_path: String,
    #[serde(default)]
    pub story_gguf_model_path: String,
    #[serde(default = "default_residency_mode")]
    pub residency_mode: String, // "memory_saving" | "fast_switching"
    #[serde(default = "default_n_threads")]
    pub n_threads: u32,
    #[serde(default)]
    pub n_gpu_layers: u32,
    pub sd_model_path: String,
    pub sd_lora_path: String,
    pub n_ctx: u32,
    pub temperature: f32,
}

fn default_residency_mode() -> String {
    "memory_saving".to_string()
}

fn default_n_threads() -> u32 {
    4
}

impl Default for EngineSettings {
    fn default() -> Self {
        Self {
            mode: "embedded_gguf".to_string(),
            local_http_url: "http://127.0.0.1:8080/v1/chat/completions".to_string(),
            local_http_model: "Qwen3-1.7B-abliterated".to_string(),
            local_http_api_key: String::new(),
            gguf_model_path: String::new(),
            story_gguf_model_path: String::new(),
            residency_mode: "memory_saving".to_string(),
            n_threads: 4,
            n_gpu_layers: 0,
            sd_model_path: String::new(),
            sd_lora_path: String::new(),
            n_ctx: 4096,
            temperature: 0.72,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelStatus {
    pub mode: String,
    pub badge_text: String,
    pub dot_color: String, // "green" | "amber" | "purple"
    pub detail: String,
    pub embedded_feature_enabled: bool,
    pub image_feature_enabled: bool,
    pub resident_engine: String,
    pub last_source: String,
    pub last_latency_ms: Option<u64>,
    pub last_error: Option<String>,
    pub models_dir: String,
    pub gguf_exists: bool,
    #[serde(default)]
    pub story_gguf_exists: bool,
    #[serde(default)]
    pub chat_loaded: bool,
    #[serde(default)]
    pub story_loaded: bool,
    #[serde(default)]
    pub active_model_count: u8, // 0, 1, or 2
    #[serde(default)]
    pub ai_ready: bool,
    pub sd_exists: bool,
    pub sd_lora_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredModelFile {
    pub name: String,
    pub path: String,
    pub kind: String, // "gguf" | "sd_model" | "lora"
    pub size_mb: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProfilePayload {
    pub char_id: String,
    pub name: String,
    pub description: String,
    pub behavior: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DmSendResult {
    pub player_message: DmMessageView,
    pub npc_reply: Option<DmMessageView>,
    pub clock: ClockState,
    pub npc_status_note: Option<String>,
    pub engine_source: String,
    pub beat_advanced_to: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PostActionResult {
    pub post: PostView,
    pub engine_source: String,
    pub beat_advanced_to: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplyActionResult {
    pub player_reply: PostReplyView,
    pub npc_followup: Option<PostReplyView>,
    pub engine_source: String,
    pub beat_advanced_to: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeAdvanceResult {
    pub clock: ClockState,
    pub delivered_pending_replies: i64,
    pub fired_events: Vec<String>,
    pub consolidated_reflections: i64,
    pub new_posts_generated: i64,
    pub engine_source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageEngineStatus {
    pub enabled: bool,
    pub sd_model_path: String,
    pub sd_model_exists: bool,
    pub sd_lora_path: String,
    pub sd_lora_exists: bool,
    pub note: String,
}
