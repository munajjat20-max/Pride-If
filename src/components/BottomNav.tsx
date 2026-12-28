import { Bell, Home, MessageCircle, Search, Target, User } from "lucide-react";

export type HubTab = "home" | "search" | "profile";
export type StoryTab = "feed" | "arc" | "messages" | "notifications" | "profile";

export function HubBottomNav({
  active,
  onSelect,
}: {
  active: HubTab;
  onSelect: (t: HubTab) => void;
}) {
  const items: Array<{ id: HubTab; label: string; Icon: typeof Home }> = [
    { id: "home", label: "Home", Icon: Home },
    { id: "search", label: "Search", Icon: Search },
    { id: "profile", label: "Profile", Icon: User },
  ];
  return (
    <nav
      className="flex shrink-0 items-center justify-around border-t border-[#262626] bg-[#101010] pt-2"
      style={{ paddingBottom: "calc(8px + var(--safe-bottom))" }}
    >
      {items.map(({ id, label, Icon }) => {
        const isActive = active === id;
        return (
          <button
            key={id}
            onClick={() => onSelect(id)}
            className={`flex flex-1 flex-col items-center gap-0.5 text-[10px] ${
              isActive ? "text-[#F3F5F7] font-semibold" : "text-[#8A8F98]"
            }`}
          >
            <Icon className="h-5 w-5" strokeWidth={isActive ? 2.4 : 1.8} />
            <span>{label}</span>
          </button>
        );
      })}
    </nav>
  );
}

export function StoryBottomNav({
  active,
  unreadDms,
  unreadAlerts,
  onSelect,
}: {
  active: StoryTab;
  unreadDms: number;
  unreadAlerts: number;
  onSelect: (t: StoryTab) => void;
}) {
  const items: Array<{ id: StoryTab; label: string; Icon: typeof Home; dot?: number }> = [
    { id: "feed", label: "Home", Icon: Home },
    { id: "arc", label: "Arc", Icon: Target },
    { id: "messages", label: "Messages", Icon: MessageCircle, dot: unreadDms },
    { id: "notifications", label: "Notifications", Icon: Bell, dot: unreadAlerts },
    { id: "profile", label: "Profile", Icon: User },
  ];
  return (
    <nav
      className="flex shrink-0 items-center justify-around border-t border-[#262626] bg-[#101010] pt-2"
      style={{ paddingBottom: "calc(8px + var(--safe-bottom))" }}
    >
      {items.map(({ id, label, Icon, dot }) => {
        const isActive = active === id;
        return (
          <button
            key={id}
            onClick={() => onSelect(id)}
            className={`relative flex flex-1 flex-col items-center gap-0.5 text-[10px] ${
              isActive ? "text-[#F3F5F7] font-semibold" : "text-[#8A8F98]"
            }`}
          >
            <div className="relative">
              <Icon className="h-5 w-5" strokeWidth={isActive ? 2.4 : 1.8} />
              {(dot ?? 0) > 0 && (
                <span className="absolute -right-1.5 -top-0.5 h-2 w-2 rounded-full bg-[#EF4444]" />
              )}
            </div>
            <span>{label}</span>
          </button>
        );
      })}
    </nav>
  );
}
