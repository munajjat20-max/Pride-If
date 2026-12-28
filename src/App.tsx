import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "./api";
import { HubBottomNav, StoryBottomNav, type HubTab, type StoryTab } from "./components/BottomNav";
import { ArcProgressScreen } from "./screens/ArcProgressScreen";
import { ChatThreadScreen } from "./screens/ChatThreadScreen";
import { FeedScreen } from "./screens/FeedScreen";
import { HomeScreen } from "./screens/HomeScreen";
import { MessagesScreen } from "./screens/MessagesScreen";
import { NotificationsScreen } from "./screens/NotificationsScreen";
import { PlayerPersonaScreen } from "./screens/PlayerPersonaScreen";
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

const ROOT_SCREEN: Screen = { kind: "hub", tab: "home" };

function screensEqual(a: Screen, b: Screen): boolean {
  if (a.kind !== b.kind) return false;
  if (a.kind === "hub" && b.kind === "hub") return a.tab === b.tab;
  if (a.kind === "story" && b.kind === "story") return a.tab === b.tab;
  if (a.kind === "dm" && b.kind === "dm") return a.threadId === b.threadId;
  if (a.kind === "npc_profile" && b.kind === "npc_profile") return a.charId === b.charId;
  return true;
}

export default function App() {
  const [stories, setStories] = useState<StorySummary[]>([]);
  const [activeStory, setActiveStory] = useState<StorySummary | null>(null);
  const [modelStatus, setModelStatus] = useState<ModelStatus | null>(null);
  const [showModelGate, setShowModelGate] = useState(false);
  const [focusPostId, setFocusPostId] = useState<number | null>(null);
  const [screen, setScreen] = useState<Screen>(ROOT_SCREEN);

  // Full navigation history stack mirrored to window.history so Android swipe-back
  // always pops to the previous in-app page (like Threads/Instagram) instead of jumping home.
  const stackRef = useRef<Screen[]>([ROOT_SCREEN]);
  const activeStoryRef = useRef<StorySummary | null>(null);
  activeStoryRef.current = activeStory;

  const navigate = useCallback((next: Screen, replace = false) => {
    const stack = stackRef.current;
    const current = stack[stack.length - 1] ?? ROOT_SCREEN;

    if (!replace && screensEqual(current, next)) {
      return;
    }

    if (replace) {
      stack[stack.length - 1] = next;
      window.history.replaceState({ navDepth: stack.length - 1, screen: next }, "");
    } else {
      stack.push(next);
      window.history.pushState({ navDepth: stack.length - 1, screen: next }, "");
    }
    setScreen(next);
  }, []);

  const resetTo = useCallback((next: Screen) => {
    stackRef.current = [next];
    window.history.replaceState({ navDepth: 0, screen: next }, "");
    setScreen(next);
  }, []);

  const goBack = useCallback(() => {
    if (stackRef.current.length > 1) {
      window.history.back();
      return;
    }
    // At root of a story or sub-screen without history depth, return to hub home
    setScreen((cur) => {
      if (cur.kind !== "hub" || cur.tab !== "home") {
        stackRef.current = [ROOT_SCREEN];
        window.history.replaceState({ navDepth: 0, screen: ROOT_SCREEN }, "");
        return ROOT_SCREEN;
      }
      return cur;
    });
  }, []);

  useEffect(() => {
    // Seed initial history entry so the very first swipe-back stays inside the app
    window.history.replaceState({ navDepth: 0, screen: ROOT_SCREEN }, "");

    const onPopState = (ev: PopStateEvent) => {
      const stack = stackRef.current;
      const state = ev.state as { navDepth?: number; screen?: Screen } | null;

      if (state && typeof state.navDepth === "number" && state.navDepth >= 0) {
        const targetDepth = Math.min(state.navDepth, Math.max(0, stack.length - 1));
        stackRef.current = stack.slice(0, targetDepth + 1);
        let target = stackRef.current[targetDepth] ?? state.screen ?? ROOT_SCREEN;
        // Guard against restoring a story/dm/profile screen after its story was deleted
        if (
          (target.kind === "story" || target.kind === "dm" || target.kind === "npc_profile") &&
          !activeStoryRef.current
        ) {
          target = ROOT_SCREEN;
          stackRef.current = [ROOT_SCREEN];
        }
        setScreen(target);
        return;
      }

      if (stack.length > 1) {
        stack.pop();
        let target = stack[stack.length - 1] ?? ROOT_SCREEN;
        if (
          (target.kind === "story" || target.kind === "dm" || target.kind === "npc_profile") &&
          !activeStoryRef.current
        ) {
          target = ROOT_SCREEN;
          stackRef.current = [ROOT_SCREEN];
        }
        setScreen(target);
      } else {
        setScreen(ROOT_SCREEN);
      }
    };

    window.addEventListener("popstate", onPopState);
    return () => window.removeEventListener("popstate", onPopState);
  }, []);

  const refreshHub = async () => {
    try {
      const [list, st] = await Promise.all([api.listStories(), api.getModelStatus()]);
      setStories(list);
      setModelStatus(st);
      if (activeStoryRef.current) {
        const match = list.find((x) => x.id === activeStoryRef.current?.id) || null;
        setActiveStory(match);
      }
    } catch {
      // Browser preview fallback when running outside Tauri
    }
  };

  useEffect(() => {
    refreshHub();
  }, []);

  const requireLoadedModel = (): boolean => {
    if (modelStatus && !modelStatus.ai_ready) {
      setShowModelGate(true);
      return false;
    }
    return true;
  };

  const openStory = async (s: StorySummary, initialTab: StoryTab = "feed") => {
    if (!requireLoadedModel()) return;
    const loaded = await api.loadStory(s.id);
    setActiveStory(loaded);
    navigate({ kind: "story", tab: initialTab });
  };

  const openSettings = () => {
    navigate({ kind: "settings" });
  };

  const openNpcProfile = (charId: string) => {
    navigate({ kind: "npc_profile", charId });
  };

  const openDm = async (npcId: string, npcName: string) => {
    const threadId = await api.startDmThread(npcId);
    navigate({ kind: "dm", threadId, npcId, npcName });
  };

  if (screen.kind === "builder") {
    return (
      <div className="screen-enter h-full">
        <StoryBuilderScreen
          onBack={goBack}
          onCreated={async (summary) => {
            setActiveStory(summary);
            await refreshHub();
            // Replace builder on stack with the new story so back returns to hub home
            navigate({ kind: "story", tab: "feed" }, true);
          }}
        />
      </div>
    );
  }

  if (screen.kind === "settings") {
    return (
      <div className="screen-enter h-full">
        <SettingsModelsScreen
          activeStory={activeStory}
          onBack={goBack}
          onStatusChanged={setModelStatus}
          onStoryDeleted={async () => {
            setActiveStory(null);
            await refreshHub();
            resetTo(ROOT_SCREEN);
          }}
        />
      </div>
    );
  }

  if (screen.kind === "dm" && activeStory) {
    return (
      <div className="screen-enter h-full">
        <ChatThreadScreen
          threadId={screen.threadId}
          npcId={screen.npcId}
          npcName={screen.npcName}
          onBack={goBack}
          onOpenNpcProfile={openNpcProfile}
          onStoryUpdated={refreshHub}
        />
      </div>
    );
  }

  if (screen.kind === "npc_profile" && activeStory) {
    return (
      <div className="screen-enter h-full">
        <ProfileScreen
          charId={screen.charId}
          onBack={goBack}
          onOpenSettings={openSettings}
          onMessageNpc={openDm}
        />
      </div>
    );
  }

  if (screen.kind === "story" && activeStory) {
    return (
      <div className="flex h-full flex-col bg-[#101010]">
        <div className="screen-enter min-h-0 flex-1" key={`story-${screen.tab}`}>
          {screen.tab === "feed" && (
            <FeedScreen
              story={activeStory}
              focusPostId={focusPostId}
              onFocusHandled={() => setFocusPostId(null)}
              onExitHome={async () => {
                await refreshHub();
                resetTo(ROOT_SCREEN);
              }}
              onStoryUpdated={refreshHub}
              onOpenNpcProfile={openNpcProfile}
            />
          )}
          {screen.tab === "arc" && <ArcProgressScreen onReloadStory={refreshHub} />}
          {screen.tab === "messages" && (
            <MessagesScreen
              onOpenThread={(threadId, npcId, npcName) =>
                navigate({ kind: "dm", threadId, npcId, npcName })
              }
            />
          )}
          {screen.tab === "notifications" && (
            <NotificationsScreen
              onReadAll={refreshHub}
              onOpenPost={(postId) => {
                setFocusPostId(postId);
                navigate({ kind: "story", tab: "feed" });
              }}
            />
          )}
          {screen.tab === "profile" && <ProfileScreen onOpenSettings={openSettings} />}
        </div>
        <StoryBottomNav
          active={screen.tab}
          unreadDms={activeStory.unread_dms}
          unreadAlerts={activeStory.unread_notifications}
          onSelect={(tab) => navigate({ kind: "story", tab })}
        />
      </div>
    );
  }

  const hubTab = screen.kind === "hub" ? screen.tab : "home";
  return (
    <div className="flex h-full flex-col bg-[#101010]">
      <div className="screen-enter min-h-0 flex-1" key={`hub-${hubTab}`}>
        {hubTab === "profile" ? (
          <PlayerPersonaScreen onOpenSettings={openSettings} />
        ) : (
          <HomeScreen
            stories={stories}
            modelStatus={modelStatus}
            searchMode={hubTab === "search"}
            onCreateOwn={() => {
              if (!requireLoadedModel()) return;
              navigate({ kind: "builder" });
            }}
            onOpenStory={(s) => openStory(s, "feed")}
            onOpenNotifications={(s) => openStory(s, "notifications")}
            onOpenSettings={openSettings}
            onReload={refreshHub}
          />
        )}
      </div>
      <HubBottomNav active={hubTab} onSelect={(tab) => navigate({ kind: "hub", tab })} />

      {showModelGate && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 px-5 backdrop-blur-sm"
          onClick={() => setShowModelGate(false)}
        >
          <div
            className="w-full max-w-sm space-y-3.5 rounded-3xl border border-[#2C2F3A] bg-[#16181F] p-5 shadow-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="inline-flex rounded-full bg-amber-500/15 px-2.5 py-1 text-[11px] font-semibold text-amber-300">
              AI Model Required
            </div>
            <h2 className="text-base font-bold text-[#F3F5F7]">Load an AI model first</h2>
            <p className="text-xs leading-relaxed text-[#9CA3AF]">
              Pick and load at least 1 GGUF model (Spark 4B, Qwen3, Llama 3, or any GGUF) in{" "}
              <strong className="text-[#F3F5F7]">Models &amp; Settings</strong> before starting or opening a story.
              You can also load a 2nd Story Model for Dual-AI mode.
            </p>
            <div className="flex gap-2 pt-1">
              <button
                type="button"
                onClick={() => setShowModelGate(false)}
                className="flex-1 rounded-full border border-[#26262A] bg-[#101010] py-2.5 text-xs font-semibold text-[#9CA3AF]"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => {
                  setShowModelGate(false);
                  openSettings();
                }}
                className="blue-pill flex-1 py-2.5 text-xs"
              >
                Open Model Settings
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}