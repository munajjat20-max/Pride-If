import { Bell, Compass, Home, MessageCircle, Search, User } from "lucide-react";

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
    <div
      className="pointer-events-none fixed inset-x-0 bottom-0 z-40 flex justify-center px-5"
      style={{ paddingBottom: "calc(12px + var(--safe-bottom))" }}
    >
      <nav
        aria-label="Hub navigation"
        className="floating-pill-nav pointer-events-auto flex w-full max-w-[300px] items-center justify-around rounded-full px-2 py-1.5"
      >
        {items.map(({ id, label, Icon }) => {
          const isActive = active === id;
          return (
            <button
              key={id}
              onClick={() => onSelect(id)}
              aria-label={label}
              className={`relative flex h-11 w-16 items-center justify-center rounded-full transition-all duration-150 active:scale-95 ${
                isActive ? "bg-white/[0.14] text-white" : "text-[#9CA3AF] hover:text-white"
              }`}
            >
              <Icon
                className="h-[22px] w-[22px]"
                strokeWidth={isActive ? 2.4 : 1.9}
                fill={isActive && id === "home" ? "currentColor" : "none"}
              />
            </button>
          );
        })}
      </nav>
    </div>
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
    { id: "arc", label: "Story", Icon: Compass },
    { id: "messages", label: "Messages", Icon: MessageCircle, dot: unreadDms },
    { id: "notifications", label: "Activity", Icon: Bell, dot: unreadAlerts },
    { id: "profile", label: "Profile", Icon: User },
  ];
  return (
    <div
      className="pointer-events-none fixed inset-x-0 bottom-0 z-40 flex justify-center px-4"
      style={{ paddingBottom: "calc(12px + var(--safe-bottom))" }}
    >
      <nav
        aria-label="Story navigation"
        className="floating-pill-nav pointer-events-auto flex w-full max-w-[390px] items-center justify-around rounded-full px-2 py-1.5"
      >
        {items.map(({ id, label, Icon, dot }) => {
          const isActive = active === id;
          return (
            <button
              key={id}
              onClick={() => onSelect(id)}
              aria-label={label}
              className={`relative flex h-11 w-14 items-center justify-center rounded-full transition-all duration-150 active:scale-95 ${
                isActive ? "bg-white/[0.14] text-white" : "text-[#9CA3AF] hover:text-white"
              }`}
            >
              <div className="relative">
                <Icon
                  className="h-[22px] w-[22px]"
                  strokeWidth={isActive ? 2.4 : 1.9}
                  fill={isActive && id === "feed" ? "currentColor" : "none"}
                />
                {(dot ?? 0) > 0 && (
                  <span className="absolute -right-1 -top-0.5 h-2 w-2 rounded-full bg-[#FF3B30] ring-2 ring-[#16161A]" />
                )}
              </div>
            </button>
          );
        })}
      </nav>
    </div>
  );
}