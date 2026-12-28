import { useEffect, useState } from "react";
import { RotateCcw, Save, Undo2, X } from "lucide-react";
import { api } from "../api";
import type { CheckpointView, StorySummary } from "../types";

export function CheckpointSheet({
  onClose,
  onRestored,
  onUndone,
}: {
  onClose: () => void;
  onRestored: (s: StorySummary) => void;
  onUndone: (msg: string) => void;
}) {
  const [items, setItems] = useState<CheckpointView[]>([]);
  const [label, setLabel] = useState("");
  const [busy, setBusy] = useState(false);

  const load = async () => {
    setItems(await api.listCheckpoints());
  };

  useEffect(() => {
    load().catch(() => {});
  }, []);

  const handleSave = async () => {
    setBusy(true);
    try {
      await api.createCheckpoint(label || undefined, false);
      setLabel("");
      await load();
    } finally {
      setBusy(false);
    }
  };

  const handleRestore = async (id: string) => {
    setBusy(true);
    try {
      const s = await api.restoreCheckpoint(id);
      onRestored(s);
    } finally {
      setBusy(false);
    }
  };

  const handleUndo = async () => {
    setBusy(true);
    try {
      const msg = await api.undoLastTurn();
      onUndone(msg);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-end bg-black/70" onClick={onClose}>
      <div
        className="flex max-h-[82vh] w-full flex-col rounded-t-3xl border-t border-[#262626] bg-[#181B22] p-5"
        style={{ paddingBottom: "calc(20px + var(--safe-bottom))" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-3 flex items-center justify-between">
          <h3 className="text-base font-bold text-[#F3F5F7]">Checkpoints & Undo</h3>
          <button onClick={onClose} className="rounded-full bg-[#222630] p-2 text-[#8A8F98]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <button
          disabled={busy}
          onClick={handleUndo}
          className="mb-3 flex items-center justify-center gap-2 rounded-full border border-[#262626] bg-[#222630] py-2.5 text-sm font-medium text-[#F3F5F7]"
        >
          <Undo2 className="h-4 w-4 text-[#FACC15]" />
          Undo last action
        </button>

        <div className="mb-3 flex gap-2">
          <input
            value={label}
            onChange={(e) => setLabel(e.target.value)}
            placeholder="Branch name (e.g. Before practice)"
            className="flex-1 rounded-full border border-[#262626] bg-[#101010] px-4 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
          />
          <button
            disabled={busy}
            onClick={handleSave}
            className="blue-pill flex items-center gap-1.5 px-4 py-2 text-sm"
          >
            <Save className="h-3.5 w-3.5" /> Save
          </button>
        </div>

        <div className="scroll-area flex-1 divide-y divide-[#262626]">
          {items.length === 0 ? (
            <div className="py-8 text-center text-xs text-[#8A8F98]">
              No checkpoints yet. Save one before a big decision to explore alternate paths.
            </div>
          ) : (
            items.map((cp) => (
              <div key={cp.id} className="flex items-center justify-between py-3">
                <div>
                  <div className="text-sm font-semibold text-[#F3F5F7]">{cp.label}</div>
                  <div className="tabular-nums text-xs text-[#8A8F98]">{cp.game_time_label}</div>
                </div>
                <button
                  disabled={busy}
                  onClick={() => handleRestore(cp.id)}
                  className="flex items-center gap-1 rounded-full border border-[#2F80ED]/60 px-3 py-1.5 text-xs font-medium text-[#2F80ED]"
                >
                  <RotateCcw className="h-3 w-3" /> Restore
                </button>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
