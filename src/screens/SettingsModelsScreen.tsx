import { useEffect, useMemo, useState } from "react";
import {
  ArrowLeft,
  ChevronDown,
  ChevronRight,
  Copy,
  Download,
  Eye,
  EyeOff,
  FileText,
  FolderOpen,
  FolderSearch,
  Gauge,
  History,
  Image as ImageIcon,
  Network,
  Play,
  RefreshCw,
  Square,
  Trash2,
  Users,
  X,
} from "lucide-react";
import { api, formatEngineLabel } from "../api";
import type {
  BenchmarkResult,
  DiscoveredModelFile,
  EngineSettings,
  LivingStoryDocs,
  ModelStatus,
  StorySummary,
} from "../types";

type TabId = "models" | "tuning" | "story";

const ENDPOINT_PRESETS = [
  { label: "PocketPal :8080", url: "http://127.0.0.1:8080/v1/chat/completions" },
  { label: "LM Studio :1234", url: "http://127.0.0.1:1234/v1/chat/completions" },
  { label: "Ollama :11434", url: "http://127.0.0.1:11434/v1/chat/completions" },
];

const CTX_OPTIONS = [1024, 2048, 4096, 8192];

function basename(path?: string | null): string {
  if (!path || !path.trim()) return "Not selected";
  const parts = path.split(/[/\\]/);
  return parts[parts.length - 1] || path;
}

export function SettingsModelsScreen({
  activeStory,
  onBack,
  onStatusChanged,
  onStoryDeleted,
}: {
  activeStory: StorySummary | null;
  onBack: () => void;
  onStatusChanged: (s: ModelStatus) => void;
  onStoryDeleted: () => Promise<void>;
}) {
  const [activeTab, setActiveTab] = useState<TabId>("models");
  const [settings, setSettings] = useState<EngineSettings | null>(null);
  const [savedSnapshot, setSavedSnapshot] = useState<string>("");
  const [status, setStatus] = useState<ModelStatus | null>(null);
  const [httpModels, setHttpModels] = useState<string[]>([]);
  const [scanned, setScanned] = useState<DiscoveredModelFile[]>([]);
  const [scanDir, setScanDir] = useState("");
  const [showApiKey, setShowApiKey] = useState(false);
  const [showImageAddon, setShowImageAddon] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [bench, setBench] = useState<BenchmarkResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);

  // Story tab markdown viewer state
  const [storyDocs, setStoryDocs] = useState<LivingStoryDocs | null>(null);
  const [viewerDoc, setViewerDoc] = useState<{ title: string; content: string } | null>(null);

  const load = async () => {
    const [s, st] = await Promise.all([api.getEngineSettings(), api.getModelStatus()]);
    setSettings(s);
    setSavedSnapshot(JSON.stringify(s));
    setStatus(st);
    onStatusChanged(st);
  };

  useEffect(() => {
    load().catch(() => {});
  }, []);

  useEffect(() => {
    if (activeTab === "story" && activeStory) {
      api
        .getLivingStoryDocs()
        .then(setStoryDocs)
        .catch(() => setStoryDocs(null));
    }
  }, [activeTab, activeStory]);

  const isDirty = useMemo(() => {
    if (!settings) return false;
    return JSON.stringify(settings) !== savedSnapshot;
  }, [settings, savedSnapshot]);

  if (!settings) {
    return (
      <div className="flex h-full items-center justify-center bg-[#0C0F14] text-xs text-[#8D98A8]">
        Loading settings...
      </div>
    );
  }

  const persistSettings = async (next: EngineSettings) => {
    const st = await api.saveEngineSettings(next);
    setSettings(next);
    setSavedSnapshot(JSON.stringify(next));
    setStatus(st);
    onStatusChanged(st);
    return st;
  };

  const save = async () => {
    setBusy(true);
    try {
      const st = await persistSettings(settings);
      setFeedback(`Saved — ${st.detail}`);
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const testHttp = async () => {
    setBusy(true);
    setFeedback("Testing local HTTP endpoint...");
    try {
      await persistSettings(settings);
      const msg = await api.testLocalHttp();
      const refreshed = await api.getModelStatus();
      setStatus(refreshed);
      onStatusChanged(refreshed);
      setFeedback(msg);
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const fetchModels = async () => {
    setBusy(true);
    setFeedback("Fetching /v1/models...");
    try {
      await persistSettings(settings);
      const list = await api.fetchLocalHttpModels();
      setHttpModels(list);
      setFeedback(
        list.length > 0
          ? `Found ${list.length} model(s). Tap one to select.`
          : "Server responded with an empty model list."
      );
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const pickGgufSaf = async () => {
    setBusy(true);
    setFeedback("Opening file picker...");
    try {
      const picked = await api.pickGgufModel();
      const next = { ...settings, mode: "embedded_gguf", gguf_model_path: picked.path };
      await persistSettings(next);
      const mb = (picked.sizeBytes / (1024 * 1024)).toFixed(1);
      setFeedback(`Imported ${picked.name} (${mb} MB).`);
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const loadNativeGguf = async () => {
    setBusy(true);
    setFeedback("Loading Chat Model...");
    try {
      await persistSettings(settings);
      const st = await api.loadEmbeddedGguf();
      setStatus(st);
      onStatusChanged(st);
      setFeedback(`Model loaded (${st.resident_engine}).`);
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const unloadNativeGguf = async () => {
    setBusy(true);
    setFeedback("Unloading Chat Model...");
    try {
      const st = await api.unloadEmbeddedGguf();
      setStatus(st);
      onStatusChanged(st);
      setFeedback("Chat Model unloaded.");
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const pickStoryGgufSaf = async () => {
    setBusy(true);
    setFeedback("Opening file picker for Story Model...");
    try {
      const picked = await api.pickStoryGgufModel();
      const next = { ...settings, mode: "embedded_gguf", story_gguf_model_path: picked.path };
      await persistSettings(next);
      const mb = (picked.sizeBytes / (1024 * 1024)).toFixed(1);
      setFeedback(`Imported Story Model ${picked.name} (${mb} MB).`);
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const loadStoryNativeGguf = async () => {
    setBusy(true);
    setFeedback("Loading Story Model...");
    try {
      await persistSettings(settings);
      const st = await api.loadStoryGguf();
      setStatus(st);
      onStatusChanged(st);
      setFeedback("Story Model loaded into Slot 1.");
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const unloadStoryNativeGguf = async () => {
    setBusy(true);
    setFeedback("Unloading Story Model...");
    try {
      const st = await api.unloadStoryGguf();
      setStatus(st);
      onStatusChanged(st);
      setFeedback("Story Model unloaded.");
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const runBench = async () => {
    setBusy(true);
    setBench(null);
    setFeedback("Running 64-token benchmark...");
    try {
      const res = await api.runModelBenchmark(0);
      setBench(res);
      setFeedback(
        res.error
          ? res.error
          : `Bench: ${res.decodeTps.toFixed(1)} tok/s decode · ${res.prefillTps.toFixed(1)} tok/s prefill · TTFT ${res.ttftMs.toFixed(0)} ms · RSS ${res.rssMb.toFixed(0)} MB`
      );
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const scanDisk = async () => {
    setBusy(true);
    setFeedback("Scanning model directories...");
    try {
      const files = await api.scanLocalModels(scanDir.trim() || undefined);
      setScanned(files);
      setFeedback(
        files.length > 0
          ? `Found ${files.length} model file(s).`
          : "No model files found in standard folders."
      );
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const assignScanned = (f: DiscoveredModelFile) => {
    if (f.kind === "gguf") {
      setSettings({ ...settings, gguf_model_path: f.path });
      setFeedback(`Assigned GGUF: ${f.name}`);
    } else if (f.kind === "lora") {
      setSettings({ ...settings, sd_lora_path: f.path });
      setFeedback(`Assigned LCM-LoRA: ${f.name}`);
    } else {
      setSettings({ ...settings, sd_model_path: f.path });
      setFeedback(`Assigned SD checkpoint: ${f.name}`);
    }
  };

  const copyText = (val: string, label: string) => {
    if (!val) return;
    navigator.clipboard?.writeText(val).catch(() => {});
    setFeedback(`Copied ${label} path.`);
  };

  const handleExport = async () => {
    try {
      const b64 = await api.exportStatuspackBase64();
      const raw = atob(b64);
      const bytes = new Uint8Array(raw.length);
      for (let i = 0; i < raw.length; i++) bytes[i] = raw.charCodeAt(i);
      const blob = new Blob([bytes], { type: "application/zip" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${(activeStory?.title || "story").replace(/\s+/g, "_")}.statuspack`;
      a.click();
      URL.revokeObjectURL(url);
      setFeedback("Exported .statuspack archive.");
    } catch (e) {
      setFeedback(String(e));
    }
  };

  const handleDelete = async () => {
    if (!activeStory) return;
    setBusy(true);
    try {
      await api.deleteStory(activeStory.id);
      setConfirmDelete(false);
      await onStoryDeleted();
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const ggufExists = Boolean(status?.gguf_exists);
  const sdExists = Boolean(status?.sd_exists);
  const loraExists = Boolean(status?.sd_lora_exists);

  return (
    <div className="flex h-full flex-col bg-[#0C0F14] text-[#F1F5F9]">
      {/* Persistent Header */}
      <header
        className="flex shrink-0 items-center justify-between border-b border-[#202632] px-4 pb-3"
        style={{ paddingTop: "calc(12px + var(--safe-top))" }}
      >
        <div className="flex items-center gap-3">
          <button
            onClick={onBack}
            className="rounded-full p-1 text-[#F1F5F9] active:bg-[#1E233A]"
            aria-label="Back"
          >
            <ArrowLeft className="h-5 w-5" />
          </button>
          <h1 className="text-[17px] font-semibold tracking-tight text-[#F1F5F9]">
            Models &amp; Settings
          </h1>
        </div>
        <button
          disabled={busy}
          onClick={scanDisk}
          className="rounded-full p-1.5 text-[#8D98A8] active:bg-[#1E233A] active:text-[#F1F5F9] disabled:opacity-40"
          aria-label="Re-scan models"
        >
          <RefreshCw className={`h-4 w-4 ${busy ? "animate-spin" : ""}`} />
        </button>
      </header>

      {/* 3-Tab Bar */}
      <nav className="grid shrink-0 grid-cols-3 border-b border-[#202632] bg-[#0C0F14]">
        {(
          [
            { id: "models", label: "Models" },
            { id: "tuning", label: "Tuning" },
            { id: "story", label: "Story" },
          ] as { id: TabId; label: string }[]
        ).map((t) => {
          const active = activeTab === t.id;
          return (
            <button
              key={t.id}
              onClick={() => setActiveTab(t.id)}
              className={`relative py-2.5 text-[12px] font-semibold whitespace-nowrap transition-colors ${
                active ? "bg-[#1E233A] text-[#F1F5F9]" : "text-[#8D98A8]"
              }`}
            >
              {t.label}
              {active && (
                <span className="absolute inset-x-0 bottom-0 h-[2px] bg-[#3B6EF5]" />
              )}
            </button>
          );
        })}
      </nav>

      {/* Tab Body */}
      <div className="scroll-area flex-1 space-y-3 px-4 py-3.5 pb-24">
        {/* Feedback toast inline */}
        {feedback && (
          <div className="flex items-start justify-between gap-2 rounded-xl border border-[#222834] bg-[#13171F] px-3 py-2 text-[11px] text-[#CBD5E1]">
            <span>{feedback}</span>
            <button onClick={() => setFeedback(null)} className="shrink-0 text-[#626C7C]">
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        {/* TAB 1: MODELS */}
        {activeTab === "models" && (
          <>
            {/* Status Banner */}
            {status && (
              <div className="flex items-center justify-between gap-2 rounded-2xl border border-[#222834] bg-[#13171F] px-3.5 py-2.5">
                <div className="flex min-w-0 items-center gap-2">
                  <span
                    className={`h-2 w-2 shrink-0 rounded-full ${
                      status.chat_loaded || status.mode === "local_http"
                        ? "bg-[#10B981]"
                        : "bg-[#626C7C]"
                    }`}
                  />
                  <span className="truncate text-[12px] font-semibold text-[#F1F5F9]">
                    {status.chat_loaded
                      ? "GGUF Loaded · Local Only"
                      : status.badge_text}
                  </span>
                </div>
                <span className="shrink-0 rounded-full bg-[#1C222D] px-2 py-0.5 text-[10px] font-medium text-[#8D98A8] whitespace-nowrap">
                  Last: {formatEngineLabel(status.last_source)}
                  {status.last_latency_ms != null ? ` · ${status.last_latency_ms}ms` : ""}
                </span>
              </div>
            )}
            {status?.last_error && (
              <div className="rounded-xl border border-amber-500/20 bg-amber-500/10 px-3 py-2 text-[11px] text-amber-200">
                {status.last_error}
              </div>
            )}

            {/* MODE Switcher */}
            <div>
              <p className="mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
                Mode
              </p>
              <div className="grid grid-cols-3 gap-1 rounded-xl border border-[#222834] bg-[#13171F] p-1">
                {[
                  { id: "offline_sim", label: "Offline Sim" },
                  { id: "local_http", label: "Local HTTP" },
                  { id: "embedded_gguf", label: "GGUF Hook" },
                ].map((m) => (
                  <button
                    key={m.id}
                    onClick={() => setSettings({ ...settings, mode: m.id })}
                    className={`rounded-lg py-2 text-[11px] font-semibold whitespace-nowrap transition-colors ${
                      settings.mode === m.id
                        ? "bg-[#3B6EF5] text-white"
                        : "text-[#8D98A8]"
                    }`}
                  >
                    {m.label}
                  </button>
                ))}
              </div>
            </div>

            {/* Local HTTP Config */}
            {settings.mode === "local_http" && (
              <section className="space-y-3 rounded-2xl border border-[#222834] bg-[#13171F] p-3.5">
                <div className="flex flex-wrap gap-1.5">
                  {ENDPOINT_PRESETS.map((p) => (
                    <button
                      key={p.label}
                      type="button"
                      onClick={() => setSettings({ ...settings, local_http_url: p.url })}
                      className={`rounded-full px-2.5 py-1 text-[10px] font-medium whitespace-nowrap ${
                        settings.local_http_url === p.url
                          ? "bg-[#1E233A] text-[#93C5FD] border border-[#3B6EF5]/50"
                          : "border border-[#222834] bg-[#0C0F14] text-[#8D98A8]"
                      }`}
                    >
                      {p.label}
                    </button>
                  ))}
                </div>

                <div>
                  <label className="mb-1 block text-[11px] text-[#8D98A8]">Endpoint URL</label>
                  <input
                    value={settings.local_http_url}
                    onChange={(e) => setSettings({ ...settings, local_http_url: e.target.value })}
                    placeholder="http://127.0.0.1:8080/v1/chat/completions"
                    className="w-full rounded-xl border border-[#222834] bg-[#0C0F14] px-3 py-2 text-xs text-[#F1F5F9] outline-none focus:border-[#3B6EF5]"
                  />
                </div>

                <div>
                  <div className="mb-1 flex items-center justify-between">
                    <label className="text-[11px] text-[#8D98A8]">Model Name</label>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={fetchModels}
                      className="text-[11px] font-medium text-[#60A5FA] whitespace-nowrap"
                    >
                      Fetch /v1/models
                    </button>
                  </div>
                  <input
                    value={settings.local_http_model}
                    onChange={(e) => setSettings({ ...settings, local_http_model: e.target.value })}
                    placeholder="gemma-3-1b-it"
                    className="w-full rounded-xl border border-[#222834] bg-[#0C0F14] px-3 py-2 text-xs text-[#F1F5F9] outline-none focus:border-[#3B6EF5]"
                  />
                  {httpModels.length > 0 && (
                    <div className="mt-2 flex flex-wrap gap-1.5">
                      {httpModels.map((id) => (
                        <button
                          key={id}
                          type="button"
                          onClick={() => setSettings({ ...settings, local_http_model: id })}
                          className={`rounded-full px-2.5 py-1 text-[10px] ${
                            settings.local_http_model === id
                              ? "bg-[#3B6EF5] text-white"
                              : "border border-[#222834] bg-[#0C0F14] text-[#CBD5E1]"
                          }`}
                        >
                          {id}
                        </button>
                      ))}
                    </div>
                  )}
                </div>

                <div>
                  <label className="mb-1 block text-[11px] text-[#8D98A8]">API Key (optional)</label>
                  <div className="flex items-center rounded-xl border border-[#222834] bg-[#0C0F14] pr-2">
                    <input
                      type={showApiKey ? "text" : "password"}
                      value={settings.local_http_api_key}
                      onChange={(e) => setSettings({ ...settings, local_http_api_key: e.target.value })}
                      placeholder="Leave blank for local servers"
                      className="flex-1 bg-transparent px-3 py-2 text-xs text-[#F1F5F9] outline-none"
                    />
                    <button
                      type="button"
                      onClick={() => setShowApiKey((v) => !v)}
                      className="text-[#8D98A8]"
                    >
                      {showApiKey ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                    </button>
                  </div>
                </div>

                <button
                  disabled={busy}
                  onClick={testHttp}
                  className="w-full rounded-xl border border-[#3B6EF5] py-2 text-[12px] font-semibold text-[#60A5FA] whitespace-nowrap"
                >
                  Test Endpoint
                </button>
              </section>
            )}

            {/* Embedded GGUF Active Models */}
            {settings.mode === "embedded_gguf" && (
              <>
                <p className="pt-1 text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
                  Active Models
                </p>
                <section className="divide-y divide-[#202632] rounded-2xl border border-[#222834] bg-[#13171F]">
                  {/* Chat Model */}
                  <div className="space-y-2.5 p-3.5">
                    <div className="flex items-center justify-between gap-2">
                      <div className="min-w-0">
                        <div className="text-[12px] font-semibold text-[#F1F5F9]">Chat Model</div>
                        <div className="truncate text-[11px] text-[#8D98A8]">
                          {basename(settings.gguf_model_path)}
                        </div>
                      </div>
                      <span
                        className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold whitespace-nowrap ${
                          status?.chat_loaded
                            ? "bg-[#10B981]/15 text-[#10B981]"
                            : "bg-[#1C222D] text-[#8D98A8]"
                        }`}
                      >
                        {status?.chat_loaded ? "Loaded" : "Unloaded"}
                      </span>
                    </div>
                    <div className="grid grid-cols-3 gap-1.5">
                      <button
                        type="button"
                        disabled={busy}
                        onClick={pickGgufSaf}
                        className="flex items-center justify-center gap-1 rounded-xl bg-[#3B6EF5] px-2 py-2 text-[11px] font-semibold text-white whitespace-nowrap"
                      >
                        <FolderOpen className="h-3.5 w-3.5 shrink-0" /> Pick GGUF
                      </button>
                      <button
                        type="button"
                        disabled={busy || !settings.gguf_model_path.trim()}
                        onClick={loadNativeGguf}
                        className="flex items-center justify-center gap-1 rounded-xl border border-[#222834] bg-[#0C0F14] px-2 py-2 text-[11px] font-semibold text-[#F1F5F9] whitespace-nowrap disabled:opacity-40"
                      >
                        <Play className="h-3 w-3 shrink-0" /> Load
                      </button>
                      <button
                        type="button"
                        disabled={busy || !status?.chat_loaded}
                        onClick={unloadNativeGguf}
                        className="flex items-center justify-center gap-1 rounded-xl border border-[#222834] bg-[#0C0F14] px-2 py-2 text-[11px] font-semibold text-[#8D98A8] whitespace-nowrap disabled:opacity-40"
                      >
                        <Square className="h-3 w-3 shrink-0" /> Unload
                      </button>
                    </div>
                  </div>

                  {/* Story Model */}
                  <div className="space-y-2 p-3.5">
                    <div className="flex items-center justify-between gap-2">
                      <div className="min-w-0">
                        <div className="text-[12px] font-semibold text-[#F1F5F9]">
                          Story Model (Dual AI)
                        </div>
                        <div className="truncate text-[11px] text-[#8D98A8]">
                          {settings.story_gguf_model_path?.trim()
                            ? basename(settings.story_gguf_model_path)
                            : "Uses Chat Model unless set"}
                        </div>
                      </div>
                      <span className="shrink-0 rounded-full bg-[#1C222D] px-2 py-0.5 text-[10px] font-medium text-[#8D98A8] whitespace-nowrap">
                        {status?.story_loaded ? "Loaded" : "Shared"}
                      </span>
                    </div>
                    {!settings.story_gguf_model_path?.trim() ? (
                      <button
                        type="button"
                        disabled={busy}
                        onClick={pickStoryGgufSaf}
                        className="w-full rounded-xl border border-dashed border-[#2C3545] py-2 text-[11px] font-medium text-[#8D98A8] whitespace-nowrap active:bg-[#1E233A]"
                      >
                        + Select Story Model
                      </button>
                    ) : (
                      <div className="grid grid-cols-3 gap-1.5">
                        <button
                          type="button"
                          disabled={busy}
                          onClick={pickStoryGgufSaf}
                          className="flex items-center justify-center gap-1 rounded-xl border border-[#222834] bg-[#0C0F14] px-2 py-1.5 text-[11px] font-semibold text-[#F1F5F9] whitespace-nowrap"
                        >
                          Change
                        </button>
                        <button
                          type="button"
                          disabled={busy}
                          onClick={loadStoryNativeGguf}
                          className="flex items-center justify-center gap-1 rounded-xl border border-[#222834] bg-[#0C0F14] px-2 py-1.5 text-[11px] font-semibold text-[#60A5FA] whitespace-nowrap"
                        >
                          Load
                        </button>
                        <button
                          type="button"
                          disabled={busy || !status?.story_loaded}
                          onClick={unloadStoryNativeGguf}
                          className="flex items-center justify-center gap-1 rounded-xl border border-[#222834] bg-[#0C0F14] px-2 py-1.5 text-[11px] font-semibold text-[#8D98A8] whitespace-nowrap disabled:opacity-40"
                        >
                          Unload
                        </button>
                      </div>
                    )}
                  </div>
                </section>
              </>
            )}

            {/* Model Discovery */}
            <div>
              <p className="mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
                Model Discovery
              </p>
              <div className="flex gap-2 rounded-2xl border border-[#222834] bg-[#13171F] p-2.5">
                <input
                  value={scanDir}
                  onChange={(e) => setScanDir(e.target.value)}
                  placeholder="Custom folder path..."
                  className="min-w-0 flex-1 rounded-xl border border-[#222834] bg-[#0C0F14] px-3 py-2 text-xs text-[#F1F5F9] outline-none focus:border-[#3B6EF5]"
                />
                <button
                  type="button"
                  disabled={busy}
                  onClick={scanDisk}
                  className="flex shrink-0 items-center gap-1.5 rounded-xl bg-[#1E233A] px-3.5 py-2 text-[11px] font-semibold text-[#F1F5F9] whitespace-nowrap"
                >
                  <FolderSearch className="h-3.5 w-3.5" /> Scan
                </button>
              </div>
              {scanned.length > 0 && (
                <div className="mt-2 divide-y divide-[#202632] rounded-2xl border border-[#222834] bg-[#13171F]">
                  {scanned.map((f) => (
                    <button
                      key={f.path}
                      onClick={() => assignScanned(f)}
                      className="flex w-full items-center justify-between gap-2 px-3.5 py-2.5 text-left active:bg-[#1E233A]"
                    >
                      <span className="truncate text-[11px] text-[#F1F5F9]">{f.name}</span>
                      <span className="shrink-0 rounded-full bg-[#1C222D] px-2 py-0.5 text-[10px] text-[#8D98A8] whitespace-nowrap">
                        {f.kind.toUpperCase()}
                      </span>
                    </button>
                  ))}
                </div>
              )}
            </div>

            {/* Collapsible Image Add-On */}
            <div>
              <p className="mb-1.5 text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
                Image Add-On (Optional)
              </p>
              <section className="rounded-2xl border border-[#222834] bg-[#13171F]">
                <button
                  type="button"
                  onClick={() => setShowImageAddon((v) => !v)}
                  className="flex w-full items-center justify-between gap-2 px-3.5 py-3 text-left"
                >
                  <div className="flex items-center gap-2">
                    <ImageIcon className="h-4 w-4 text-[#8D98A8]" />
                    <span className="text-[12px] font-semibold text-[#F1F5F9]">
                      SD 1.5 &amp; LCM-LoRA
                    </span>
                  </div>
                  <div className="flex items-center gap-2">
                    <span className="rounded-full bg-[#1C222D] px-2 py-0.5 text-[10px] text-[#8D98A8] whitespace-nowrap">
                      {sdExists && loraExists ? "Ready" : "Not Found"}
                    </span>
                    <ChevronDown
                      className={`h-4 w-4 text-[#8D98A8] transition-transform ${
                        showImageAddon ? "rotate-180" : ""
                      }`}
                    />
                  </div>
                </button>
                {showImageAddon && (
                  <div className="space-y-2 border-t border-[#202632] px-3.5 py-3 text-[11px] text-[#8D98A8]">
                    <div>SD 1.5: {basename(settings.sd_model_path)}</div>
                    <div>LCM-LoRA: {basename(settings.sd_lora_path)}</div>
                    <p className="text-[10px] text-[#626C7C]">
                      Edit full paths under the Tuning tab.
                    </p>
                  </div>
                )}
              </section>
            </div>

            {/* Benchmark Chevron */}
            <button
              type="button"
              disabled={busy || settings.mode !== "embedded_gguf"}
              onClick={runBench}
              className="flex w-full items-center justify-between rounded-2xl border border-[#222834] bg-[#13171F] px-3.5 py-3 text-left active:bg-[#1E233A] disabled:opacity-45"
            >
              <div className="flex items-center gap-2">
                <Gauge className="h-4 w-4 text-[#60A5FA]" />
                <span className="text-[12px] font-semibold text-[#F1F5F9]">
                  Run On-Device Speed Benchmark
                </span>
              </div>
              <ChevronRight className="h-4 w-4 text-[#626C7C]" />
            </button>
            {bench && !bench.error && (
              <div className="grid grid-cols-3 gap-2 rounded-2xl border border-[#222834] bg-[#13171F] p-3 text-center text-[11px]">
                <div>
                  <div className="text-[#F1F5F9] font-semibold tabular-nums">
                    {bench.decodeTps.toFixed(1)}
                  </div>
                  <div className="text-[10px] text-[#626C7C]">tok/s decode</div>
                </div>
                <div>
                  <div className="text-[#F1F5F9] font-semibold tabular-nums">
                    {bench.ttftMs.toFixed(0)} ms
                  </div>
                  <div className="text-[10px] text-[#626C7C]">TTFT</div>
                </div>
                <div>
                  <div className="text-[#F1F5F9] font-semibold tabular-nums">
                    {bench.rssMb.toFixed(0)} MB
                  </div>
                  <div className="text-[10px] text-[#626C7C]">RAM RSS</div>
                </div>
              </div>
            )}
          </>
        )}

        {/* TAB 2: TUNING */}
        {activeTab === "tuning" && (
          <>
            <p className="text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
              Hardware &amp; Execution
            </p>
            <section className="space-y-3 rounded-2xl border border-[#222834] bg-[#13171F] p-3.5">
              <div className="flex items-center justify-between gap-3">
                <span className="text-[12px] font-medium text-[#F1F5F9]">CPU Threads</span>
                <div className="flex gap-1.5">
                  {[2, 4, 6].map((t) => (
                    <button
                      key={t}
                      type="button"
                      onClick={() => setSettings({ ...settings, n_threads: t })}
                      className={`min-w-[36px] rounded-lg py-1.5 text-[11px] font-semibold whitespace-nowrap ${
                        (settings.n_threads ?? 4) === t
                          ? "bg-[#3B6EF5] text-white"
                          : "border border-[#222834] bg-[#0C0F14] text-[#8D98A8]"
                      }`}
                    >
                      {t}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flex items-center justify-between gap-3 border-t border-[#202632] pt-3">
                <span className="text-[12px] font-medium text-[#F1F5F9]">
                  GPU Layers (Vulkan)
                </span>
                <div className="flex gap-1.5">
                  {[
                    { v: 0, label: "CPU" },
                    { v: 12, label: "12" },
                    { v: 99, label: "All" },
                  ].map((g) => (
                    <button
                      key={g.v}
                      type="button"
                      onClick={() => setSettings({ ...settings, n_gpu_layers: g.v })}
                      className={`min-w-[40px] rounded-lg px-2 py-1.5 text-[11px] font-semibold whitespace-nowrap ${
                        (settings.n_gpu_layers ?? 0) === g.v
                          ? "bg-[#3B6EF5] text-white"
                          : "border border-[#222834] bg-[#0C0F14] text-[#8D98A8]"
                      }`}
                    >
                      {g.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flex items-center justify-between gap-3 border-t border-[#202632] pt-3">
                <span className="text-[12px] font-medium text-[#F1F5F9]">Dual-Model</span>
                <div className="flex gap-1.5">
                  {[
                    { id: "memory_saving", label: "Memory-Saving" },
                    { id: "fast_switching", label: "Fast-Switch" },
                  ].map((r) => (
                    <button
                      key={r.id}
                      type="button"
                      onClick={() => setSettings({ ...settings, residency_mode: r.id })}
                      className={`rounded-lg px-2.5 py-1.5 text-[10px] font-semibold whitespace-nowrap ${
                        (settings.residency_mode ?? "memory_saving") === r.id
                          ? "bg-[#3B6EF5] text-white"
                          : "border border-[#222834] bg-[#0C0F14] text-[#8D98A8]"
                      }`}
                    >
                      {r.label}
                    </button>
                  ))}
                </div>
              </div>
            </section>

            <p className="pt-1 text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
              Generation Parameters
            </p>
            <section className="space-y-3.5 rounded-2xl border border-[#222834] bg-[#13171F] p-3.5">
              <div>
                <div className="mb-1.5 flex items-center justify-between text-[12px]">
                  <span className="font-medium text-[#F1F5F9]">Temperature</span>
                  <span className="tabular-nums font-semibold text-[#60A5FA]">
                    {settings.temperature.toFixed(2)}
                  </span>
                </div>
                <input
                  type="range"
                  min={0.1}
                  max={1.4}
                  step={0.02}
                  value={settings.temperature}
                  onChange={(e) =>
                    setSettings({ ...settings, temperature: parseFloat(e.target.value) })
                  }
                  className="w-full accent-[#3B6EF5]"
                />
                <div className="mt-1 flex justify-between text-[10px] text-[#626C7C]">
                  <span>Focused</span>
                  <span>0.90 rec. for Gemma 3 1B</span>
                  <span>Creative</span>
                </div>
              </div>

              <div className="border-t border-[#202632] pt-3">
                <div className="mb-2 flex items-center justify-between text-[12px]">
                  <span className="font-medium text-[#F1F5F9]">Context Window (n_ctx)</span>
                  <span className="text-[10px] text-[#626C7C]">2048 rec.</span>
                </div>
                <div className="grid grid-cols-4 gap-1.5">
                  {CTX_OPTIONS.map((c) => (
                    <button
                      key={c}
                      type="button"
                      onClick={() => setSettings({ ...settings, n_ctx: c })}
                      className={`rounded-lg py-1.5 text-[11px] font-semibold tabular-nums whitespace-nowrap ${
                        settings.n_ctx === c
                          ? "bg-[#3B6EF5] text-white"
                          : "border border-[#222834] bg-[#0C0F14] text-[#8D98A8]"
                      }`}
                    >
                      {c}
                    </button>
                  ))}
                </div>
              </div>
            </section>

            <p className="pt-1 text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
              Model Paths
            </p>
            <section className="divide-y divide-[#202632] rounded-2xl border border-[#222834] bg-[#13171F]">
              {[
                {
                  label: "Chat GGUF",
                  value: settings.gguf_model_path,
                  exists: ggufExists,
                  onPick: pickGgufSaf,
                },
                {
                  label: "SD 1.5 Checkpoint",
                  value: settings.sd_model_path,
                  exists: sdExists,
                  onPick: scanDisk,
                },
                {
                  label: "LCM-LoRA (4–6 steps)",
                  value: settings.sd_lora_path,
                  exists: loraExists,
                  onPick: scanDisk,
                },
              ].map((row) => (
                <div key={row.label} className="flex items-center justify-between gap-2 px-3.5 py-2.5">
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="text-[12px] font-medium text-[#F1F5F9]">{row.label}</span>
                      <span
                        className={`rounded-full px-1.5 py-0.5 text-[9px] font-semibold ${
                          row.exists
                            ? "bg-[#10B981]/15 text-[#10B981]"
                            : "bg-[#1C222D] text-[#8D98A8]"
                        }`}
                      >
                        {row.exists ? "Found" : "Missing"}
                      </span>
                    </div>
                    <div className="truncate text-[10px] text-[#626C7C]">
                      {basename(row.value)}
                    </div>
                  </div>
                  <div className="flex shrink-0 items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => copyText(row.value, row.label)}
                      className="rounded-lg border border-[#222834] bg-[#0C0F14] p-1.5 text-[#8D98A8]"
                      aria-label={`Copy ${row.label} path`}
                    >
                      <Copy className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={row.onPick}
                      className="rounded-lg border border-[#222834] bg-[#0C0F14] px-2.5 py-1 text-[10px] font-semibold text-[#60A5FA] whitespace-nowrap"
                    >
                      Locate
                    </button>
                  </div>
                </div>
              ))}
            </section>
          </>
        )}

        {/* TAB 3: STORY */}
        {activeTab === "story" && (
          <>
            <p className="text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
              Active Story
            </p>
            <section className="rounded-2xl border border-[#222834] bg-[#13171F] p-3.5">
              {activeStory ? (
                <div className="flex items-center justify-between gap-2">
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-[13px] font-semibold text-[#F1F5F9]">
                        {activeStory.title}
                      </span>
                      <span className="shrink-0 rounded-full bg-[#10B981]/15 px-2 py-0.5 text-[10px] font-semibold text-[#10B981]">
                        Active
                      </span>
                    </div>
                    <p className="mt-0.5 text-[11px] text-[#8D98A8]">
                      Offline story save · Day {activeStory.clock.game_day}
                    </p>
                  </div>
                </div>
              ) : (
                <p className="text-[12px] text-[#8D98A8]">No active story loaded.</p>
              )}
            </section>

            <p className="pt-1 text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
              Story State Files
            </p>
            <section className="divide-y divide-[#202632] rounded-2xl border border-[#222834] bg-[#13171F]">
              {[
                {
                  icon: FileText,
                  title: "mainstory.md",
                  sub: "Arc, direction & plot threads",
                  onClick: () =>
                    setViewerDoc({
                      title: "mainstory.md",
                      content: storyDocs?.mainstory_md || "No mainstory.md generated yet.",
                    }),
                },
                {
                  icon: Network,
                  title: "relationships.md",
                  sub: "Social circle & character edges",
                  onClick: () =>
                    setViewerDoc({
                      title: "relationships.md",
                      content: storyDocs?.relationships_md || "No relationships.md generated yet.",
                    }),
                },
                {
                  icon: Users,
                  title: "Character Sheets",
                  sub: `${storyDocs?.character_files.length ?? 0} per-character .md memory logs`,
                  onClick: () => {
                    const combined = (storyDocs?.character_files || [])
                      .map((c) => `=== ${c.name} ===\n${c.content}`)
                      .join("\n\n");
                    setViewerDoc({
                      title: "Character Sheets",
                      content: combined || "No character sheets yet.",
                    });
                  },
                },
                {
                  icon: History,
                  title: "Daily Snapshots",
                  sub: "Backups & rollback points",
                  onClick: () =>
                    setViewerDoc({
                      title: "Daily Snapshots",
                      content:
                        "Daily snapshots are automatically saved to:\nstories/<id>/snapshots/day_XX_mainstory.md\n\nUse the Checkpoint sheet to restore earlier turns.",
                    }),
                },
              ].map((item) => {
                const Icon = item.icon;
                return (
                  <button
                    key={item.title}
                    disabled={!activeStory}
                    onClick={item.onClick}
                    className="flex w-full items-center justify-between gap-2 px-3.5 py-3 text-left active:bg-[#1E233A] disabled:opacity-45"
                  >
                    <div className="flex min-w-0 items-center gap-2.5">
                      <Icon className="h-4 w-4 shrink-0 text-[#8D98A8]" />
                      <div className="min-w-0">
                        <div className="text-[12px] font-semibold text-[#F1F5F9]">
                          {item.title}
                        </div>
                        <div className="truncate text-[10px] text-[#8D98A8]">{item.sub}</div>
                      </div>
                    </div>
                    <ChevronRight className="h-4 w-4 shrink-0 text-[#626C7C]" />
                  </button>
                );
              })}
            </section>

            <p className="pt-1 text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
              Backup &amp; Export
            </p>
            <button
              type="button"
              disabled={!activeStory || busy}
              onClick={handleExport}
              className="flex w-full items-center justify-between rounded-2xl border border-[#222834] bg-[#13171F] px-3.5 py-3 text-left active:bg-[#1E233A] disabled:opacity-45"
            >
              <div className="flex items-center gap-2.5">
                <Download className="h-4 w-4 text-[#8D98A8]" />
                <span className="text-[12px] font-semibold text-[#F1F5F9]">
                  Export .statuspack
                </span>
              </div>
              <ChevronRight className="h-4 w-4 text-[#626C7C]" />
            </button>

            <p className="pt-1 text-[10px] font-semibold uppercase tracking-wider text-[#626C7C]">
              Danger Zone
            </p>
            <section className="rounded-2xl border border-[#F87171]/25 bg-[#13171F] p-3.5">
              {!confirmDelete ? (
                <button
                  type="button"
                  disabled={!activeStory || busy}
                  onClick={() => setConfirmDelete(true)}
                  className="flex w-full items-center justify-center gap-2 rounded-xl border border-[#F87171]/40 bg-[#F87171]/10 py-2.5 text-[12px] font-semibold text-[#F87171] whitespace-nowrap disabled:opacity-40"
                >
                  <Trash2 className="h-4 w-4" /> Delete Story
                </button>
              ) : (
                <div className="space-y-2.5">
                  <p className="text-[11px] text-[#CBD5E1]">
                    Remove <strong>{activeStory?.title}</strong> and its local chat logs permanently?
                  </p>
                  <div className="grid grid-cols-2 gap-2">
                    <button
                      onClick={() => setConfirmDelete(false)}
                      className="rounded-xl border border-[#222834] bg-[#0C0F14] py-2 text-[11px] font-semibold text-[#8D98A8] whitespace-nowrap"
                    >
                      Cancel
                    </button>
                    <button
                      disabled={busy}
                      onClick={handleDelete}
                      className="rounded-xl bg-[#F87171] py-2 text-[11px] font-semibold text-[#0C0F14] whitespace-nowrap"
                    >
                      Confirm Delete
                    </button>
                  </div>
                </div>
              )}
            </section>
          </>
        )}
      </div>

      {/* Sticky Save Footer (Tuning tab or when dirty) */}
      {(activeTab === "tuning" || isDirty) && (
        <div
          className="shrink-0 border-t border-[#202632] bg-[#0C0F14] px-4 pt-2.5"
          style={{ paddingBottom: "calc(12px + var(--safe-bottom))" }}
        >
          <button
            type="button"
            disabled={busy || !isDirty}
            onClick={save}
            className="w-full rounded-xl bg-[#3B6EF5] py-2.5 text-[13px] font-semibold text-white whitespace-nowrap disabled:opacity-40"
          >
            {isDirty ? "Save Engine Settings" : "Settings Saved"}
          </button>
        </div>
      )}

      {/* Markdown Viewer Modal */}
      {viewerDoc && (
        <div className="fixed inset-0 z-50 flex items-end bg-black/70 p-3">
          <div className="flex max-h-[82%] w-full flex-col rounded-2xl border border-[#222834] bg-[#13171F]">
            <div className="flex items-center justify-between border-b border-[#202632] px-4 py-3">
              <span className="text-[13px] font-semibold text-[#F1F5F9]">
                {viewerDoc.title}
              </span>
              <button
                onClick={() => setViewerDoc(null)}
                className="rounded-full p-1 text-[#8D98A8]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
            <pre className="scroll-area flex-1 whitespace-pre-wrap p-4 font-mono text-[11px] leading-relaxed text-[#CBD5E1]">
              {viewerDoc.content}
            </pre>
          </div>
        </div>
      )}
    </div>
  );
}
