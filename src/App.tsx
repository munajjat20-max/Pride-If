import { useEffect, useState } from "react";
import { api } from "./api";
import { HubBottomNav, StoryBottomNav, type HubTab, type StoryTab } from "./components/BottomNav";
import { ArcProgressScreen } from "./screens/ArcProgressScreen";
import { ChatThreadScreen } from "./screens/ChatThreadScreen";
import { FeedScreen } from "./screens/FeedScreen";
import { HomeScreen } from "./screens/HomeScreen";
import { MessagesScreen } from "./screens/MessagesScreen";
import { NotificationsScreen } from "./screens/NotificationsScreen";
import { ProfileScreen } from "./screens/ProfileScreen";
import { SettingsModelsScreen } from "./screens/SettingsModelsScreen";
import { StoryBuilderScreen } from "./screens/StoryBuilderScreen";
import type { ModelStatus, StorySummary } from "./types";

type Screen =
  | { kind: "hub"; tab: HubTab }
  | { kind: "builder" }
  | { kind: "settings" }
  | { kind: "story"; tab: StoryTab }
  | { kind: "dm"; threadId: string; npcId: string; npcName: string }
  | { kind: "npc_profile"; charId: string };

export default function App() {
  const [stories, setStories] = useState<StorySummary[]>([]);
  const [activeStory, setActiveStory] = useState<StorySummary | null>(null);
  const [modelStatus, setModelStatus] = useState<ModelStatus | null>(null);
  const [focusPostId, setFocusPostId] = useState<number | null>(null);
  const [screen, setScreen] = useState<Screen>({ kind: "hub", tab: "home" });
  const [prevScreen, setPrevScreen] = useState<Screen>({ kind: "hub", tab: "home" });

  const refreshHub = async () => {
    try {
      const [list, st] = await Promise.all([api.listStories(), api.getModelStatus()]);
      setStories(list);
      setModelStatus(st);
      if (activeStory) {
        const match = list.find((x) => x.id === activeStory.id) || null;
        setActiveStory(match);
      }
    } catch {
      // Browser preview fallback when running outside Tauri
    }
  };

  useEffect(() => {
    refreshHub();
  }, []);

  const openStory = async (s: StorySummary, initialTab: StoryTab = "feed") => {
    const loaded = await api.loadStory(s.id);
    setActiveStory(loaded);
    setScreen({ kind: "story", tab: initialTab });
  };

  const openSettings = () => {
    setPrevScreen(screen);
    setScreen({ kind: "settings" });
  };

  const openNpcProfile = (charId: string) => {
    setPrevScreen(screen);
    setScreen({ kind: "npc_profile", charId });
  };

  const openDm = async (npcId: string, npcName: string) => {
    const threadId = await api.startDmThread(npcId);
    setScreen({ kind: "dm", threadId, npcId, npcName });
  };

  if (screen.kind === "builder") {
    return (
      <StoryBuilderScreen
        onBack={() => setScreen({ kind: "hub", tab: "home" })}
        onCreated={async (summary) => {
          setActiveStory(summary);
          await refreshHub();
          setScreen({ kind: "story", tab: "feed" });
        }}
      />
    );
  }

  if (screen.kind === "settings") {
    return (
      <SettingsModelsScreen
        activeStory={activeStory}
        onBack={() => setScreen(prevScreen)}
        onStatusChanged={setModelStatus}
        onStoryDeleted={async () => {
          setActiveStory(null);
          await refreshHub();
          setScreen({ kind: "hub", tab: "home" });
        }}
      />
    );
  }

  if (screen.kind === "dm" && activeStory) {
    return (
      <ChatThreadScreen
        threadId={screen.threadId}
        npcId={screen.npcId}
        npcName={screen.npcName}
        onBack={() => setScreen({ kind: "story", tab: "messages" })}
        onOpenNpcProfile={openNpcProfile}
        onStoryUpdated={refreshHub}
      />
    );
  }

  if (screen.kind === "npc_profile" && activeStory) {
    return (
      <ProfileScreen
        charId={screen.charId}
        onBack={() => setScreen(prevScreen)}
        onOpenSettings={openSettings}
        onMessageNpc={openDm}
      />
    );
  }

  if (screen.kind === "story" && activeStory) {
    return (
      <div className="flex h-full flex-col bg-[#101010]">
        <div className="min-h-0 flex-1">
          {screen.tab === "feed" && (
            <FeedScreen
              story={activeStory}
              focusPostId={focusPostId}
              onFocusHandled={() => setFocusPostId(null)}
              onExitHome={async () => {
                await refreshHub();
                setScreen({ kind: "hub", tab: "home" });
              }}
              onStoryUpdated={refreshHub}
              onOpenNpcProfile={openNpcProfile}
            />
          )}
          {screen.tab === "arc" && <ArcProgressScreen onReloadStory={refreshHub} />}
          {screen.tab === "messages" && (
            <MessagesScreen
              onOpenThread={(threadId, npcId, npcName) =>
                setScreen({ kind: "dm", threadId, npcId, npcName })
              }
            />
          )}
          {screen.tab === "notifications" && (
            <NotificationsScreen
              onReadAll={refreshHub}
              onOpenPost={(postId) => {
                setFocusPostId(postId);
                setScreen({ kind: "story", tab: "feed" });
              }}
            />
          )}
          {screen.tab === "profile" && <ProfileScreen onOpenSettings={openSettings} />}
        </div>
        <StoryBottomNav
          active={screen.tab}
          unreadDms={activeStory.unread_dms}
          unreadAlerts={activeStory.unread_notifications}
          onSelect={(tab) => setScreen({ kind: "story", tab })}
        />
      </div>
    );
  }

  const hubTab = screen.kind === "hub" ? screen.tab : "home";
  return (
    <div className="flex h-full flex-col bg-[#101010]">
      <div className="min-h-0 flex-1">
        {hubTab === "profile" ? (
          <SettingsModelsScreen
            activeStory={activeStory}
            onBack={() => setScreen({ kind: "hub", tab: "home" })}
            onStatusChanged={setModelStatus}
            onStoryDeleted={async () => {
              setActiveStory(null);
              await refreshHub();
              setScreen({ kind: "hub", tab: "home" });
            }}
          />
        ) : (
          <HomeScreen
            stories={stories}
            modelStatus={modelStatus}
            searchMode={hubTab === "search"}
            onCreateOwn={() => setScreen({ kind: "builder" })}
            onOpenStory={(s) => openStory(s, "feed")}
            onOpenNotifications={(s) => openStory(s, "notifications")}
            onOpenSettings={openSettings}
            onReload={refreshHub}
          />
        )}
      </div>
      <HubBottomNav active={hubTab} onSelect={(tab) => setScreen({ kind: "hub", tab })} />
    </div>
  );
}
