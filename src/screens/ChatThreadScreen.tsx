import { useEffect, useRef, useState } from "react";
import { ArrowLeft, Brain, Dices, Info, Send } from "lucide-react";
import { api, formatEngineLabel } from "../api";
import { Avatar, VerifiedBadge } from "../components/Avatar";
import { MemoryInspectorDrawer } from "../components/MemoryInspectorDrawer";
import { TimeControlSheet } from "../components/TimeControlSheet";
import type { CharacterView, ClockState, DmMessageView } from "../types";

export function ChatThreadScreen({
  threadId,
  npcId,
  npcName,
  onBack,
  onOpenNpcProfile,
  onStoryUpdated,
}: {
  threadId: string;
  npcId: string;
  npcName: string;
  onBack: () => void;
  onOpenNpcProfile: (charId: string) => void;
  onStoryUpdated: () => Promise<void>;
}) {
  const [messages, setMessages] = useState<DmMessageView[]>([]);
  const [npc, setNpc] = useState<CharacterView | null>(null);
  const [clock, setClock] = useState<ClockState | null>(null);
  const [draft, setDraft] = useState("");
  const [sending, setSending] = useState(false);
  const [pendingText, setPendingText] = useState<string | null>(null);
  const [lastEngine, setLastEngine] = useState<string | null>(null);
  const [viewportH, setViewportH] = useState<number | null>(null);
  const [statusNote, setStatusNote] = useState<string | null>(null);
  const [showMemory, setShowMemory] = useState(false);
  const [showTime, setShowTime] = useState(false);
  const endRef = useRef<HTMLDivElement | null>(null);

  const load = async () => {
    const [msgs, prof, c] = await Promise.all([
      api.getDmMessages(threadId),
      api.getProfile(npcId),
      api.getClock(),
    ]);
    setMessages(msgs);
    setNpc(prof.character);
    setClock(c);
  };

  useEffect(() => {
    load().catch(() => {});
  }, [threadId, npcId]);

  useEffect(() => {
    const vv = window.visualViewport;
    if (!vv) return;
    const sync = () => {
      setViewportH(Math.round(vv.height));
      // Keep top pinned at 0 so the chat header never pans off-screen when Android keyboard opens
      window.scrollTo(0, 0);
      requestAnimationFrame(() => endRef.current?.scrollIntoView({ behavior: "auto" }));
    };
    sync();
    vv.addEventListener("resize", sync);
    vv.addEventListener("scroll", sync);
    return () => {
      vv.removeEventListener("resize", sync);
      vv.removeEventListener("scroll", sync);
    };
  }, []);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages.length, sending, pendingText]);

  const handleSend = async () => {
    const text = draft.trim();
    if (!text || sending) return;
    setDraft("");
    setPendingText(text);
    setSending(true);
    setStatusNote(null);
    try {
      const res = await api.sendDm(threadId, text);
      setClock(res.clock);
      setLastEngine(res.engine_source);
      const notes: string[] = [];
      if (res.npc_status_note) notes.push(res.npc_status_note);
      if (res.engine_source === "http_fallback") notes.push("HTTP unreachable — replied via Offline Sim");
      else if (res.engine_source === "local_http" || res.engine_source === "embedded_gguf") {
        notes.push(`via ${formatEngineLabel(res.engine_source)}`);
      }
      if (res.beat_advanced_to) notes.push(`Beat ${res.beat_advanced_to} unlocked!`);
      setStatusNote(notes.length > 0 ? notes.join(" · ") : null);
      await load();
      setPendingText(null);
      await onStoryUpdated();
    } catch (e) {
      setStatusNote(String(e));
      setPendingText(null);
    } finally {
      setSending(false);
    }
  };

  const handleAdvance = async (minutes: number, mode?: string) => {
    setSending(true);
    try {
      const res = await api.advanceTime(minutes, mode);
      setClock(res.clock);
      setShowTime(false);
      await load();
      await onStoryUpdated();
    } finally {
      setSending(false);
    }
  };

  let lastDateHeader = "";

  return (
    <div
      className="fixed inset-x-0 top-0 flex flex-col overflow-hidden bg-[#101010]"
      style={{ height: viewportH ? `${viewportH}px` : "100dvh" }}
    >
      <header
        className="flex shrink-0 items-center justify-between border-b border-[#262626] px-3 pb-2.5"
        style={{ paddingTop: "calc(10px + var(--safe-top))" }}
      >
        <div className="flex min-w-0 items-center gap-2.5">
          <button onClick={onBack} className="rounded-full p-1 text-[#F3F5F7]">
            <ArrowLeft className="h-5 w-5" />
          </button>
          <button
            onClick={() => onOpenNpcProfile(npcId)}
            className="flex min-w-0 items-center gap-2.5 text-left"
          >
            <Avatar name={npcName} size={38} availability={npc?.availability} />
            <div className="min-w-0">
              <div className="flex items-center gap-1">
                <span className="truncate text-sm font-bold text-[#F3F5F7]">{npcName}</span>
                <VerifiedBadge />
                {lastEngine && (
                  <span className="ml-1 rounded-full bg-[#1C2029] px-1.5 py-0.5 text-[9px] font-semibold uppercase tracking-wide text-[#9CA3AF]">
                    {formatEngineLabel(lastEngine)}
                  </span>
                )}
              </div>
              <div className="truncate text-[11px] tabular-nums text-[#8A8F98]">
                {npc?.availability === "asleep"
                  ? `Asleep until ${npc.next_change_time}`
                  : npc?.availability === "busy"
                  ? `${npc.activity} · ${clock?.short_time ?? ""}`
                  : `Online · ${clock?.display_label ?? ""}`}
              </div>
            </div>
          </button>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            onClick={() => setShowMemory(true)}
            className="flex h-9 w-9 items-center justify-center rounded-full border border-[#262626] bg-[#181B22] text-[#F3F5F7]"
            aria-label="Inspect memories"
          >
            <Brain className="h-4 w-4 text-[#2F80ED]" />
          </button>
          <button
            onClick={() => onOpenNpcProfile(npcId)}
            className="flex h-9 w-9 items-center justify-center rounded-full border border-[#262626] bg-[#181B22] text-[#F3F5F7]"
            aria-label="NPC Info"
          >
            <Info className="h-4 w-4" />
          </button>
        </div>
      </header>

      <div className="scroll-area flex-1 space-y-2.5 px-4 py-4">
        {messages.map((m) => {
          const showDate = m.date_header !== lastDateHeader;
          lastDateHeader = m.date_header;
          return (
            <div key={m.id}>
              {showDate && (
                <div className="my-3 flex justify-center">
                  <span className="rounded-full bg-[#181B22] px-3 py-1 text-[11px] font-medium text-[#8A8F98]">
                    {m.date_header}
                  </span>
                </div>
              )}

              <div className={`flex flex-col ${m.is_player ? "items-end" : "items-start"}`}>
                <div
                  className={`max-w-[82%] rounded-[18px] px-3.5 py-2.5 text-[14px] leading-snug ${
                    m.is_player
                      ? "rounded-br-[6px] bg-[#0A84FF] text-white shadow-sm"
                      : "rounded-bl-[6px] bg-[#26262A] text-[#F3F5F7]"
                  }`}
                >
                  {m.content}
                </div>
                <span className="mt-1 px-1 tabular-nums text-[10px] text-[#8A8F98]">
                  {m.short_time}
                  {m.is_player ? ` · ${m.delivery_state}` : ""}
                </span>
              </div>

              {m.memory_saved_label && (
                <button
                  onClick={() => setShowMemory(true)}
                  className="my-3 flex w-full items-center justify-center gap-2 text-[11px] italic text-[#8A8F98]"
                >
                  <span className="h-[1px] flex-1 bg-[#262626]" />
                  <Brain className="h-3 w-3 text-[#2F80ED]" />
                  <span>{m.memory_saved_label}</span>
                  <span className="h-[1px] flex-1 bg-[#262626]" />
                </button>
              )}
            </div>
          );
        })}

        {pendingText && (
          <div className="msg-pop flex flex-col items-end">
            <div className="max-w-[82%] rounded-[20px] rounded-br-[6px] bg-[#0A84FF] px-3.5 py-2.5 text-[14px] leading-snug text-white shadow-sm">
              {pendingText}
            </div>
            <span className="mt-1 px-1 text-[10px] text-[#8A8F98]">Delivered</span>
          </div>
        )}

        {sending && (
          <div className="msg-pop flex items-end gap-2">
            <Avatar name={npcName} size={26} />
            <div className="flex items-center gap-1.5 rounded-[20px] rounded-bl-[6px] bg-[#26262A] px-4 py-3">
              <span className="typing-dot h-2 w-2 rounded-full bg-[#9CA3AF]" />
              <span className="typing-dot h-2 w-2 rounded-full bg-[#9CA3AF] [animation-delay:160ms]" />
              <span className="typing-dot h-2 w-2 rounded-full bg-[#9CA3AF] [animation-delay:320ms]" />
            </div>
          </div>
        )}

        {statusNote && (
          <div className="mx-auto mt-2 max-w-xs rounded-xl border border-[#262626] bg-[#181B22] px-3 py-2 text-center text-[11px] text-[#9CA3AF]">
            <div>{statusNote}</div>
            {npc?.availability === "asleep" && (
              <div className="mt-2 flex justify-center gap-2">
                <button
                  onClick={() => handleAdvance(30)}
                  className="rounded-full border border-[#262626] bg-[#222630] px-3 py-1 text-[10px] font-medium text-[#F3F5F7]"
                >
                  Wait +30m
                </button>
                <button
                  onClick={() => handleAdvance(0, "sleep")}
                  className="rounded-full bg-[#2F80ED] px-3 py-1 text-[10px] font-semibold text-white"
                >
                  Sleep → 08:00
                </button>
              </div>
            )}
          </div>
        )}
        <div ref={endRef} />
      </div>

      <footer
        className="flex shrink-0 items-center gap-2 border-t border-[#262626] bg-[#101010] px-3 pt-2.5"
        style={{ paddingBottom: "calc(10px + var(--safe-bottom))" }}
      >
        <input
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              handleSend();
            }
          }}
          placeholder={`Message ${npcName}...`}
          className="flex-1 rounded-full border border-[#262626] bg-[#181B22] px-4 py-2.5 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
        />
        <button
          onClick={() => setShowTime(true)}
          className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full border border-[#262626] bg-[#181B22] text-[#9CA3AF]"
          aria-label="Advance time"
        >
          <Dices className="h-4 w-4" />
        </button>
        <button
          disabled={sending || !draft.trim()}
          onClick={handleSend}
          className="blue-pill flex h-10 w-10 shrink-0 items-center justify-center"
          aria-label="Send"
        >
          <Send className="h-4 w-4" />
        </button>
      </footer>

      {showMemory && (
        <MemoryInspectorDrawer
          charId={npcId}
          charName={npcName}
          onClose={() => setShowMemory(false)}
        />
      )}

      {showTime && clock && (
        <TimeControlSheet
          clock={clock}
          busy={sending}
          onClose={() => setShowTime(false)}
          onAdvance={handleAdvance}
          onSleep={() => handleAdvance(0, "sleep")}
        />
      )}
    </div>
  );
}
