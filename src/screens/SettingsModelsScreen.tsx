import { useEffect, useState } from "react";
import { ArrowLeft, Cpu, Download, Trash2 } from "lucide-react";
import { api } from "../api";
import type { EngineSettings, ModelStatus, StorySummary } from "../types";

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
  const [testResult, setTestResult] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.getEngineSettings().then(setSettings).catch(() => {});
  }, []);

  if (!settings) return null;

  const save = async () => {
    setBusy(true);
    try {
      const st = await api.saveEngineSettings(settings);
      onStatusChanged(st);
      setTestResult(`Saved — ${st.detail}`);
    } finally {
      setBusy(false);
    }
  };

  const testHttp = async () => {
    setBusy(true);
    setTestResult("Testing connection...");
    try {
      await api.saveEngineSettings(settings);
      const msg = await api.testLocalHttp();
      setTestResult(msg);
    } catch (e) {
      setTestResult(String(e));
    } finally {
      setBusy(false);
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
      setTestResult("Exported .statuspack archive.");
    } catch (e) {
      setTestResult(String(e));
    }
  };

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

          {settings.mode === "local_http" && (
            <div className="space-y-2.5 pt-1">
              <p className="text-[11px] leading-relaxed text-[#8A8F98]">
                Connect to Termux <code className="text-[#D1D5DB]">llama-server</code> (e.g.{" "}
                <code className="text-[#D1D5DB]">http://127.0.0.1:8080/v1/chat/completions</code>) or LM Studio on your LAN serving <code className="text-[#D1D5DB]">Qwen3-1.7B-abliterated</code>.
              </p>
              <input
                value={settings.local_http_url}
                onChange={(e) => setSettings({ ...settings, local_http_url: e.target.value })}
                placeholder="http://127.0.0.1:8080/v1/chat/completions"
                className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none"
              />
              <input
                value={settings.local_http_model}
                onChange={(e) => setSettings({ ...settings, local_http_model: e.target.value })}
                placeholder="Qwen3-1.7B-abliterated"
                className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none"
              />
              <button
                disabled={busy}
                onClick={testHttp}
                className="w-full rounded-full border border-[#2F80ED] py-2 text-xs font-semibold text-[#2F80ED]"
              >
                Test Endpoint
              </button>
            </div>
          )}

          {settings.mode === "embedded_gguf" && (
            <div className="space-y-2 pt-1 text-xs text-[#9CA3AF]">
              <p>
                Default APK builds omit native <code className="text-[#D1D5DB]">llama-cpp-2</code> C++ cross-compilation for reliable CI builds. Enable <code className="text-[#D1D5DB]">--features local-llm</code> when compiling locally with NDK CMake + libclang.
              </p>
              <input
                value={settings.gguf_model_path}
                onChange={(e) => setSettings({ ...settings, gguf_model_path: e.target.value })}
                placeholder="GGUF path (e.g. /sdcard/status-models/qwen3-1.7b.gguf)"
                className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none"
              />
              <input
                value={settings.sd_model_path}
                onChange={(e) => setSettings({ ...settings, sd_model_path: e.target.value })}
                placeholder="SD 1.5 path (DreamShaper v8 safetensors)"
                className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none"
              />
            </div>
          )}

          <button disabled={busy} onClick={save} className="blue-pill w-full py-2.5 text-sm">
            Save Engine Settings
          </button>

          {testResult && (
            <div className="rounded-xl border border-[#262626] bg-[#101010] p-2.5 text-xs text-[#D1D5DB]">
              {testResult}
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
