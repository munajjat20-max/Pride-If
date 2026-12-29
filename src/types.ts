export interface ClockState {
  start_iso: string;
  current_iso: string;
  elapsed_minutes: number;
  game_day: number;
  weekday: string;
  is_weekend: boolean;
  hour: number;
  minute: number;
  slot_name: string;
  weather: string;
  display_label: string;
  short_time: string;
  date_header: string;
}

export interface StorySummary {
  id: string;
  title: string;
  description: string;
  genre: string;
  difficulty: string;
  current_beat_id: number;
  current_beat_title: string;
  npc_count: number;
  player_name: string;
  player_handle: string;
  player_tagline: string;
  is_blank_slate: boolean;
  clock: ClockState;
  unread_dms: number;
  unread_notifications: number;
  updated_at_real: number;
}

export interface CharacterDraft {
  name: string;
  handle: string;
  gender_type: string;
  description: string;
  behavior: string;
  starting_relation: string;
  routine_preset: string;
  secret_fact?: string | null;
}

export interface PlayerDraft {
  is_blank_slate: boolean;
  name: string;
  handle: string;
  gender_type: string;
  behavior: string;
  description: string;
  starting_followers: number;
}

export interface CreateStoryPayload {
  title: string;
  description: string;
  genre: string;
  start_iso: string;
  difficulty: string;
  auto_beats: boolean;
  characters: CharacterDraft[];
  player: PlayerDraft;
}

export interface RelationshipView {
  affinity: number;
  trust: number;
  tension: number;
  label: string;
  romance_state: string;
}

export interface CharacterView {
  id: string;
  is_player: boolean;
  is_blank_slate: boolean;
  name: string;
  handle: string;
  gender_type: string;
  description: string;
  behavior: string;
  inferred_profile?: string | null;
  is_verified: boolean;
  aura: number;
  humor: number;
  drama: number;
  followers: number;
  routine_preset: string;
  current_mood: string;
  current_location: string;
  availability: string;
  activity: string;
  next_change_time: string;
  relationship?: RelationshipView | null;
}

export interface PostReplyView {
  id: number;
  post_id: number;
  author_id: string;
  author_name: string;
  author_handle: string;
  author_verified: boolean;
  author_gender: string;
  content: string;
  game_day: number;
  game_time_label: string;
  created_at_min: number;
  likes_count: number;
}

export interface PostView {
  id: number;
  author_id: string;
  author_name: string;
  author_handle: string;
  author_verified: boolean;
  author_gender: string;
  content: string;
  mood?: string | null;
  topic_tag?: string | null;
  game_day: number;
  game_time_label: string;
  created_at_min: number;
  relative_label: string;
  likes_count: number;
  reposts_count: number;
  reply_count: number;
  is_bookmarked: boolean;
  is_player_liked: boolean;
  is_player_reposted: boolean;
  is_gossip_post: boolean;
  latest_reply?: PostReplyView | null;
  replies: PostReplyView[];
}

export interface DmThreadView {
  id: string;
  npc_id: string;
  npc_name: string;
  npc_handle: string;
  npc_verified: boolean;
  npc_gender: string;
  unread_count: number;
  last_message_min: number;
  last_time_label: string;
  last_preview: string;
  availability: string;
  activity: string;
  next_change_time: string;
  pending_reply_at_min?: number | null;
  relationship_label: string;
}

export interface DmMessageView {
  id: number;
  thread_id: string;
  sender_id: string;
  is_player: boolean;
  sender_name: string;
  content: string;
  delivery_state: string;
  game_day: number;
  game_time_label: string;
  date_header: string;
  short_time: string;
  created_at_min: number;
  memory_saved_label?: string | null;
  memory_saved_id?: number | null;
}

export interface NotificationView {
  id: number;
  kind: string;
  actor_names: string[];
  target_post_id?: number | null;
  preview_text: string;
  game_day: number;
  game_time_label: string;
  created_at_min: number;
  is_read: boolean;
}

export interface MemoryItemView {
  id: number;
  owner_char_id: string;
  subject_char_id?: string | null;
  game_day: number;
  game_time_label: string;
  created_at_min: number;
  last_recalled_min: number;
  location?: string | null;
  memory_kind: string;
  visibility: string;
  confidence: number;
  importance: number;
  emotional_salience: number;
  is_pinned: boolean;
  superseded_by_id?: number | null;
  source_type: string;
  memory_text: string;
  recall_score?: number | null;
}

export interface BeatPathView {
  id: number;
  beat_id: number;
  label: string;
  condition_hint: string;
  target_beat_id?: number | null;
  is_taken: boolean;
}

export interface BeatView {
  id: number;
  title: string;
  blurb: string;
  objective_text: string;
  progress_pct: number;
  status: string;
  cinematic_prompt?: string | null;
  alt_paths: BeatPathView[];
}

export interface RecapBullet {
  id: number;
  game_day: number;
  game_time_label: string;
  bullet_text: string;
}

export interface ScheduledEventView {
  id: number;
  title: string;
  description: string;
  location?: string | null;
  trigger_at_min: number;
  trigger_label: string;
  is_fired: boolean;
}

export interface ArcStateView {
  current_beat: BeatView;
  all_beats: BeatView[];
  recap: RecapBullet[];
  next_event?: ScheduledEventView | null;
  online_npc_count: number;
  hint_text: string;
  clock: ClockState;
}

export interface ScheduleSlotView {
  day_kind: string;
  start_label: string;
  end_label: string;
  activity: string;
  availability: string;
  location: string;
}

export interface ProfileView {
  character: CharacterView;
  recent_memories: MemoryItemView[];
  posts: PostView[];
  schedule: ScheduleSlotView[];
  difficulty: string;
  player_action_count: number;
}

export interface ActivityLogItem {
  id: number;
  game_day: number;
  game_time_label: string;
  event_type: string;
  visibility: string;
  summary: string;
}

export interface CheckpointView {
  id: string;
  label: string;
  game_day: number;
  game_time_label: string;
  is_auto: boolean;
  created_at_real: number;
}

export interface EngineSettings {
  mode: string;
  local_http_url: string;
  local_http_model: string;
  local_http_api_key: string;
  gguf_model_path: string;
  story_gguf_model_path?: string;
  residency_mode?: string;
  n_threads?: number;
  n_gpu_layers?: number;
  sd_model_path: string;
  sd_lora_path: string;
  n_ctx: number;
  temperature: number;
}

export interface ModelStatus {
  mode: string;
  badge_text: string;
  dot_color: string;
  detail: string;
  embedded_feature_enabled: boolean;
  image_feature_enabled: boolean;
  resident_engine: string;
  last_source: string;
  last_latency_ms?: number | null;
  last_error?: string | null;
  models_dir: string;
  gguf_exists: boolean;
  story_gguf_exists?: boolean;
  chat_loaded?: boolean;
  story_loaded?: boolean;
  active_model_count?: number;
  ai_ready?: boolean;
  sd_exists: boolean;
  sd_lora_exists: boolean;
}

export interface BenchmarkResult {
  ttftMs: number;
  prefillTps: number;
  decodeTps: number;
  rssMb: number;
  loadMs: number;
  nGpuLayers: number;
  sampleChars: number;
  error?: string | null;
}

export interface DiscoveredModelFile {
  name: string;
  path: string;
  kind: string;
  size_mb: number;
}

export interface ImageEngineStatus {
  enabled: boolean;
  sd_model_path: string;
  sd_model_exists: boolean;
  sd_lora_path: string;
  sd_lora_exists: boolean;
  note: string;
}

export interface DmSendResult {
  player_message: DmMessageView;
  npc_reply?: DmMessageView | null;
  clock: ClockState;
  npc_status_note?: string | null;
  engine_source: string;
  beat_advanced_to?: number | null;
}

export interface PostActionResult {
  post: PostView;
  engine_source: string;
  beat_advanced_to?: number | null;
}

export interface ReplyActionResult {
  player_reply: PostReplyView;
  npc_followup?: PostReplyView | null;
  engine_source: string;
  beat_advanced_to?: number | null;
}

export interface TimeAdvanceResult {
  clock: ClockState;
  delivered_pending_replies: number;
  fired_events: string[];
  consolidated_reflections: number;
  new_posts_generated: number;
  engine_source: string;
}

export interface PickedModelResult {
  path: string;
  name: string;
  sizeBytes: number;
}

export interface GeneratedCastMember {
  name: string;
  handle: string;
  gender_type: string;
  description: string;
  behavior: string;
  starting_relation: string;
  routine_preset: string;
  social_standing: string;
  secret_fact?: string | null;
}

export interface CastGenResponse {
  cast: GeneratedCastMember[];
  source: string;
  error?: string | null;
  latency_ms?: number | null;
}
export interface PlayerPersona {
  name: string;
  handle: string;
  gender_type: string;
  behavior: string;
  description: string;
  starting_followers: number;
}

export interface ActiveScenarioView {
  clock: ClockState;
  active_beat_title: string;
  active_beat_objective: string;
  active_event?: ScheduledEventView | null;
  upcoming_events: ScheduledEventView[];
  online_npc_count: number;
}

export interface ProposeEventResult {
  verdict: "accepted" | "adapted" | "pivoted" | string;
  director_note: string;
  final_title: string;
  final_description: string;
  pivoted_count: number;
  fired_now: boolean;
  engine_source: string;
}

export interface LivingCharacterDoc {
  name: string;
  content: string;
}

export interface LivingStoryDocs {
  mainstory_md: string;
  relationships_md: string;
  character_files: LivingCharacterDoc[];
}