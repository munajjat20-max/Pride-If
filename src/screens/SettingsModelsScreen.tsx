import { useEffect, useState } from "react";
import {
  ArrowLeft,
  CheckCircle2,
  Cpu,
  Download,
  Eye,
  EyeOff,
  FolderOpen,
  FolderSearch,
  Gauge,
  Play,
  Square,
  RefreshCw,
  Trash2,
  XCircle,
} from "lucide-react";
import { api, formatEngineLabel } from "../api";
import type { BenchmarkResult, DiscoveredModelFile, EngineSettings, ModelStatus, StorySummary } from "../types";

const ENDPOINT_PRESETS = [
  { label: "PocketPal :8080", url: "http://127.0.0.1:8080/v1/chat/completions" },
  { label: "Termux :8080", url: "http://127.0.0.1:8080/v1/chat/completions" },
  { label: "LM Studio :1234", url: "http://127.0.0.1:1234/v1/chat/completions" },
  { label: "Ollama :11434", url: "http://127.0.0.1:11434/v1/chat/completions" },
];

const CTX_OPTIONS = [1024, 2048, 4096, 8192];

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
  const [settings, setSettings] = useState<EngineSettings | null>(null);
  const [status, setStatus] = useState<ModelStatus | null>(null);
  const [httpModels, setHttpModels] = useState<string[]>([]);
  const [scanned, setScanned] = useState<DiscoveredModelFile[]>([]);
  const [scanDir, setScanDir] = useState("");
  const [showApiKey, setShowApiKey] = useState(false);
  const [feedback, setFeedback] = useState<string | null>(null);
  const [bench, setBench] = useState<BenchmarkResult | null>(null);
  const [busy, setBusy] = useState(false);

  const load = async () => {
    const [s, st] = await Promise.all([api.getEngineSettings(), api.getModelStatus()]);
    setSettings(s);
    setStatus(st);
    onStatusChanged(st);
  };

  useEffect(() => {
    load().catch(() => {});
  }, []);

  if (!settings) {
    return (
      <div className="flex h-full items-center justify-center bg-[#101010] text-xs text-[#8A8F98]">
        Loading settings...
      </div>
    );
  }

  const save = async () => {
    setBusy(true);
    try {
      const st = await api.saveEngineSettings(settings);
      setStatus(st);
      onStatusChanged(st);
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
      const st = await api.saveEngineSettings(settings);
      setStatus(st);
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
      await api.saveEngineSettings(settings);
      const list = await api.fetchLocalHttpModels();
      setHttpModels(list);
      if (list.length > 0) {
        setFeedback(`Found ${list.length} model(s). Tap one below to select.`);
      } else {
        setFeedback("Server responded, but returned an empty model list.");
      }
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const pickGgufSaf = async () => {
    setBusy(true);
    setFeedback("Opening Android file picker (SAF)...");
    try {
      const picked = await api.pickGgufModel();
      const next = { ...settings, mode: "embedded_gguf", gguf_model_path: picked.path };
      setSettings(next);
      const st = await api.saveEngineSettings(next);
      setStatus(st);
      onStatusChanged(st);
      const mb = (picked.sizeBytes / (1024 * 1024)).toFixed(1);
      setFeedback(`Imported ${picked.name} (${mb} MB) into app storage.`);
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const loadNativeGguf = async () => {
    setBusy(true);
    setFeedback("Loading GGUF into native llama.cpp...");
    try {
      await api.saveEngineSettings(settings);
      const st = await api.loadEmbeddedGguf();
      setStatus(st);
      onStatusChanged(st);
      setFeedback(`Model loaded (resident: ${st.resident_engine}).`);
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const unloadNativeGguf = async () => {
    setBusy(true);
    setFeedback("Unloading Chat LLM...");
    try {
      const st = await api.unloadEmbeddedGguf();
      setStatus(st);
      onStatusChanged(st);
      setFeedback("Chat LLM unloaded from memory.");
    } catch (e) {
      setFeedback(String(e));
    } finally {
      setBusy(false);
    }
  };

  const pickStoryGgufSaf = async () => {
    setBusy(true);
    setFeedback("Opening Android file picker for Story Model (optional)...");
    try {
      const picked = await api.pickStoryGgufModel();
      const next = { ...settings, mode: "embedded_gguf", story_gguf_model_path: picked.path };
      setSettings(next);
      const st = await api.saveEngineSettings(next);
      setStatus(st);
      onStatusChanged(st);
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
    setFeedback("Loading Story Model into Slot 1...");
    try {
      await api.saveEngineSettings(settings);
      const st = await api.loadStoryGguf();
      setStatus(st);
      onStatusChanged(st);
      setFeedback(`Story Model loaded (${st.active_model_count ?? 1} model(s) active).`);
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
    setFeedback("Running 64-token on-device benchmark...");
    try {
      const res = await api.runModelBenchmark(0);
      setBench(res);
      if (res.error) {
        setFeedback(res.error);
      } else {
        setFeedback(
          `Bench done: ${res.decodeTps.toFixed(1)} tok/s decode · ${res.prefillTps.toFixed(1)} tok/s prefill · TTFT ${res.ttftMs.toFixed(0)} ms · RSS ${res.rssMb.toFixed(0)} MB`
        );
      }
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
          ? `Found ${files.length} model file(s). Tap one to assign its path.`
          : "No .gguf/.safetensors/.ckpt files found in standard folders."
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
      setFeedback(`Assigned GGUF path: ${f.name}`);
    } else if (f.kind === "lora") {
      setSettings({ ...settings, sd_lora_path: f.path });
      setFeedback(`Assigned LCM-LoRA path: ${f.name}`);
    } else {
      setSettings({ ...settings, sd_model_path: f.path });
      setFeedback(`Assigned SD checkpoint: ${f.name}`);
    }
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

  const ExistsTag = ({ exists }: { exists: boolean }) =>
    exists ? (
      <span className="inline-flex items-center gap-1 text-[10px] text-[#22C55E]">
        <CheckCircle2 className="h-3 w-3" /> Found
      </span>
    ) : (
      <span className="inline-flex items-center gap-1 text-[10px] text-[#8A8F98]">
        <XCircle className="h-3 w-3" /> Missing
      </span>
    );

  return (
    <div className="flex h-full flex-col bg-[#101010]">
      <header
        className="flex shrink-0 items-center gap-3 border-b border-[#262626] px-4 pb-3"
        style={{ paddingTop: "calc(12px + var(--safe-top))" }}
      >
        <button onClick={onBack} className="rounded-full p-1 text-[#F3F5F7]">
          <ArrowLeft className="h-5 w-5" />
        </button>
        <h1 className="text-[18px] font-bold text-[#F3F5F7]">Models &amp; Settings</h1>
      </header>

      <div className="scroll-area flex-1 space-y-4 px-4 py-4 pb-10">
        {/* Live Telemetry Card */}
        {status && (
          <section className="rounded-2xl border border-[#262626] bg-[#181B22] p-3.5 text-xs">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="font-semibold text-[#F3F5F7]">
                Active: {status.badge_text}
              </span>
              <span className="tabular-nums text-[11px] text-[#9CA3AF]">
                Last: {formatEngineLabel(status.last_source)}
                {status.last_latency_ms != null ? ` · ${status.last_latency_ms} ms` : ""}
              </span>
            </div>
            <div className="mt-1.5 flex flex-wrap gap-1.5 text-[10px]">
              <span className="rounded-full bg-[#222630] px-2 py-0.5 text-[#D1D5DB]">
                Resident: {status.resident_engine}
              </span>
              <span className="rounded-full bg-[#222630] px-2 py-0.5 text-[#D1D5DB]">
                local-llm: {status.embedded_feature_enabled ? "on" : "off"}
              </span>
              <span className="rounded-full bg-[#222630] px-2 py-0.5 text-[#D1D5DB]">
                local-image: {status.image_feature_enabled ? "on" : "off"}
              </span>
            </div>
            {status.last_error && (
              <p className="mt-2 rounded-lg bg-amber-500/10 px-2.5 py-1.5 text-[11px] text-amber-300">
                Last error: {status.last_error}
              </p>
            )}
          </section>
        )}

        {/* Engine Mode Switcher */}
        <section className="rounded-2xl border border-[#262626] bg-[#181B22] p-4 space-y-3">
          <div className="flex items-center gap-2">
            <Cpu className="h-5 w-5 text-[#2F80ED]" />
            <h2 className="text-sm font-bold text-[#F3F5F7]">AI Inference Mode</h2>
          </div>

          <div className="grid grid-cols-3 gap-1.5 rounded-full border border-[#262626] bg-[#101010] p-1">
            {[
              { id: "offline_sim", label: "Offline Sim" },
              { id: "local_http", label: "Local HTTP" },
              { id: "embedded_gguf", label: "GGUF Hook" },
            ].map((m) => (
              <button
                key={m.id}
                onClick={() => setSettings({ ...settings, mode: m.id })}
                className={`rounded-full py-2 text-[11px] font-semibold ${
                  settings.mode === m.id ? "bg-[#2F80ED] text-white" : "text-[#8A8F98]"
                }`}
              >
                {m.label}
              </button>
            ))}
          </div>

          {/* Local HTTP Section */}
          {settings.mode === "local_http" && (
            <div className="space-y-2.5 pt-1">
              <p className="text-[11px] leading-relaxed text-[#8A8F98]">
                Supports OpenAI-compatible <code className="text-[#D1D5DB]">http://</code> servers (Termux <code className="text-[#D1D5DB]">llama-server</code>, LM Studio, Ollama). Android cleartext HTTP is enabled in the APK manifest.
              </p>

              <div className="flex flex-wrap gap-1.5">
                {ENDPOINT_PRESETS.map((p) => (
                  <button
                    key={p.label}
                    type="button"
                    onClick={() => setSettings({ ...settings, local_http_url: p.url })}
                    className={`rounded-full px-3 py-1 text-[11px] font-medium ${
                      settings.local_http_url === p.url
                        ? "bg-[#2F80ED]/20 text-[#60A5FA] border border-[#2F80ED]/60"
                        : "border border-[#262626] bg-[#101010] text-[#9CA3AF]"
                    }`}
                  >
                    {p.label}
                  </button>
                ))}
              </div>

              <div>
                <label className="mb-1 block text-[11px] text-[#8A8F98]">Endpoint URL</label>
                <input
                  value={settings.local_http_url}
                  onChange={(e) => setSettings({ ...settings, local_http_url: e.target.value })}
                  placeholder="http://127.0.0.1:8080/v1/chat/completions"
                  className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                />
              </div>

              <div>
                <div className="mb-1 flex items-center justify-between">
                  <label className="text-[11px] text-[#8A8F98]">Model name</label>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={fetchModels}
                    className="flex items-center gap-1 text-[11px] font-medium text-[#2F80ED]"
                  >
                    <RefreshCw className="h-3 w-3" /> Fetch Models
                  </button>
                </div>
                <input
                  value={settings.local_http_model}
                  onChange={(e) => setSettings({ ...settings, local_http_model: e.target.value })}
                  placeholder="Qwen3-1.7B-abliterated"
                  className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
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
                            ? "bg-[#2F80ED] text-white"
                            : "border border-[#262626] bg-[#101010] text-[#D1D5DB]"
                        }`}
                      >
                        {id}
                      </button>
                    ))}
                  </div>
                )}
              </div>

              <div>
                <label className="mb-1 block text-[11px] text-[#8A8F98]">API Key (optional)</label>
                <div className="flex items-center rounded-xl border border-[#262626] bg-[#101010] pr-2">
                  <input
                    type={showApiKey ? "text" : "password"}
                    value={settings.local_http_api_key}
                    onChange={(e) =>
                      setSettings({ ...settings, local_http_api_key: e.target.value })
                    }
                    placeholder="Leave blank for local servers"
                    className="flex-1 bg-transparent px-3 py-2 text-xs text-[#F3F5F7] outline-none"
                  />
                  <button
                    type="button"
                    onClick={() => setShowApiKey((v) => !v)}
                    className="text-[#8A8F98]"
                  >
                    {showApiKey ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                  </button>
                </div>
              </div>

              <button
                disabled={busy}
                onClick={testHttp}
                className="w-full rounded-full border border-[#2F80ED] py-2 text-xs font-semibold text-[#2F80ED]"
              >
                Test Endpoint
              </button>
            </div>
          )}

          {/* Embedded GGUF (Single or Dual Model) + Benchmark */}
          {settings.mode === "embedded_gguf" && (
            <div className="space-y-3 pt-1">
              <p className="text-[11px] leading-relaxed text-[#9CA3AF]">
                Supports <strong className="text-[#F3F5F7]">any GGUF model</strong> (Spark 4B, Qwen3, Llama 3, Gemma, Mistral).
                Load <strong className="text-[#F3F5F7]">1 model</strong> for all-in-one chat &amp; story, or add an optional{" "}
                <strong className="text-[#F3F5F7]">2nd Story Model</strong> for dedicated scenario generation.
              </p>

              {/* Slot 0: Primary Chat Model */}
              <div className="space-y-2 rounded-2xl border border-[#26262A] bg-[#12141A] p-3">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="font-semibold text-[#F3F5F7]">1. Chat Model (Required)</span>
                  <span
                    className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                      status?.chat_loaded
                        ? "bg-emerald-500/15 text-emerald-400"
                        : "bg-amber-500/15 text-amber-300"
                    }`}
                  >
                    {status?.chat_loaded ? "Loaded" : "Not Loaded"}
                  </span>
                </div>
                <div className="grid grid-cols-3 gap-1.5">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={pickGgufSaf}
                    className="flex items-center justify-center gap-1 rounded-xl bg-[#2F80ED] px-2.5 py-2 text-[11px] font-semibold text-white active:scale-[0.98]"
                  >
                    <FolderOpen className="h-3.5 w-3.5" /> Pick GGUF
                  </button>
                  <button
                    type="button"
                    disabled={busy || !settings.gguf_model_path.trim()}
                    onClick={loadNativeGguf}
                    className="flex items-center justify-center gap-1 rounded-xl border border-[#2F80ED] px-2.5 py-2 text-[11px] font-semibold text-[#60A5FA] disabled:opacity-45"
                  >
                    <Play className="h-3.5 w-3.5" /> Load
                  </button>
                  <button
                    type="button"
                    disabled={busy || !status?.chat_loaded}
                    onClick={unloadNativeGguf}
                    className="flex items-center justify-center gap-1 rounded-xl border border-[#262626] bg-[#101010] px-2.5 py-2 text-[11px] font-semibold text-[#D1D5DB] disabled:opacity-45"
                  >
                    <Square className="h-3 w-3" /> Unload
                  </button>
                </div>
              </div>

              {/* Slot 1: Optional Story Director Model */}
              <div className="space-y-2 rounded-2xl border border-[#26262A] bg-[#12141A] p-3">
                <div className="flex items-center justify-between text-[11px]">
                  <span className="font-semibold text-[#F3F5F7]">2. Story Model (Optional · Dual AI)</span>
                  <span className="rounded-full bg-[#222630] px-2 py-0.5 text-[10px] text-[#9CA3AF]">
                    {status?.story_loaded
                      ? "Loaded"
                      : settings.story_gguf_model_path?.trim()
                      ? "On-demand"
                      : "Using Chat Model"}
                  </span>
                </div>
                <input
                  value={settings.story_gguf_model_path || ""}
                  onChange={(e) =>
                    setSettings({ ...settings, story_gguf_model_path: e.target.value })
                  }
                  placeholder="Leave blank to use Chat Model for everything"
                  className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                />
                <div className="grid grid-cols-3 gap-1.5">
                  <button
                    type="button"
                    disabled={busy}
                    onClick={pickStoryGgufSaf}
                    className="flex items-center justify-center gap-1 rounded-xl border border-[#2F80ED] px-2.5 py-2 text-[11px] font-semibold text-[#60A5FA]"
                  >
                    <FolderOpen className="h-3.5 w-3.5" /> Pick Story
                  </button>
                  <button
                    type="button"
                    disabled={busy || !(settings.story_gguf_model_path || "").trim()}
                    onClick={loadStoryNativeGguf}
                    className="flex items-center justify-center gap-1 rounded-xl border border-[#262626] bg-[#181B22] px-2.5 py-2 text-[11px] font-semibold text-[#F3F5F7] disabled:opacity-45"
                  >
                    <Play className="h-3.5 w-3.5" /> Load
                  </button>
                  <button
                    type="button"
                    disabled={busy || !status?.story_loaded}
                    onClick={unloadStoryNativeGguf}
                    className="flex items-center justify-center gap-1 rounded-xl border border-[#262626] bg-[#101010] px-2.5 py-2 text-[11px] font-semibold text-[#D1D5DB] disabled:opacity-45"
                  >
                    <Square className="h-3 w-3" /> Unload
                  </button>
                </div>
              </div>

              {/* Performance & Residency Controls + Benchmark */}
              <div className="space-y-2.5 rounded-2xl border border-[#26262A] bg-[#12141A] p-3">
                <div className="grid grid-cols-2 gap-2">
                  <div>
                    <label className="mb-1 block text-[10px] text-[#8A8F98]">CPU Threads</label>
                    <div className="grid grid-cols-3 gap-1">
                      {[2, 4, 6].map((t) => (
                        <button
                          key={t}
                          type="button"
                          onClick={() => setSettings({ ...settings, n_threads: t })}
                          className={`rounded-full py-1 text-[11px] font-semibold ${
                            (settings.n_threads ?? 4) === t
                              ? "bg-[#2F80ED] text-white"
                              : "border border-[#262626] bg-[#101010] text-[#9CA3AF]"
                          }`}
                        >
                          {t}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div>
                    <label className="mb-1 block text-[10px] text-[#8A8F98]">GPU Layers (Vulkan)</label>
                    <div className="grid grid-cols-3 gap-1">
                      {[
                        { l: "CPU", v: 0 },
                        { l: "12", v: 12 },
                        { l: "All", v: 99 },
                      ].map((opt) => (
                        <button
                          key={opt.v}
                          type="button"
                          onClick={() => setSettings({ ...settings, n_gpu_layers: opt.v })}
                          className={`rounded-full py-1 text-[11px] font-semibold ${
                            (settings.n_gpu_layers ?? 0) === opt.v
                              ? "bg-[#2F80ED] text-white"
                              : "border border-[#262626] bg-[#101010] text-[#9CA3AF]"
                          }`}
                        >
                          {opt.l}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>

                <div>
                  <label className="mb-1 block text-[10px] text-[#8A8F98]">Dual-Model Residency</label>
                  <div className="grid grid-cols-2 gap-1.5">
                    {[
                      { id: "memory_saving", label: "Memory-Saving" },
                      { id: "fast_switching", label: "Fast-Switching" },
                    ].map((m) => (
                      <button
                        key={m.id}
                        type="button"
                        onClick={() => setSettings({ ...settings, residency_mode: m.id })}
                        className={`rounded-full py-1.5 text-[11px] font-semibold ${
                          (settings.residency_mode ?? "memory_saving") === m.id
                            ? "bg-[#2F80ED] text-white"
                            : "border border-[#262626] bg-[#101010] text-[#9CA3AF]"
                        }`}
                      >
                        {m.label}
                      </button>
                    ))}
                  </div>
                </div>

                <button
                  type="button"
                  disabled={busy || !status?.chat_loaded}
                  onClick={runBench}
                  className="flex w-full items-center justify-center gap-1.5 rounded-xl border border-[#2F80ED]/60 bg-[#2F80ED]/10 py-2 text-xs font-semibold text-[#60A5FA] disabled:opacity-45"
                >
                  <Gauge className="h-4 w-4" /> Run On-Device Speed Benchmark
                </button>

                {bench && !bench.error && (
                  <div className="grid grid-cols-3 gap-1.5 rounded-xl bg-[#101010] p-2 text-center text-[10px]">
                    <div>
                      <div className="font-bold tabular-nums text-emerald-400">
                        {bench.decodeTps.toFixed(1)} t/s
                      </div>
                      <div className="text-[#8A8F98]">Decode</div>
                    </div>
                    <div>
                      <div className="font-bold tabular-nums text-[#60A5FA]">
                        {bench.ttftMs.toFixed(0)} ms
                      </div>
                      <div className="text-[#8A8F98]">TTFT</div>
                    </div>
                    <div>
                      <div className="font-bold tabular-nums text-[#F3F5F7]">
                        {bench.rssMb.toFixed(0)} MB
                      </div>
                      <div className="text-[#8A8F98]">RSS (ngl {bench.nGpuLayers})</div>
                    </div>
                  </div>
                )}
              </div>

              <div className="flex gap-2">
                <input
                  value={scanDir}
                  onChange={(e) => setScanDir(e.target.value)}
                  placeholder="Optional custom folder path"
                  className="flex-1 rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none"
                />
                <button
                  type="button"
                  disabled={busy}
                  onClick={scanDisk}
                  className="flex items-center gap-1 rounded-xl border border-[#2F80ED] px-3 py-2 text-xs font-semibold text-[#2F80ED]"
                >
                  <FolderSearch className="h-4 w-4" /> Scan
                </button>
              </div>

              {scanned.length > 0 && (
                <div className="max-h-36 divide-y divide-[#262626] overflow-y-auto rounded-xl border border-[#262626] bg-[#101010]">
                  {scanned.map((f) => (
                    <button
                      key={f.path}
                      type="button"
                      onClick={() => assignScanned(f)}
                      className="flex w-full items-center justify-between px-3 py-2 text-left text-[11px]"
                    >
                      <span className="truncate pr-2 text-[#F3F5F7]">{f.name}</span>
                      <span className="shrink-0 tabular-nums text-[#8A8F98]">
                        {f.kind} · {f.size_mb} MB
                      </span>
                    </button>
                  ))}
                </div>
              )}

              <div>
                <div className="mb-1 flex items-center justify-between">
                  <label className="text-[11px] text-[#8A8F98]">Chat GGUF path</label>
                  <ExistsTag exists={status?.gguf_exists ?? false} />
                </div>
                <input
                  value={settings.gguf_model_path}
                  onChange={(e) => setSettings({ ...settings, gguf_model_path: e.target.value })}
                  placeholder="/sdcard/status-models/Qwen3-1.7B-abliterated.Q4_K_M.gguf"
                  className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                />
              </div>

              <div>
                <div className="mb-1 flex items-center justify-between">
                  <label className="text-[11px] text-[#8A8F98]">SD 1.5 checkpoint path</label>
                  <ExistsTag exists={status?.sd_exists ?? false} />
                </div>
                <input
                  value={settings.sd_model_path}
                  onChange={(e) => setSettings({ ...settings, sd_model_path: e.target.value })}
                  placeholder="/sdcard/status-models/dreamshaper_8.safetensors"
                  className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                />
              </div>

              <div>
                <div className="mb-1 flex items-center justify-between">
                  <label className="text-[11px] text-[#8A8F98]">LCM-LoRA path (fast 4–6 steps)</label>
                  <ExistsTag exists={status?.sd_lora_exists ?? false} />
                </div>
                <input
                  value={settings.sd_lora_path}
                  onChange={(e) => setSettings({ ...settings, sd_lora_path: e.target.value })}
                  placeholder="/sdcard/status-models/lcm-lora-sdv1-5.safetensors"
                  className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                />
              </div>

              {status?.models_dir && (
                <p className="break-all rounded-lg bg-[#101010] px-2.5 py-1.5 text-[10px] text-[#8A8F98]">
                  App models folder: {status.models_dir}
                </p>
              )}
            </div>
          )}

          {/* Shared Sampling Controls (n_ctx + temperature) */}
          <div className="space-y-3 border-t border-[#262626] pt-3">
            <div>
              <div className="mb-1 flex items-center justify-between text-[11px]">
                <span className="text-[#8A8F98]">Temperature</span>
                <span className="tabular-nums font-semibold text-[#F3F5F7]">
                  {settings.temperature.toFixed(2)}
                </span>
              </div>
              <input
                type="range"
                min="0"
                max="1.5"
                step="0.05"
                value={settings.temperature}
                onChange={(e) =>
                  setSettings({ ...settings, temperature: parseFloat(e.target.value) })
                }
                className="w-full accent-[#2F80ED]"
              />
            </div>

            <div>
              <label className="mb-1 block text-[11px] text-[#8A8F98]">Context window (n_ctx)</label>
              <div className="grid grid-cols-4 gap-1.5">
                {CTX_OPTIONS.map((ctx) => (
                  <button
                    key={ctx}
                    type="button"
                    onClick={() => setSettings({ ...settings, n_ctx: ctx })}
                    className={`rounded-full py-1.5 tabular-nums text-[11px] font-semibold ${
                      settings.n_ctx === ctx
                        ? "bg-[#2F80ED] text-white"
                        : "border border-[#262626] bg-[#101010] text-[#9CA3AF]"
                    }`}
                  >
                    {ctx}
                  </button>
                ))}
              </div>
            </div>
          </div>

          <button disabled={busy} onClick={save} className="blue-pill w-full py-2.5 text-sm">
            Save Engine Settings
          </button>

          {feedback && (
            <div className="rounded-xl border border-[#262626] bg-[#101010] p-2.5 text-xs text-[#D1D5DB]">
              {feedback}
            </div>
          )}
        </section>

        {activeStory && (
          <section className="rounded-2xl border border-[#262626] bg-[#181B22] p-4 space-y-2.5">
            <h2 className="text-sm font-bold text-[#F3F5F7]">
              Active Story: {activeStory.title}
            </h2>
            <button
              onClick={handleExport}
              className="flex w-full items-center justify-center gap-2 rounded-full border border-[#262626] bg-[#222630] py-2.5 text-xs font-semibold text-[#F3F5F7]"
            >
              <Download className="h-4 w-4 text-[#2F80ED]" />
              Export .statuspack
            </button>
            <button
              onClick={async () => {
                await api.deleteStory(activeStory.id);
                await onStoryDeleted();
              }}
              className="flex w-full items-center justify-center gap-2 rounded-full border border-red-500/40 bg-red-500/10 py-2.5 text-xs font-semibold text-red-400"
            >
              <Trash2 className="h-4 w-4" />
              Delete Story
            </button>
          </section>
        )}
      </div>
    </div>
  );
}
