import { useEffect, useState } from "react";
import { Clock, Copy, FileText, Flag, GitBranch, Lightbulb, X } from "lucide-react";
import { api } from "../api";
import { CheckpointSheet } from "../components/CheckpointSheet";
import type { ArcStateView, ImageEngineStatus, LivingStoryDocs } from "../types";

export function ArcProgressScreen({
  onReloadStory,
}: {
  onReloadStory: () => Promise<void>;
}) {
  const [arc, setArc] = useState<ArcStateView | null>(null);
  const [imgStatus, setImgStatus] = useState<ImageEngineStatus | null>(null);
  const [showHint, setShowHint] = useState(true);
  const [showAllBeats, setShowAllBeats] = useState(false);
  const [showAltPaths, setShowAltPaths] = useState(false);
  const [showCheckpoints, setShowCheckpoints] = useState(false);
  const [showCinematic, setShowCinematic] = useState(false);
  const [docs, setDocs] = useState<LivingStoryDocs | null>(null);
  const [showDocs, setShowDocs] = useState(false);
  const [activeDocTab, setActiveDocTab] = useState<string>("mainstory.md");
  const [copied, setCopied] = useState(false);

  const openLivingDocs = async () => {
    try {
      const loaded = await api.getLivingStoryDocs();
      setDocs(loaded);
      setActiveDocTab("mainstory.md");
      setShowDocs(true);
    } catch {
      // Ignore if story unavailable
    }
  };

  const load = async () => {
    const [a, img] = await Promise.all([api.getArcState(), api.getImageEngineStatus()]);
    setArc(a);
    setImgStatus(img);
  };

  useEffect(() => {
    load().catch(() => {});
  }, []);

  if (!arc) {
    return (
      <div className="flex h-full items-center justify-center bg-[#101010] text-sm text-[#8A8F98]">
        Loading arc progress...
      </div>
    );
  }

  const beat = arc.current_beat;

  const copyPrompt = async () => {
    if (!beat.cinematic_prompt) return;
    try {
      await navigator.clipboard.writeText(beat.cinematic_prompt);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard unavailable in restricted WebView
    }
  };

  return (
    <div className="flex h-full flex-col bg-[#101010]">
      <header
        className="flex shrink-0 items-center justify-between px-4 pb-3"
        style={{ paddingTop: "calc(12px + var(--safe-top))" }}
      >
        <h1 className="text-[22px] font-bold text-[#F3F5F7]">Arc Progress</h1>
        <div className="flex items-center gap-1.5 rounded-full border border-[#262626] bg-[#181B22] px-3 py-1 text-xs tabular-nums text-[#9CA3AF]">
          <Clock className="h-3.5 w-3.5" />
          {arc.clock.display_label}
        </div>
      </header>

      <div className="scroll-area flex-1 space-y-5 px-4 pb-28">
        <div className="flex justify-end">
          <button
            type="button"
            onClick={openLivingDocs}
            className="flex items-center gap-1.5 rounded-full border border-[#262626] bg-[#181B22] px-3 py-1.5 text-[11px] font-semibold text-[#D1D5DB] active:scale-95"
          >
            <FileText className="h-3.5 w-3.5 text-[#60A5FA]" />
            Inspect Living Files (.md)
          </button>
        </div>

        {showHint && (
          <div className="flex items-center justify-between rounded-xl border border-[#2F80ED]/60 bg-[#2F80ED]/10 px-3.5 py-2.5 text-xs text-[#E5E7EB]">
            <div className="flex items-center gap-2">
              <Lightbulb className="h-4 w-4 shrink-0 text-[#60A5FA]" />
              <span>{arc.hint_text}</span>
            </div>
            <button onClick={() => setShowHint(false)} className="text-[#8A8F98]">
              <X className="h-4 w-4" />
            </button>
          </div>
        )}

        <section>
          <div className="mb-2 flex items-center justify-between">
            <div className="flex items-center gap-2">
              <span className="text-[15px] font-bold text-[#F3F5F7]">Your objective</span>
              <span className="rounded-full bg-[#22C55E]/20 px-2 py-0.5 text-[10px] font-semibold text-[#86EFAC]">
                Updated
              </span>
            </div>
            <div className="flex items-center gap-2">
              <div className="h-2 w-20 overflow-hidden rounded-full bg-[#222630]">
                <div
                  className="h-full rounded-full bg-[#2F80ED] transition-all"
                  style={{ width: `${beat.progress_pct}%` }}
                />
              </div>
              <span className="tabular-nums text-xs text-[#D1D5DB]">{beat.progress_pct}%</span>
            </div>
          </div>
          <div className="rounded-2xl border border-[#262626] bg-[#181B22] p-3.5 text-sm text-[#F3F5F7]">
            {beat.objective_text}
          </div>
        </section>

        <section>
          <div className="mb-3 flex items-center justify-between">
            <span className="text-[15px] font-bold text-[#F3F5F7]">Current beat</span>
            <button
              onClick={() => setShowAllBeats(true)}
              className="text-xs font-medium text-[#2F80ED]"
            >
              View all beats &rsaquo;
            </button>
          </div>

          <div className="relative mb-5 flex items-center justify-center py-2">
            <div className="w-full border-t-2 border-dashed border-[#2F80ED]/40" />
            <div className="absolute flex h-9 w-9 rotate-45 items-center justify-center rounded-md bg-[#2F80ED] shadow-[0_0_20px_rgba(47,128,237,0.5)]">
              <span className="-rotate-45 tabular-nums text-sm font-bold text-white">
                {beat.id}
              </span>
            </div>
          </div>

          <div className="overflow-hidden rounded-2xl border border-[#262626] bg-[#181B22]">
            <div className="relative flex h-44 items-end justify-between bg-gradient-to-br from-[#1E3A5F] via-[#172030] to-[#0D1016] p-4">
              <span className="rounded-full bg-black/50 px-2.5 py-1 text-[11px] font-medium text-[#E5E7EB]">
                {arc.clock.slot_name} · {arc.clock.weather}
              </span>
              {imgStatus && (
                <span className="rounded-full bg-black/50 px-2 py-0.5 text-[10px] text-[#9CA3AF]">
                  {imgStatus.sd_model_exists ? "SD Ready" : "SD Pending"}
                </span>
              )}
            </div>
            <div className="p-4">
              <div className="mb-1.5 flex items-center justify-between text-xs">
                <span className="flex items-center gap-1 text-[#9CA3AF]">
                  <Flag className="h-3.5 w-3.5" /> Beat {beat.id}
                </span>
                {beat.alt_paths.length > 0 && (
                  <button
                    onClick={() => setShowAltPaths(true)}
                    className="flex items-center gap-1 font-medium text-pink-400"
                  >
                    <GitBranch className="h-3.5 w-3.5" />
                    {beat.alt_paths.length} Alternate path
                  </button>
                )}
              </div>
              <h2 className="text-lg font-bold text-[#F3F5F7]">{beat.title}</h2>
              <p className="mt-1 text-xs leading-relaxed text-[#9CA3AF]">{beat.blurb}</p>
              <button
                onClick={() => setShowCinematic(true)}
                className="mt-4 w-full rounded-full border border-[#262626] bg-[#222630] py-2.5 text-sm font-semibold text-[#F3F5F7]"
              >
                View cinematic
              </button>
            </div>
          </div>
        </section>

        <section>
          <h3 className="mb-2 text-[15px] font-bold text-[#F3F5F7]">Story recap</h3>
          <div className="divide-y divide-[#262626] rounded-2xl border border-[#262626] bg-[#181B22] px-3.5">
            {arc.recap.length === 0 ? (
              <div className="py-4 text-xs text-[#8A8F98]">
                Your story will appear here as you progress.
              </div>
            ) : (
              arc.recap.map((r) => (
                <div key={r.id} className="py-3 text-xs leading-relaxed text-[#D1D5DB]">
                  <span className="tabular-nums font-semibold text-[#8A8F98]">
                    {r.game_time_label} —{" "}
                  </span>
                  {r.bullet_text}
                </div>
              ))
            )}
          </div>
        </section>
      </div>

      {showAltPaths && (
        <div className="fixed inset-0 z-50 flex items-end bg-black/75" onClick={() => setShowAltPaths(false)}>
          <div
            className="w-full space-y-3 rounded-t-3xl border-t border-[#262626] bg-[#181B22] p-5"
            style={{ paddingBottom: "calc(20px + var(--safe-bottom))" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <h3 className="text-base font-bold text-[#F3F5F7]">Alternate Paths</h3>
              <button onClick={() => setShowAltPaths(false)} className="text-[#8A8F98]">
                <X className="h-5 w-5" />
              </button>
            </div>
            {beat.alt_paths.map((ap) => (
              <div key={ap.id} className="rounded-2xl border border-[#262626] bg-[#101010] p-3.5">
                <div className="flex items-center justify-between">
                  <span className="text-sm font-semibold text-[#F3F5F7]">{ap.label}</span>
                  {ap.is_taken && (
                    <span className="rounded-full bg-pink-500/20 px-2 py-0.5 text-[10px] text-pink-300">
                      Taken
                    </span>
                  )}
                </div>
                <p className="mt-1 text-xs text-[#9CA3AF]">{ap.condition_hint}</p>
              </div>
            ))}
            <button
              onClick={() => {
                setShowAltPaths(false);
                setShowCheckpoints(true);
              }}
              className="blue-pill w-full py-2.5 text-sm"
            >
              Open Checkpoints &amp; Branching
            </button>
          </div>
        </div>
      )}

      {showAllBeats && (
        <div className="fixed inset-0 z-50 flex items-end bg-black/75" onClick={() => setShowAllBeats(false)}>
          <div
            className="max-h-[80vh] w-full rounded-t-3xl border-t border-[#262626] bg-[#181B22] p-5"
            style={{ paddingBottom: "calc(20px + var(--safe-bottom))" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="mb-3 flex items-center justify-between">
              <h3 className="text-base font-bold text-[#F3F5F7]">All Story Beats</h3>
              <button onClick={() => setShowAllBeats(false)} className="text-[#8A8F98]">
                <X className="h-5 w-5" />
              </button>
            </div>
            <div className="space-y-2.5">
              {arc.all_beats.map((b) => (
                <div
                  key={b.id}
                  className={`rounded-2xl border p-3.5 ${
                    b.status === "active"
                      ? "border-[#2F80ED] bg-[#2F80ED]/10"
                      : "border-[#262626] bg-[#101010]"
                  }`}
                >
                  <div className="flex items-center justify-between text-xs">
                    <span className="font-bold text-[#F3F5F7]">
                      Beat {b.id}: {b.title}
                    </span>
                    <span className="text-[10px] uppercase text-[#8A8F98]">
                      {b.status} · {b.progress_pct}%
                    </span>
                  </div>
                  <p className="mt-1 text-xs text-[#9CA3AF]">{b.objective_text}</p>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {showCinematic && (
        <div
          className="fixed inset-0 z-50 flex flex-col justify-between bg-gradient-to-b from-[#17253B] via-[#0F131A] to-[#08090C] p-6"
          onClick={() => setShowCinematic(false)}
        >
          <div className="flex justify-end" style={{ paddingTop: "var(--safe-top)" }}>
            <button className="rounded-full bg-black/50 p-2 text-white">
              <X className="h-5 w-5" />
            </button>
          </div>
          <div style={{ paddingBottom: "var(--safe-bottom)" }} onClick={(e) => e.stopPropagation()}>
            <span className="text-xs font-semibold uppercase tracking-widest text-[#60A5FA]">
              Beat {beat.id} · {arc.clock.display_label}
            </span>
            <h2 className="mt-1 text-2xl font-bold text-white">{beat.title}</h2>
            <p className="mt-2 text-sm leading-relaxed text-[#D1D5DB]">{beat.blurb}</p>
            {beat.cinematic_prompt && (
              <div className="mt-4 rounded-2xl border border-white/10 bg-black/40 p-3">
                <div className="mb-1 flex items-center justify-between text-[10px] uppercase text-[#9CA3AF]">
                  <span>Compiled SD 1.5 Prompt</span>
                  <button
                    onClick={copyPrompt}
                    className="flex items-center gap-1 text-[#60A5FA]"
                  >
                    <Copy className="h-3 w-3" /> {copied ? "Copied" : "Copy"}
                  </button>
                </div>
                <p className="text-xs text-[#E5E7EB]">{beat.cinematic_prompt}</p>
              </div>
            )}
            {imgStatus && (
              <p className="mt-3 text-[11px] text-[#9CA3AF]">{imgStatus.note}</p>
            )}
          </div>
        </div>
      )}

      {showDocs && docs && (
        <div
          className="fixed inset-0 z-50 flex items-end bg-black/75"
          onClick={() => setShowDocs(false)}
        >
          <div
            className="flex max-h-[82vh] w-full flex-col rounded-t-3xl border-t border-[#262626] bg-[#14171D]"
            style={{ paddingBottom: "calc(16px + var(--safe-bottom))" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-[#262626] px-4 py-3">
              <h3 className="text-sm font-bold text-[#F3F5F7]">Living Story Files</h3>
              <button onClick={() => setShowDocs(false)} className="text-[#8A8F98]">
                <X className="h-5 w-5" />
              </button>
            </div>
            <div className="flex gap-1.5 overflow-x-auto border-b border-[#262626] px-4 py-2">
              {["mainstory.md", "relationships.md", ...docs.character_files.map((c) => c.name)].map(
                (tabName) => (
                  <button
                    key={tabName}
                    type="button"
                    onClick={() => setActiveDocTab(tabName)}
                    className={`shrink-0 rounded-full px-3 py-1 text-[11px] font-medium ${
                      activeDocTab === tabName
                        ? "bg-[#2F80ED] text-white"
                        : "border border-[#262626] bg-[#101010] text-[#9CA3AF]"
                    }`}
                  >
                    {tabName}
                  </button>
                )
              )}
            </div>
            <pre className="scroll-area flex-1 whitespace-pre-wrap break-words px-4 py-3 font-mono text-[11px] leading-relaxed text-[#D1D5DB]">
              {activeDocTab === "mainstory.md"
                ? docs.mainstory_md
                : activeDocTab === "relationships.md"
                ? docs.relationships_md
                : docs.character_files.find((c) => c.name === activeDocTab)?.content ?? ""}
            </pre>
          </div>
        </div>
      )}

      {showCheckpoints && (
        <CheckpointSheet
          onClose={() => setShowCheckpoints(false)}
          onRestored={async () => {
            setShowCheckpoints(false);
            await load();
            await onReloadStory();
          }}
          onUndone={async () => {
            setShowCheckpoints(false);
            await load();
          }}
        />
      )}
    </div>
  );
}
