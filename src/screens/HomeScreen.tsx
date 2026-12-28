import { useRef, useState } from "react";
import { Bell, Plus, Settings, Upload } from "lucide-react";
import { api } from "../api";
import { Avatar, VerifiedBadge } from "../components/Avatar";
import type { ModelStatus, StorySummary } from "../types";

export function HomeScreen({
  stories,
  modelStatus,
  searchMode,
  onCreateOwn,
  onOpenStory,
  onOpenNotifications,
  onOpenSettings,
  onReload,
}: {
  stories: StorySummary[];
  modelStatus: ModelStatus | null;
  searchMode: boolean;
  onCreateOwn: () => void;
  onOpenStory: (s: StorySummary) => void;
  onOpenNotifications: (s: StorySummary) => void;
  onOpenSettings: () => void;
  onReload: () => Promise<void>;
}) {
  const [tab, setTab] = useState<"mine" | "packs" | "import">("mine");
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const fileRef = useRef<HTMLInputElement | null>(null);

  const filtered = stories.filter((s) =>
    !query.trim()
      ? true
      : s.title.toLowerCase().includes(query.toLowerCase()) ||
        s.description.toLowerCase().includes(query.toLowerCase())
  );
  const latest = filtered[0];

  const handleSeedPack = async (packId: string) => {
    setBusy(true);
    setErr(null);
    try {
      const s = await api.seedStarterPack(packId);
      await onReload();
      onOpenStory(s);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleImportFile = async (file?: File) => {
    if (!file) return;
    setBusy(true);
    setErr(null);
    try {
      const buf = await file.arrayBuffer();
      let binary = "";
      const bytes = new Uint8Array(buf);
      for (let i = 0; i < bytes.byteLength; i++) binary += String.fromCharCode(bytes[i]);
      const b64 = btoa(binary);
      const s = await api.importStatuspackBase64(b64);
      await onReload();
      onOpenStory(s);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  const dotClass =
    modelStatus?.dot_color === "amber"
      ? "bg-[#F59E0B]"
      : modelStatus?.dot_color === "purple"
      ? "bg-purple-400"
      : "bg-[#22C55E]";

  return (
    <div className="flex h-full flex-col bg-[#101010]">
      <header
        className="flex shrink-0 items-center justify-between px-4 pb-3"
        style={{ paddingTop: "calc(12px + var(--safe-top))" }}
      >
        <div className="flex items-center gap-2.5">
          <span className="text-[22px] font-bold tracking-tight text-[#F3F5F7]">status</span>
          <button
            onClick={onOpenSettings}
            className="flex items-center gap-1.5 rounded-full border border-[#262626] bg-[#181B22] px-2.5 py-1 text-[11px] font-medium text-[#F3F5F7]"
          >
            <span className={`h-2 w-2 rounded-full ${dotClass}`} />
            <span>{modelStatus?.badge_text ?? "Offline Sim"}</span>
          </button>
        </div>
        <div className="flex items-center gap-2">
          <button
            onClick={() => latest && onOpenNotifications(latest)}
            className="relative flex h-9 w-9 items-center justify-center rounded-full border border-[#262626] bg-[#181B22] text-[#F3F5F7]"
            aria-label="Notifications"
          >
            <Bell className="h-4 w-4" />
            {(latest?.unread_notifications ?? 0) > 0 && (
              <span className="absolute right-2 top-2 h-1.5 w-1.5 rounded-full bg-[#EF4444]" />
            )}
          </button>
          <button
            onClick={onOpenSettings}
            className="flex h-9 w-9 items-center justify-center rounded-full border border-[#262626] bg-[#181B22] text-[#F3F5F7]"
            aria-label="Settings"
          >
            <Settings className="h-4 w-4" />
          </button>
        </div>
      </header>

      <div className="scroll-area flex-1 px-4 pb-6">
        {searchMode && (
          <div className="mb-4">
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search your stories..."
              className="w-full rounded-full border border-[#262626] bg-[#181B22] px-4 py-2.5 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
            />
          </div>
        )}

        {/* Prominent Blue Pill Hero CTA */}
        <div className="mb-5 pt-1 text-center">
          <button
            onClick={onCreateOwn}
            className="blue-pill flex h-[52px] w-full items-center justify-center gap-2 text-[16px]"
          >
            <Plus className="h-5 w-5" strokeWidth={2.5} />
            <span>Create your own</span>
          </button>
          <p className="mt-2 text-xs text-[#8A8F98]">
            Build your own world, cast &amp; timeline offline
          </p>
        </div>

        {err && (
          <div className="mb-3 rounded-2xl border border-red-500/40 bg-red-500/10 px-3 py-2 text-xs text-red-300">
            {err}
          </div>
        )}

        {/* Continue Playing */}
        {latest && (
          <section className="mb-5">
            <div className="mb-2.5 flex items-center justify-between">
              <h2 className="text-[17px] font-bold text-[#F3F5F7]">Continue playing</h2>
              <button
                onClick={() => setTab("mine")}
                className="text-sm font-medium text-[#2F80ED]"
              >
                View all
              </button>
            </div>
            <button
              onClick={() => onOpenStory(latest)}
              className="w-full rounded-2xl border border-[#262626] bg-[#181B22] p-4 text-left transition active:scale-[0.99]"
            >
              <div className="mb-3 flex flex-wrap items-center justify-between gap-2 text-xs">
                <div className="flex items-center gap-1.5 font-semibold text-[#F3F5F7]">
                  <span className="truncate">{latest.title}</span>
                  <span className="text-[#8A8F98]">&rsaquo;</span>
                  <span className="rounded-full bg-[#222630] px-2 py-0.5 text-[11px] font-medium">
                    Beat {latest.current_beat_id}
                  </span>
                </div>
                <span className="tabular-nums text-[11px] text-[#8A8F98]">
                  {latest.clock.display_label}
                </span>
              </div>
              <div className="flex items-center gap-3.5">
                <Avatar name={latest.player_name} size={56} />
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="truncate text-[15px] font-bold text-[#F3F5F7]">
                      {latest.player_name}
                    </span>
                    <VerifiedBadge />
                    <span className="truncate text-xs text-[#8A8F98]">
                      @{latest.player_handle}
                    </span>
                  </div>
                  <p className="mt-0.5 line-clamp-2 text-xs text-[#8A8F98]">
                    {latest.player_tagline}
                  </p>
                  <span className="mt-2 inline-flex items-center gap-1 rounded-full bg-[#222630] px-2.5 py-0.5 text-[10px] font-medium text-[#D1D5DB]">
                    <span className="h-1.5 w-1.5 rounded-full bg-[#22C55E]" />
                    Active · {latest.npc_count} NPCs
                  </span>
                </div>
              </div>
            </button>
          </section>
        )}

        {/* Threads-style underline tabs */}
        <div className="mb-3 flex border-b border-[#262626]">
          {[
            { id: "mine" as const, label: "My Stories" },
            { id: "packs" as const, label: "Starter Packs" },
            { id: "import" as const, label: "Import" },
          ].map((t) => (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className={`relative flex-1 py-2.5 text-sm font-medium ${
                tab === t.id ? "text-[#F3F5F7]" : "text-[#8A8F98]"
              }`}
            >
              {t.label}
              {tab === t.id && (
                <span className="absolute bottom-0 left-3 right-3 h-[2px] rounded-full bg-[#F3F5F7]" />
              )}
            </button>
          ))}
        </div>

        {tab === "mine" && (
          <div className="space-y-3">
            {filtered.length === 0 ? (
              <div className="rounded-2xl border border-[#262626] bg-[#181B22] p-6 text-center">
                <p className="text-sm font-semibold text-[#F3F5F7]">No stories yet</p>
                <p className="mt-1 text-xs text-[#8A8F98]">
                  Tap &ldquo;+ Create your own&rdquo; above or load a Starter Pack to jump straight in.
                </p>
              </div>
            ) : (
              filtered.map((s) => (
                <button
                  key={s.id}
                  onClick={() => onOpenStory(s)}
                  className="flex w-full items-center gap-3.5 rounded-2xl border border-[#262626] bg-[#181B22] p-3.5 text-left"
                >
                  <div className="flex h-16 w-16 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br from-[#2F80ED]/40 via-[#1E293B] to-[#0F172A] text-lg font-bold text-[#F3F5F7] ring-1 ring-white/10">
                    {s.title.slice(0, 2).toUpperCase()}
                  </div>
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[15px] font-bold text-[#F3F5F7]">{s.title}</div>
                    <div className="text-xs text-[#8A8F98]">
                      {s.genre} · {s.npc_count} NPCs · {s.clock.display_label}
                    </div>
                    <p className="mt-1 line-clamp-2 text-xs text-[#9CA3AF]">{s.description}</p>
                  </div>
                </button>
              ))
            )}
          </div>
        )}

        {tab === "packs" && (
          <div className="space-y-3">
            {[
              {
                id: "westbridge",
                title: "Westbridge High",
                meta: "School · 4 NPCs",
                desc: "Rivalries, late-night texts, and varsity drama starting Monday morning.",
                gradient: "from-blue-600/40 via-slate-800 to-zinc-900",
                code: "WH",
              },
              {
                id: "shadow_academy",
                title: "Shadow Academy",
                meta: "Dark Fantasy · 3 NPCs",
                desc: "Uncover ancient secrets and hidden rivalries in a secluded gothic academy.",
                gradient: "from-slate-500/40 via-zinc-900 to-black",
                code: "SA",
              },
            ].map((p) => (
              <div
                key={p.id}
                className="flex items-center gap-3.5 rounded-2xl border border-[#262626] bg-[#181B22] p-3.5"
              >
                <div
                  className={`flex h-20 w-20 shrink-0 items-center justify-center rounded-xl bg-gradient-to-br ${p.gradient} text-xl font-bold text-white ring-1 ring-white/10`}
                >
                  {p.code}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="text-[15px] font-bold text-[#F3F5F7]">{p.title}</div>
                  <div className="text-xs text-[#8A8F98]">{p.meta}</div>
                  <p className="mt-1 line-clamp-2 text-xs text-[#9CA3AF]">{p.desc}</p>
                  <button
                    disabled={busy}
                    onClick={() => handleSeedPack(p.id)}
                    className="mt-2 rounded-full border border-[#262626] bg-[#222630] px-3.5 py-1 text-xs font-medium text-[#F3F5F7]"
                  >
                    + Play
                  </button>
                </div>
              </div>
            ))}
          </div>
        )}

        {tab === "import" && (
          <div className="rounded-2xl border border-dashed border-[#2F80ED]/50 bg-[#181B22] p-6 text-center">
            <Upload className="mx-auto mb-2 h-8 w-8 text-[#2F80ED]" />
            <p className="text-sm font-semibold text-[#F3F5F7]">Import .statuspack or .zip</p>
            <p className="mt-1 text-xs text-[#8A8F98]">
              Loads a shared story world, cast, and routines cleanly into its own offline SQLite DB.
            </p>
            <input
              ref={fileRef}
              type="file"
              accept=".statuspack,.zip"
              className="hidden"
              onChange={(e) => handleImportFile(e.target.files?.[0])}
            />
            <button
              disabled={busy}
              onClick={() => fileRef.current?.click()}
              className="blue-pill mt-4 px-5 py-2 text-sm"
            >
              Choose File
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
