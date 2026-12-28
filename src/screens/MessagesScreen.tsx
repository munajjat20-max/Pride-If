import { useEffect, useState } from "react";
import { Plus, Search, X } from "lucide-react";
import { api } from "../api";
import { Avatar, VerifiedBadge } from "../components/Avatar";
import type { CharacterView, DmThreadView } from "../types";

export function MessagesScreen({
  onOpenThread,
}: {
  onOpenThread: (threadId: string, npcId: string, npcName: string) => void;
}) {
  const [threads, setThreads] = useState<DmThreadView[]>([]);
  const [query, setQuery] = useState("");
  const [showPicker, setShowPicker] = useState(false);
  const [chars, setChars] = useState<CharacterView[]>([]);

  const load = async (q?: string) => {
    setThreads(await api.listDmThreads(q));
  };

  useEffect(() => {
    load(query).catch(() => {});
  }, [query]);

  const openPicker = async () => {
    const all = await api.listCharacters();
    setChars(all.filter((c) => !c.is_player));
    setShowPicker(true);
  };

  return (
    <div className="relative flex h-full flex-col bg-[#101010]">
      <header
        className="shrink-0 px-4 pb-3"
        style={{ paddingTop: "calc(12px + var(--safe-top))" }}
      >
        <h1 className="mb-3 text-[22px] font-bold text-[#F3F5F7]">Messages</h1>
        <div className="flex items-center gap-2 rounded-full border border-[#262626] bg-[#181B22] px-3.5 py-2">
          <Search className="h-4 w-4 text-[#8A8F98]" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search conversations"
            className="w-full bg-transparent text-sm text-[#F3F5F7] outline-none placeholder:text-[#8A8F98]"
          />
        </div>
      </header>

      <div className="scroll-area flex-1 divide-y divide-[#262626] pb-20">
        {threads.length === 0 ? (
          <div className="px-6 py-16 text-center text-xs text-[#8A8F98]">
            No conversations yet. Tap + to message someone from your cast.
          </div>
        ) : (
          threads.map((t) => (
            <button
              key={t.id}
              onClick={() => onOpenThread(t.id, t.npc_id, t.npc_name)}
              className="flex w-full items-center gap-3.5 px-4 py-3.5 text-left transition active:bg-[#181B22]"
            >
              <Avatar name={t.npc_name} size={48} availability={t.availability} />
              <div className="min-w-0 flex-1">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-1.5">
                    <span className="truncate text-[15px] font-bold text-[#F3F5F7]">
                      {t.npc_name}
                    </span>
                    {t.npc_verified && <VerifiedBadge />}
                    {t.availability === "asleep" && (
                      <span className="shrink-0 rounded-full bg-[#222630] px-2 py-0.5 text-[10px] text-[#94A3B8]">
                        Asleep · {t.next_change_time}
                      </span>
                    )}
                    {t.availability === "busy" && (
                      <span className="shrink-0 rounded-full bg-[#222630] px-2 py-0.5 text-[10px] text-[#F59E0B]">
                        {t.activity}
                      </span>
                    )}
                  </div>
                  <span className="shrink-0 tabular-nums text-xs text-[#8A8F98]">
                    {t.last_time_label}
                  </span>
                </div>
                <div className="mt-0.5 flex items-center justify-between gap-2">
                  <p className="line-clamp-2 text-[13px] text-[#9CA3AF]">{t.last_preview}</p>
                  {t.unread_count > 0 && (
                    <span className="h-2.5 w-2.5 shrink-0 rounded-full bg-[#2F80ED]" />
                  )}
                </div>
              </div>
            </button>
          ))
        )}
      </div>

      <button
        onClick={openPicker}
        className="blue-pill fixed bottom-20 right-4 z-30 flex h-12 w-12 items-center justify-center"
        aria-label="New message"
      >
        <Plus className="h-6 w-6" />
      </button>

      {showPicker && (
        <div className="fixed inset-0 z-50 flex items-end bg-black/75" onClick={() => setShowPicker(false)}>
          <div
            className="max-h-[70vh] w-full rounded-t-3xl border-t border-[#262626] bg-[#181B22] p-5"
            style={{ paddingBottom: "calc(20px + var(--safe-bottom))" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="mb-3 flex items-center justify-between">
              <h3 className="text-base font-bold text-[#F3F5F7]">Start DM</h3>
              <button onClick={() => setShowPicker(false)} className="text-[#8A8F98]">
                <X className="h-5 w-5" />
              </button>
            </div>
            <div className="divide-y divide-[#262626]">
              {chars.map((c) => (
                <button
                  key={c.id}
                  onClick={async () => {
                    const tid = await api.startDmThread(c.id);
                    setShowPicker(false);
                    onOpenThread(tid, c.id, c.name);
                  }}
                  className="flex w-full items-center gap-3 py-3 text-left"
                >
                  <Avatar name={c.name} size={40} availability={c.availability} />
                  <div>
                    <div className="text-sm font-bold text-[#F3F5F7]">{c.name}</div>
                    <div className="text-xs text-[#8A8F98]">
                      @{c.handle} · {c.activity} ({c.relationship?.label ?? "Acquaintance"})
                    </div>
                  </div>
                </button>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
