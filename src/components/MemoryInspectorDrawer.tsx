import { useEffect, useState } from "react";
import { Brain, Check, Edit2, Pin, Trash2, X } from "lucide-react";
import { api } from "../api";
import type { MemoryItemView } from "../types";

const FILTERS = [
  { id: "all", label: "All" },
  { id: "pinned", label: "Pinned" },
  { id: "private_pair", label: "Private" },
  { id: "public", label: "Public" },
  { id: "rumor", label: "Rumor" },
  { id: "superseded", label: "History" },
];

export function MemoryInspectorDrawer({
  charId,
  charName,
  onClose,
}: {
  charId: string;
  charName: string;
  onClose: () => void;
}) {
  const [filter, setFilter] = useState("all");
  const [memories, setMemories] = useState<MemoryItemView[]>([]);
  const [editingId, setEditingId] = useState<number | null>(null);
  const [draft, setDraft] = useState("");

  const load = async (f: string) => {
    setMemories(await api.inspectMemory(charId, f));
  };

  useEffect(() => {
    load(filter).catch(() => {});
  }, [charId, filter]);

  const handlePin = async (m: MemoryItemView) => {
    await api.pinMemory(m.id, !m.is_pinned);
    await load(filter);
  };

  const handleSave = async (id: number) => {
    await api.editMemory(id, draft);
    setEditingId(null);
    await load(filter);
  };

  const handleDelete = async (id: number) => {
    await api.deleteMemory(id);
    await load(filter);
  };

  return (
    <div className="fixed inset-0 z-50 flex items-end bg-black/75" onClick={onClose}>
      <div
        className="flex h-[84vh] w-full flex-col rounded-t-3xl border-t border-[#262626] bg-[#14171D]"
        style={{ paddingBottom: "calc(16px + var(--safe-bottom))" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-[#262626] px-4 py-3.5">
          <div className="flex items-center gap-2">
            <Brain className="h-5 w-5 text-[#2F80ED]" />
            <div>
              <h3 className="text-sm font-bold text-[#F3F5F7]">{charName}&apos;s Memory</h3>
              <p className="text-[11px] text-[#8A8F98]">Isolated 4-layer epistemic memory stream</p>
            </div>
          </div>
          <button onClick={onClose} className="rounded-full bg-[#222630] p-2 text-[#8A8F98]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex gap-1.5 overflow-x-auto border-b border-[#262626] px-4 py-2.5">
          {FILTERS.map((f) => (
            <button
              key={f.id}
              onClick={() => setFilter(f.id)}
              className={`shrink-0 rounded-full px-3.5 py-1 text-xs font-medium ${
                filter === f.id
                  ? "bg-[#F3F5F7] text-[#101010]"
                  : "border border-[#262626] text-[#F3F5F7]"
              }`}
            >
              {f.label}
            </button>
          ))}
        </div>

        <div className="scroll-area flex-1 divide-y divide-[#262626] px-4">
          {memories.length === 0 ? (
            <div className="py-12 text-center text-xs text-[#8A8F98]">
              No memories in this filter yet.
            </div>
          ) : (
            memories.map((m) => (
              <div key={m.id} className="py-3">
                <div className="mb-1 flex items-center justify-between gap-2 text-[11px]">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="tabular-nums text-[#8A8F98]">{m.game_time_label}</span>
                    <span className="rounded-full bg-[#222630] px-2 py-0.5 text-[10px] uppercase tracking-wide text-[#9CA3AF]">
                      {m.visibility === "private_pair" ? "private" : m.visibility}
                    </span>
                    <span className="rounded-full bg-[#2F80ED]/15 px-2 py-0.5 text-[10px] text-[#60A5FA]">
                      imp {m.importance}/10
                    </span>
                    {m.confidence < 0.8 && (
                      <span className="rounded-full bg-purple-500/20 px-2 py-0.5 text-[10px] text-purple-300">
                        {Math.round(m.confidence * 100)}% conf
                      </span>
                    )}
                    {m.is_pinned && (
                      <span className="rounded-full bg-[#FACC15]/15 px-2 py-0.5 text-[10px] text-[#FACC15]">
                        pinned
                      </span>
                    )}
                  </div>
                  <div className="flex items-center gap-1">
                    <button onClick={() => handlePin(m)} className="p-1 text-[#8A8F98] hover:text-[#FACC15]">
                      <Pin className={`h-3.5 w-3.5 ${m.is_pinned ? "text-[#FACC15]" : ""}`} />
                    </button>
                    <button
                      onClick={() => {
                        setEditingId(m.id);
                        setDraft(m.memory_text);
                      }}
                      className="p-1 text-[#8A8F98]"
                    >
                      <Edit2 className="h-3.5 w-3.5" />
                    </button>
                    <button onClick={() => handleDelete(m.id)} className="p-1 text-[#8A8F98] hover:text-red-400">
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
                {editingId === m.id ? (
                  <div className="mt-1.5 flex gap-2">
                    <input
                      value={draft}
                      onChange={(e) => setDraft(e.target.value)}
                      className="flex-1 rounded-xl border border-[#2F80ED] bg-[#101010] px-3 py-1.5 text-xs text-[#F3F5F7] outline-none"
                    />
                    <button
                      onClick={() => handleSave(m.id)}
                      className="rounded-xl bg-[#2F80ED] px-3 text-white"
                    >
                      <Check className="h-4 w-4" />
                    </button>
                  </div>
                ) : (
                  <p className="text-[13px] leading-snug text-[#F3F5F7]">{m.memory_text}</p>
                )}
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
