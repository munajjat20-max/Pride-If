import { CloudRain, Clock, Moon, Sun, Sunrise, X } from "lucide-react";
import type { ClockState } from "../types";

export function TimeControlSheet({
  clock,
  busy,
  onClose,
  onAdvance,
  onSleep,
}: {
  clock: ClockState;
  busy: boolean;
  onClose: () => void;
  onAdvance: (minutes: number, mode?: string) => void;
  onSleep: () => void;
}) {
  const Icon =
    clock.hour >= 22 || clock.hour < 5 ? Moon : clock.hour < 8 ? Sunrise : Sun;

  return (
    <div className="fixed inset-0 z-50 flex items-end bg-black/70" onClick={onClose}>
      <div
        className="w-full rounded-t-3xl border-t border-[#262626] bg-[#181B22] p-5"
        style={{ paddingBottom: "calc(20px + var(--safe-bottom))" }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <div className="flex h-10 w-10 items-center justify-center rounded-full bg-[#222630] text-[#FACC15]">
              <Icon className="h-5 w-5" />
            </div>
            <div>
              <div className="tabular-nums text-base font-bold text-[#F3F5F7]">
                {clock.display_label}
              </div>
              <div className="flex items-center gap-1.5 text-xs text-[#8A8F98]">
                <span>{clock.date_header}</span>
                <span>·</span>
                <span>{clock.slot_name}</span>
                <span>·</span>
                <CloudRain className="h-3 w-3" />
                <span>{clock.weather}</span>
              </div>
            </div>
          </div>
          <button
            onClick={onClose}
            className="rounded-full bg-[#222630] p-2 text-[#8A8F98]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="grid grid-cols-2 gap-2.5">
          <button
            disabled={busy}
            onClick={() => onAdvance(30)}
            className="flex items-center justify-center gap-2 rounded-2xl border border-[#262626] bg-[#222630] py-3.5 text-sm font-medium text-[#F3F5F7] active:scale-[0.98]"
          >
            <Clock className="h-4 w-4 text-[#2F80ED]" />
            Wait +30 min
          </button>
          <button
            disabled={busy}
            onClick={() => onAdvance(120)}
            className="flex items-center justify-center gap-2 rounded-2xl border border-[#262626] bg-[#222630] py-3.5 text-sm font-medium text-[#F3F5F7] active:scale-[0.98]"
          >
            <Clock className="h-4 w-4 text-[#2F80ED]" />
            Wait +2 hours
          </button>
          <button
            disabled={busy}
            onClick={() => onAdvance(0, "next_slot")}
            className="flex items-center justify-center gap-2 rounded-2xl border border-[#262626] bg-[#222630] py-3.5 text-sm font-medium text-[#F3F5F7] active:scale-[0.98]"
          >
            <Sunrise className="h-4 w-4 text-[#FACC15]" />
            Next Period
          </button>
          <button
            disabled={busy}
            onClick={onSleep}
            className="blue-pill flex items-center justify-center gap-2 py-3.5 text-sm"
          >
            <Moon className="h-4 w-4" />
            Sleep → 08:00
          </button>
        </div>
        <p className="mt-3 text-center text-[11px] text-[#8A8F98]">
          Sleeping rolls over the calendar day, delivers morning texts, and triggers memory reflection.
        </p>
      </div>
    </div>
  );
}
