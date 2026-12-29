import { invoke } from "@tauri-apps/api/core";
import type {
  ActiveScenarioView,
  ActivityLogItem,
  ArcStateView,
  BeatView,
  BenchmarkResult,
  CharacterView,
  CheckpointView,
  CastGenResponse,
  ClockState,
  CreateStoryPayload,
  DiscoveredModelFile,
  DmMessageView,
  DmSendResult,
  DmThreadView,
  EngineSettings,
  ImageEngineStatus,
  LivingStoryDocs,
  MemoryItemView,
  ModelStatus,
  PickedModelResult,
  PlayerPersona,
  ProposeEventResult,
  NotificationView,
  PostActionResult,
  PostView,
  ProfileView,
  ReplyActionResult,
  StorySummary,
  TimeAdvanceResult,
} from "./types";

export const api = {
  listStories: () => invoke<StorySummary[]>("list_stories"),
  createStory: (payload: CreateStoryPayload) => invoke<StorySummary>("create_story", { payload }),
  loadStory: (storyId: string) => invoke<StorySummary>("load_story", { storyId }),
  deleteStory: (storyId: string) => invoke<void>("delete_story", { storyId }),
  seedStarterPack: (packId: string) => invoke<StorySummary>("seed_starter_pack", { packId }),
  generateStoryCast: (
    title: string,
    description: string,
    genre: string,
    count: number,
    avoidNames?: string[]
  ) =>
    invoke<CastGenResponse>("generate_story_cast", {
      title,
      description,
      genre,
      count,
      avoidNames,
    }),

  getFeed: (limit = 40) => invoke<PostView[]>("get_feed", { limit }),
  createPost: (content: string, topicTag?: string) =>
    invoke<PostActionResult>("create_post", { content, topicTag }),
  replyPost: (postId: number, content: string) =>
    invoke<ReplyActionResult>("reply_post", { postId, content }),
  toggleLike: (postId: number) => invoke<boolean>("toggle_like", { postId }),
  toggleRepost: (postId: number) => invoke<boolean>("toggle_repost", { postId }),
  toggleBookmark: (postId: number) => invoke<boolean>("toggle_bookmark", { postId }),

  listDmThreads: (search?: string) => invoke<DmThreadView[]>("list_dm_threads", { search }),
  startDmThread: (npcId: string) => invoke<string>("start_dm_thread", { npcId }),
  getDmMessages: (threadId: string) => invoke<DmMessageView[]>("get_dm_messages", { threadId }),
  sendDm: (threadId: string, content: string) =>
    invoke<DmSendResult>("send_dm", { threadId, content }),

  listNotifications: (filter = "all") =>
    invoke<NotificationView[]>("list_notifications", { filter }),
  markNotificationsRead: () => invoke<void>("mark_notifications_read"),
  triggerEvent: (customPrompt?: string) =>
    invoke<PostActionResult>("trigger_event", { customPrompt }),

  getClock: () => invoke<ClockState>("get_clock"),
  advanceTime: (minutes: number, mode?: string) =>
    invoke<TimeAdvanceResult>("advance_time", { minutes, mode }),
  sleepToMorning: () => invoke<TimeAdvanceResult>("sleep_to_morning"),

  listCharacters: () => invoke<CharacterView[]>("list_characters"),
  getProfile: (charId?: string) => invoke<ProfileView>("get_profile", { charId }),
  updateProfile: (charId: string, name: string, description: string, behavior: string) =>
    invoke<CharacterView>("update_profile", { payload: { char_id: charId, name, description, behavior } }),
  setDifficulty: (difficulty: string) => invoke<string>("set_difficulty", { difficulty }),
  getArcState: () => invoke<ArcStateView>("get_arc_state"),
  getAllBeats: () => invoke<BeatView[]>("get_all_beats"),
  getActivityLog: () => invoke<ActivityLogItem[]>("get_activity_log"),
  getLivingStoryDocs: () => invoke<LivingStoryDocs>("get_living_story_docs"),

  inspectMemory: (charId: string, filter = "all") =>
    invoke<MemoryItemView[]>("inspect_character_memory", { charId, filter }),
  pinMemory: (memoryId: number, pinned: boolean) =>
    invoke<void>("pin_memory", { memoryId, pinned }),
  editMemory: (memoryId: number, newText: string) =>
    invoke<void>("edit_memory", { memoryId, newText }),
  deleteMemory: (memoryId: number) => invoke<void>("delete_memory", { memoryId }),

  listCheckpoints: () => invoke<CheckpointView[]>("list_checkpoints"),
  createCheckpoint: (label?: string, isAuto = false) =>
    invoke<CheckpointView>("create_checkpoint", { label, isAuto }),
  restoreCheckpoint: (checkpointId: string) =>
    invoke<StorySummary>("restore_checkpoint", { checkpointId }),
  undoLastTurn: () => invoke<string>("undo_last_turn"),

  exportStatuspackBase64: () => invoke<string>("export_statuspack_base64"),
  importStatuspackBase64: (zipBase64: string) =>
    invoke<StorySummary>("import_statuspack_base64", { zipBase64 }),

  getEngineSettings: () => invoke<EngineSettings>("get_engine_settings"),
  saveEngineSettings: (settings: EngineSettings) =>
    invoke<ModelStatus>("save_engine_settings", { settings }),
  getModelStatus: () => invoke<ModelStatus>("get_model_status"),
  testLocalHttp: () => invoke<string>("test_local_http"),
  fetchLocalHttpModels: () => invoke<string[]>("fetch_local_http_models"),
  scanLocalModels: (customDir?: string) =>
    invoke<DiscoveredModelFile[]>("scan_local_models", { customDir }),
  getImageEngineStatus: () => invoke<ImageEngineStatus>("get_image_engine_status"),
  pickGgufModel: () => invoke<PickedModelResult>("pick_gguf_model"),
  loadEmbeddedGguf: () => invoke<ModelStatus>("load_embedded_gguf"),
  unloadEmbeddedGguf: () => invoke<ModelStatus>("unload_embedded_gguf"),
  pickStoryGgufModel: () => invoke<PickedModelResult>("pick_story_gguf_model"),
  loadStoryGguf: () => invoke<ModelStatus>("load_story_gguf"),
  unloadStoryGguf: () => invoke<ModelStatus>("unload_story_gguf"),
  runModelBenchmark: (slot = 0) => invoke<BenchmarkResult>("run_model_benchmark", { slot }),
  cancelModelGeneration: () => invoke<void>("cancel_model_generation"),
  getPlayerPersona: () => invoke<PlayerPersona>("get_player_persona"),
  savePlayerPersona: (persona: PlayerPersona) => invoke<PlayerPersona>("save_player_persona", { persona }),
  getActiveScenario: () => invoke<ActiveScenarioView>("get_active_scenario"),
  proposeUserEvent: (title: string, description: string, when: string, location?: string) => invoke<ProposeEventResult>("propose_user_event", { title, description, when, location }),
};

export function formatCount(n: number): string {
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
  return String(n);
}

export function renderTextWithMentions(text: string): Array<{ text: string; mention: boolean }> {
  const parts = text.split(/(@[A-Za-z0-9_]+)/g);
  return parts.map((p) => ({ text: p, mention: p.startsWith("@") && p.length > 1 }));
}

export function formatEngineLabel(src: string): string {
  switch (src) {
    case "local_http":
      return "HTTP LLM";
    case "embedded_gguf":
      return "GGUF";
    case "embedded_gguf_fallback":
      return "GGUF Fallback";
    case "http_fallback":
      return "Fallback → Sim";
    case "scheduled":
      return "Scheduled";
    default:
      return "Offline Sim";
  }
}
