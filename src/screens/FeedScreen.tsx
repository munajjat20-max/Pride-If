import { useEffect, useRef, useState } from "react";
import {
  Bookmark,
  CalendarClock,
  Dices,
  Heart,
  LogOut,
  MessageCircle,
  Moon,
  Plus,
  Repeat2,
  Send,
  Sparkles,
  Sun,
  Undo2,
  X,
} from "lucide-react";
import { api, formatCount, formatEngineLabel, renderTextWithMentions } from "../api";
import { Avatar, VerifiedBadge } from "../components/Avatar";
import { CheckpointSheet } from "../components/CheckpointSheet";
import { TimeControlSheet } from "../components/TimeControlSheet";
import type { ActiveScenarioView, ClockState, PostView, ProposeEventResult, StorySummary } from "../types";

export function FeedScreen({
  story,
  focusPostId,
  onFocusHandled,
  onExitHome,
  onStoryUpdated,
  onOpenNpcProfile,
}: {
  story: StorySummary;
  focusPostId?: number | null;
  onFocusHandled?: () => void;
  onExitHome: () => void;
  onStoryUpdated: () => Promise<void>;
  onOpenNpcProfile: (charId: string) => void;
}) {
  const [posts, setPosts] = useState<PostView[]>([]);
  const [clock, setClock] = useState<ClockState>(story.clock);
  const [scenario, setScenario] = useState<ActiveScenarioView | null>(null);
  const [hint, setHint] = useState<string | null>(null);
  const [showTime, setShowTime] = useState(false);
  const [showCheckpoints, setShowCheckpoints] = useState(false);
  const [showCompose, setShowCompose] = useState(false);
  const [showEvent, setShowEvent] = useState(false);
  const [activePost, setActivePost] = useState<PostView | null>(null);
  const [draft, setDraft] = useState("");
  const [eventTitle, setEventTitle] = useState("");
  const [eventDraft, setEventDraft] = useState("");
  const [eventWhen, setEventWhen] = useState<"now" | "later_today" | "tomorrow">("now");
  const [lastVerdict, setLastVerdict] = useState<ProposeEventResult | null>(null);
  const [replyDraft, setReplyDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  const load = async () => {
    const [feed, c, arc, scen] = await Promise.all([
      api.getFeed(40),
      api.getClock(),
      api.getArcState(),
      api.getActiveScenario().catch(() => null),
    ]);
    setPosts(feed);
    setClock(c);
    setHint(arc.hint_text);
    if (scen) setScenario(scen);
  };

  useEffect(() => {
    load().catch(() => {});
    return () => {
      if (toastTimerRef.current) window.clearTimeout(toastTimerRef.current);
    };
  }, [story.id]);

  useEffect(() => {
    if (focusPostId && posts.length > 0) {
      const target = posts.find((p) => p.id === focusPostId);
      if (target) {
        setActivePost(target);
        onFocusHandled?.();
      }
    }
  }, [focusPostId, posts]);

  const showToast = (msg: string) => {
    setToast(msg);
    if (toastTimerRef.current) window.clearTimeout(toastTimerRef.current);
    toastTimerRef.current = window.setTimeout(() => setToast(null), 3000);
  };

  const handlePost = async () => {
    if (!draft.trim()) return;
    setBusy(true);
    try {
      const res = await api.createPost(draft.trim());
      setDraft("");
      setShowCompose(false);
      await load();
      await onStoryUpdated();
      const beatNote = res.beat_advanced_to ? ` · Beat ${res.beat_advanced_to}!` : "";
      showToast(`Posted · +15m (${formatEngineLabel(res.engine_source)})${beatNote}`);
    } finally {
      setBusy(false);
    }
  };

  const handleEvent = async () => {
    setBusy(true);
    try {
      if (eventTitle.trim()) {
        const res = await api.proposeUserEvent(
          eventTitle.trim(),
          eventDraft.trim() || eventTitle.trim(),
          eventWhen
        );
        setLastVerdict(res);
        setEventTitle("");
        setEventDraft("");
        setShowEvent(false);
        await load();
        await onStoryUpdated();
        const tag =
          res.verdict === "pivoted"
            ? `Pivoted (${res.pivoted_count} updated)`
            : res.verdict === "adapted"
            ? "Adapted"
            : "Accepted";
        showToast(`${tag} (${formatEngineLabel(res.engine_source)}): ${res.final_title} — ${res.director_note}`);
      } else {
        const res = await api.triggerEvent(eventDraft.trim() || undefined);
        setEventDraft("");
        setShowEvent(false);
        await load();
        await onStoryUpdated();
        const beatNote = res.beat_advanced_to ? ` · Beat ${res.beat_advanced_to}!` : "";
        showToast(`Event · +90m (${formatEngineLabel(res.engine_source)})${beatNote}`);
      }
    } finally {
      setBusy(false);
    }
  };

  const handleReply = async (postId: number) => {
    if (!replyDraft.trim()) return;
    setBusy(true);
    try {
      const res = await api.replyPost(postId, replyDraft.trim());
      setReplyDraft("");
      const updatedFeed = await api.getFeed(40);
      setPosts(updatedFeed);
      const found = updatedFeed.find((p) => p.id === postId) ?? null;
      setActivePost(found);
      await onStoryUpdated();
      setClock(await api.getClock());
      if (res.beat_advanced_to) {
        showToast(`Beat ${res.beat_advanced_to} unlocked!`);
      } else if (res.npc_followup) {
        showToast(`${res.npc_followup.author_name} replied (${formatEngineLabel(res.engine_source)})`);
      }
    } finally {
      setBusy(false);
    }
  };

  const handleAdvance = async (minutes: number, mode?: string) => {
    setBusy(true);
    try {
      const res = await api.advanceTime(minutes, mode);
      setClock(res.clock);
      setShowTime(false);
      await load();
      await onStoryUpdated();
      const notes = [];
      if (res.delivered_pending_replies > 0) notes.push(`${res.delivered_pending_replies} DM reply`);
      if (res.fired_events.length > 0) notes.push(`Event: ${res.fired_events[0]}`);
      if (res.consolidated_reflections > 0) notes.push(`${res.consolidated_reflections} reflections`);
      showToast(notes.length ? notes.join(" · ") : `Now ${res.clock.display_label}`);
    } finally {
      setBusy(false);
    }
  };

  const ClockIcon = clock.hour >= 20 || clock.hour < 6 ? Moon : Sun;

  return (
    <div className="relative flex h-full flex-col bg-[#101010]">
      <header
        className="flex shrink-0 items-center justify-between gap-2 border-b border-[#262626] px-4 pb-2.5"
        style={{ paddingTop: "calc(10px + var(--safe-top))" }}
      >
        <button
          onClick={() => setShowTime(true)}
          className="flex items-center gap-1.5 rounded-full border border-[#262626] bg-[#181B22] px-3 py-1.5 text-xs font-medium text-[#F3F5F7]"
        >
          <ClockIcon className="h-3.5 w-3.5 text-[#FACC15]" />
          <span className="tabular-nums">{clock.display_label}</span>
        </button>
        <span className="truncate text-xs font-semibold text-[#8A8F98]">{story.title}</span>
        <div className="flex items-center gap-1">
          <button
            onClick={() => setShowCheckpoints(true)}
            className="rounded-full p-2 text-[#8A8F98] hover:text-[#F3F5F7]"
            aria-label="Checkpoints"
          >
            <Undo2 className="h-4 w-4" />
          </button>
          <button
            onClick={onExitHome}
            className="rounded-full p-2 text-[#8A8F98] hover:text-[#F3F5F7]"
            aria-label="Exit to hub"
          >
            <LogOut className="h-4 w-4" />
          </button>
        </div>
      </header>

      {toast && (
        <div className="pointer-events-none absolute left-1/2 top-16 z-40 -translate-x-1/2 rounded-full bg-[#2F80ED] px-4 py-1.5 text-xs font-semibold text-white shadow-lg">
          {toast}
        </div>
      )}

      <div className="scroll-area flex-1 pb-32">
        {/* Dynamic Active Scenario & 10-Day Timeline Banner */}
        {scenario && (
          <section className="mx-4 mt-3 space-y-2 rounded-3xl border border-[#24262D] bg-gradient-to-br from-[#171B24] to-[#13151B] p-3.5">
            <div className="flex items-start justify-between gap-2">
              <div className="min-w-0">
                <div className="flex items-center gap-1.5 text-[10px] font-bold uppercase tracking-wider text-[#60A5FA]">
                  <Sparkles className="h-3 w-3" />
                  Active Scenario · Day {scenario.clock.game_day}
                </div>
                <div className="mt-0.5 truncate text-sm font-bold text-[#F3F5F7]">
                  {scenario.active_event?.title || scenario.active_beat_title}
                </div>
                <p className="mt-0.5 line-clamp-2 text-xs leading-relaxed text-[#9CA3AF]">
                  {scenario.active_event?.description || scenario.active_beat_objective}
                </p>
              </div>
              <button
                type="button"
                onClick={() => setShowEvent(true)}
                className="flex shrink-0 items-center gap-1 rounded-full bg-[#2F80ED]/15 px-2.5 py-1.5 text-[11px] font-semibold text-[#60A5FA] active:scale-95"
              >
                <Plus className="h-3.5 w-3.5" /> Event
              </button>
            </div>

            {scenario.upcoming_events.length > 0 && (
              <div className="flex items-center gap-2 rounded-2xl border border-[#22252E] bg-[#101217] px-3 py-2 text-[11px]">
                <CalendarClock className="h-3.5 w-3.5 shrink-0 text-[#FACC15]" />
                <span className="truncate text-[#D1D5DB]">
                  <span className="font-semibold text-[#F3F5F7]">Next:</span>{" "}
                  {scenario.upcoming_events[0].title}
                </span>
                <span className="ml-auto shrink-0 tabular-nums text-[10px] text-[#8A8F98]">
                  {scenario.upcoming_events[0].trigger_label}
                </span>
              </div>
            )}

            {lastVerdict && (
              <div className="flex items-center justify-between gap-2 rounded-xl border border-[#2F80ED]/30 bg-[#2F80ED]/10 px-3 py-1.5 text-[11px] text-[#BFDBFE]">
                <span className="truncate">
                  <strong className="uppercase">{lastVerdict.verdict}:</strong> {lastVerdict.director_note}
                </span>
                <button onClick={() => setLastVerdict(null)} className="shrink-0 text-[#93C5FD]">
                  <X className="h-3.5 w-3.5" />
                </button>
              </div>
            )}
          </section>
        )}

        {hint && (
          <div className="mx-4 my-3 flex items-center justify-between rounded-xl border border-[#262626] bg-[#181B22] px-3.5 py-2 text-xs text-[#9CA3AF]">
            <span>{hint}</span>
            <button onClick={() => setHint(null)} className="ml-2 text-[#8A8F98]">
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        )}

        <div className="divide-y divide-[#262626]">
          {posts.map((p) => (
            <article key={p.id} className="px-4 py-3.5">
              <div className="flex gap-3">
                <div className="flex flex-col items-center">
                  <button onClick={() => onOpenNpcProfile(p.author_id)}>
                    <Avatar name={p.author_name} size={40} />
                  </button>
                  {p.latest_reply && (
                    <div className="my-1.5 w-[2px] flex-1 rounded-full bg-[#33363D]" />
                  )}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex min-w-0 items-center gap-1.5">
                      <button
                        onClick={() => onOpenNpcProfile(p.author_id)}
                        className="truncate text-[14px] font-bold text-[#F3F5F7]"
                      >
                        {p.author_name}
                      </button>
                      {p.author_verified && <VerifiedBadge />}
                      <span className="truncate text-xs text-[#8A8F98]">
                        @{p.author_handle} · {p.relative_label}
                      </span>
                    </div>
                    {p.is_gossip_post && (
                      <span className="rounded-full bg-purple-500/20 px-2 py-0.5 text-[10px] font-medium text-purple-300">
                        event
                      </span>
                    )}
                  </div>

                  <p
                    onClick={() => setActivePost(p)}
                    className="mt-1 whitespace-pre-wrap text-[14px] leading-snug text-[#F3F5F7]"
                  >
                    {renderTextWithMentions(p.content).map((seg, i) =>
                      seg.mention ? (
                        <span key={i} className="font-medium text-[#2F80ED]">
                          {seg.text}
                        </span>
                      ) : (
                        <span key={i}>{seg.text}</span>
                      )
                    )}
                  </p>

                  <div className="mt-2.5 flex items-center justify-between pr-2 text-xs text-[#8A8F98]">
                    <div className="flex items-center gap-5">
                      <button
                        onClick={async () => {
                          await api.toggleLike(p.id);
                          setPosts(await api.getFeed(40));
                        }}
                        className={`flex items-center gap-1.5 ${p.is_player_liked ? "text-rose-500" : ""}`}
                      >
                        <Heart className={`h-4 w-4 ${p.is_player_liked ? "fill-rose-500" : ""}`} />
                        <span className="tabular-nums">{formatCount(p.likes_count)}</span>
                      </button>
                      <button onClick={() => setActivePost(p)} className="flex items-center gap-1.5">
                        <MessageCircle className="h-4 w-4" />
                        <span className="tabular-nums">{p.reply_count}</span>
                      </button>
                      <button
                        onClick={async () => {
                          await api.toggleRepost(p.id);
                          setPosts(await api.getFeed(40));
                        }}
                        className={`flex items-center gap-1.5 ${p.is_player_reposted ? "text-[#22C55E]" : ""}`}
                      >
                        <Repeat2 className="h-4 w-4" />
                        <span className="tabular-nums">{formatCount(p.reposts_count)}</span>
                      </button>
                    </div>
                    <button
                      onClick={async () => {
                        await api.toggleBookmark(p.id);
                        setPosts(await api.getFeed(40));
                      }}
                      className={p.is_bookmarked ? "text-[#2F80ED]" : ""}
                    >
                      <Bookmark className={`h-4 w-4 ${p.is_bookmarked ? "fill-[#2F80ED]" : ""}`} />
                    </button>
                  </div>
                </div>
              </div>

              {p.latest_reply && (
                <button
                  onClick={() => setActivePost(p)}
                  className="mt-1.5 flex w-full items-center gap-2.5 pl-[7px] text-left"
                >
                  <Avatar name={p.latest_reply.author_name} size={26} />
                  <p className="truncate text-[13px] text-[#D1D5DB]">
                    <span className="font-semibold text-[#F3F5F7]">
                      {p.latest_reply.author_name}:{" "}
                    </span>
                    {p.latest_reply.content}
                  </p>
                </button>
              )}
            </article>
          ))}
        </div>
      </div>

      {/* Floating Event pill + Compose "+" */}
      <div className="pointer-events-none fixed bottom-20 right-4 z-30 flex items-center gap-2.5">
        <button
          onClick={() => setShowEvent(true)}
          className="blue-pill pointer-events-auto flex items-center gap-1.5 px-4 py-2.5 text-sm"
        >
          <Dices className="h-4 w-4" />
          Event
        </button>
        <button
          onClick={() => setShowCompose(true)}
          className="blue-pill pointer-events-auto flex h-12 w-12 items-center justify-center"
          aria-label="New post"
        >
          <Plus className="h-6 w-6" />
        </button>
      </div>

      {showTime && (
        <TimeControlSheet
          clock={clock}
          busy={busy}
          onClose={() => setShowTime(false)}
          onAdvance={handleAdvance}
          onSleep={() => handleAdvance(0, "sleep")}
        />
      )}

      {showCheckpoints && (
        <CheckpointSheet
          onClose={() => setShowCheckpoints(false)}
          onRestored={async () => {
            setShowCheckpoints(false);
            await load();
            await onStoryUpdated();
            showToast("Checkpoint restored");
          }}
          onUndone={async (msg) => {
            setShowCheckpoints(false);
            await load();
            showToast(msg);
          }}
        />
      )}

      {showCompose && (
        <div className="fixed inset-0 z-50 flex items-end bg-black/75" onClick={() => setShowCompose(false)}>
          <div
            className="w-full rounded-t-3xl border-t border-[#262626] bg-[#181B22] p-5"
            style={{ paddingBottom: "calc(20px + var(--safe-bottom))" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="mb-3 flex items-center justify-between">
              <h3 className="text-base font-bold text-[#F3F5F7]">New Post (+15 min)</h3>
              <button onClick={() => setShowCompose(false)} className="text-[#8A8F98]">
                <X className="h-5 w-5" />
              </button>
            </div>
            <textarea
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              rows={3}
              autoFocus
              placeholder="What's happening on the timeline?"
              className="w-full resize-none rounded-2xl border border-[#262626] bg-[#101010] p-3.5 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
            />
            <button
              disabled={busy || !draft.trim()}
              onClick={handlePost}
              className="blue-pill mt-3 w-full py-3 text-sm"
            >
              Post to timeline
            </button>
          </div>
        </div>
      )}

      {showEvent && (
        <div className="fixed inset-0 z-50 flex items-end bg-black/75" onClick={() => setShowEvent(false)}>
          <div
            className="w-full rounded-t-3xl border-t border-[#262626] bg-[#181B22] p-5 space-y-3"
            style={{ paddingBottom: "calc(20px + var(--safe-bottom))" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <h3 className="text-base font-bold text-[#F3F5F7]">Add Story Event</h3>
              <button onClick={() => setShowEvent(false)} className="text-[#8A8F98]">
                <X className="h-5 w-5" />
              </button>
            </div>
            <p className="text-xs text-[#8A8F98]">
              Propose an event — the AI Director checks if it fits or pivots your 10-day story script to follow your flow. Leave blank for a random beat.
            </p>
            <input
              value={eventTitle}
              onChange={(e) => setEventTitle(e.target.value)}
              placeholder="Event title (e.g. Midnight Rooftop Party)"
              className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3.5 py-2.5 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
            />
            <textarea
              value={eventDraft}
              onChange={(e) => setEventDraft(e.target.value)}
              rows={2}
              placeholder="What happens? (optional details)"
              className="w-full resize-none rounded-xl border border-[#262626] bg-[#101010] px-3.5 py-2.5 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
            />
            {eventTitle.trim() && (
              <div className="grid grid-cols-3 gap-1.5">
                {(
                  [
                    { id: "now", label: "Right now" },
                    { id: "later_today", label: "Later today" },
                    { id: "tomorrow", label: "Tomorrow" },
                  ] as const
                ).map((opt) => (
                  <button
                    key={opt.id}
                    type="button"
                    onClick={() => setEventWhen(opt.id)}
                    className={`rounded-full py-2 text-[11px] font-semibold ${
                      eventWhen === opt.id
                        ? "bg-[#2F80ED] text-white"
                        : "border border-[#262626] bg-[#101010] text-[#9CA3AF]"
                    }`}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            )}
            <button
              disabled={busy}
              onClick={handleEvent}
              className="blue-pill w-full py-3 text-sm"
            >
              {busy
                ? "AI Director evaluating..."
                : eventTitle.trim()
                ? "Add & Reconcile with Story"
                : "Run Random Drama Beat (+90 min)"}
            </button>
          </div>
        </div>
      )}

      {activePost && (
        <div className="fixed inset-0 z-50 flex items-end bg-black/75" onClick={() => setActivePost(null)}>
          <div
            className="flex max-h-[82vh] w-full flex-col rounded-t-3xl border-t border-[#262626] bg-[#14171D]"
            style={{ paddingBottom: "calc(12px + var(--safe-bottom))" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-[#262626] px-4 py-3">
              <h3 className="text-sm font-bold text-[#F3F5F7]">Thread</h3>
              <button onClick={() => setActivePost(null)} className="text-[#8A8F98]">
                <X className="h-5 w-5" />
              </button>
            </div>
            <div className="scroll-area flex-1 divide-y divide-[#262626] px-4">
              <div className="py-3.5">
                <div className="flex items-center gap-2.5">
                  <Avatar name={activePost.author_name} size={36} />
                  <div>
                    <div className="flex items-center gap-1 text-sm font-bold text-[#F3F5F7]">
                      {activePost.author_name}
                      {activePost.author_verified && <VerifiedBadge />}
                    </div>
                    <div className="text-[11px] text-[#8A8F98]">
                      @{activePost.author_handle} · {activePost.game_time_label}
                    </div>
                  </div>
                </div>
                <p className="mt-2 text-sm text-[#F3F5F7]">{activePost.content}</p>
              </div>
              {activePost.replies.map((r) => (
                <div key={r.id} className="flex gap-2.5 py-3">
                  <Avatar name={r.author_name} size={30} />
                  <div>
                    <div className="flex items-center gap-1.5 text-xs">
                      <span className="font-bold text-[#F3F5F7]">{r.author_name}</span>
                      <span className="text-[#8A8F98]">{r.game_time_label}</span>
                    </div>
                    <p className="mt-0.5 text-[13px] text-[#D1D5DB]">{r.content}</p>
                  </div>
                </div>
              ))}
            </div>
            <div className="flex gap-2 border-t border-[#262626] px-4 pt-3">
              <input
                value={replyDraft}
                onChange={(e) => setReplyDraft(e.target.value)}
                placeholder={`Reply to ${activePost.author_name}...`}
                className="flex-1 rounded-full border border-[#262626] bg-[#101010] px-4 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
              />
              <button
                disabled={busy || !replyDraft.trim()}
                onClick={() => handleReply(activePost.id)}
                className="blue-pill flex h-10 w-10 items-center justify-center"
              >
                <Send className="h-4 w-4" />
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
