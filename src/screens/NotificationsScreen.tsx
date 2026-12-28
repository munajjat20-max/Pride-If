import { useEffect, useState } from "react";
import { Calendar, MessageCircle, Reply, Sparkles } from "lucide-react";
import { api, renderTextWithMentions } from "../api";
import { Avatar } from "../components/Avatar";
import type { NotificationView } from "../types";

const CHIPS = [
  { id: "all", label: "All" },
  { id: "mentions", label: "Mentions" },
  { id: "replies", label: "Replies" },
  { id: "gossip", label: "Gossip" },
];

export function NotificationsScreen({
  onReadAll,
  onOpenPost,
}: {
  onReadAll: () => Promise<void>;
  onOpenPost: (postId: number) => void;
}) {
  const [filter, setFilter] = useState("all");
  const [items, setItems] = useState<NotificationView[]>([]);

  const load = async (f: string) => {
    setItems(await api.listNotifications(f));
    await api.markNotificationsRead();
    await onReadAll();
  };

  useEffect(() => {
    load(filter).catch(() => {});
  }, [filter]);

  return (
    <div className="flex h-full flex-col bg-[#101010]">
      <header
        className="shrink-0 px-4 pb-2"
        style={{ paddingTop: "calc(12px + var(--safe-top))" }}
      >
        <h1 className="mb-3 text-[22px] font-bold text-[#F3F5F7]">Notifications</h1>
        <div className="flex gap-2 overflow-x-auto pb-1">
          {CHIPS.map((c) => (
            <button
              key={c.id}
              onClick={() => setFilter(c.id)}
              className={`shrink-0 rounded-full px-4 py-1.5 text-xs font-semibold transition ${
                filter === c.id
                  ? "bg-[#F3F5F7] text-[#101010]"
                  : "border border-[#262626] bg-[#101010] text-[#F3F5F7]"
              }`}
            >
              {c.label}
            </button>
          ))}
        </div>
      </header>

      <div className="scroll-area flex-1 divide-y divide-[#262626] pb-8">
        {items.map((n) => {
          const isEvent = n.kind === "event";
          const isGossip = n.kind === "gossip";
          return (
            <button key={n.id} onClick={() => n.target_post_id && onOpenPost(n.target_post_id)} className="flex w-full gap-3.5 px-4 py-4 text-left active:bg-[#181B22]">
              <div className="relative shrink-0">
                {isEvent ? (
                  <div className="flex h-11 w-11 items-center justify-center rounded-full bg-[#222630] text-[#F3F5F7]">
                    <Calendar className="h-5 w-5" />
                  </div>
                ) : (
                  <Avatar name={n.actor_names[0] || "S"} size={44} />
                )}
                {!isEvent && (
                  <span
                    className={`absolute -bottom-0.5 -right-0.5 flex h-5 w-5 items-center justify-center rounded-full ring-2 ring-[#101010] ${
                      isGossip ? "bg-purple-600" : "bg-[#2F80ED]"
                    }`}
                  >
                    {isGossip ? (
                      <Sparkles className="h-3 w-3 text-white" />
                    ) : n.kind === "reply" ? (
                      <Reply className="h-3 w-3 text-white" />
                    ) : (
                      <MessageCircle className="h-3 w-3 text-white" />
                    )}
                  </span>
                )}
              </div>

              <div className="min-w-0 flex-1">
                <div className="text-[13px] leading-snug">
                  <span className="font-bold text-[#F3F5F7]">
                    {n.actor_names.join(", ") || "Timeline"}
                  </span>{" "}
                  <span className="text-[#9CA3AF]">
                    {n.kind === "reply"
                      ? "replied to you"
                      : n.kind === "gossip"
                      ? "sparked a rumor"
                      : n.kind === "event"
                      ? "event fired"
                      : "mentioned you"}
                    {" · "}
                    <span className="tabular-nums">{n.game_time_label}</span>
                  </span>
                </div>
                <p className="mt-1 text-[13px] text-[#9CA3AF]">
                  {renderTextWithMentions(n.preview_text).map((s, idx) =>
                    s.mention ? (
                      <span key={idx} className="text-[#2F80ED]">
                        {s.text}
                      </span>
                    ) : (
                      <span key={idx}>{s.text}</span>
                    )
                  )}
                </p>
              </div>
            </button>
          );
        })}

        <div className="py-8 text-center text-xs text-[#8A8F98]">That&apos;s everything!</div>
      </div>
    </div>
  );
}
