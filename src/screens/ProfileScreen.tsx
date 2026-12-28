import { useEffect, useState } from "react";
import { ArrowLeft, Brain, Clock, MessageCircle, Settings, Smile, Star, X } from "lucide-react";
import { api, formatCount } from "../api";
import { Avatar, VerifiedBadge } from "../components/Avatar";
import { MemoryInspectorDrawer } from "../components/MemoryInspectorDrawer";
import type { ActivityLogItem, ProfileView } from "../types";

export function ProfileScreen({
  charId,
  onBack,
  onOpenSettings,
  onMessageNpc,
}: {
  charId?: string;
  onBack?: () => void;
  onOpenSettings: () => void;
  onMessageNpc?: (npcId: string, npcName: string) => void;
}) {
  const [profile, setProfile] = useState<ProfileView | null>(null);
  const [tab, setTab] = useState<"overview" | "posts" | "activities" | "memories">("overview");
  const [showEdit, setShowEdit] = useState(false);
  const [showInspector, setShowInspector] = useState(false);
  const [activities, setActivities] = useState<ActivityLogItem[]>([]);
  const [eName, setEName] = useState("");
  const [eDesc, setEDesc] = useState("");
  const [eBeh, setEBeh] = useState("");

  const load = async () => {
    const p = await api.getProfile(charId);
    setProfile(p);
    setEName(p.character.name);
    setEDesc(p.character.description);
    setEBeh(p.character.behavior);
  };

  useEffect(() => {
    load().catch(() => {});
  }, [charId]);

  useEffect(() => {
    if (tab === "activities") {
      api.getActivityLog().then(setActivities).catch(() => {});
    }
  }, [tab]);

  if (!profile) {
    return (
      <div className="flex h-full items-center justify-center bg-[#101010] text-sm text-[#8A8F98]">
        Loading profile...
      </div>
    );
  }

  const c = profile.character;

  const cycleDifficulty = async () => {
    const order = ["Chill", "Standard", "Chaos"];
    const next = order[(order.indexOf(profile.difficulty) + 1) % order.length];
    await api.setDifficulty(next);
    await load();
  };

  const saveEdit = async () => {
    await api.updateProfile(c.id, eName, eDesc, eBeh);
    setShowEdit(false);
    await load();
  };

  return (
    <div className="flex h-full flex-col bg-[#101010]">
      <div className="scroll-area flex-1 pb-28">
        {/* Subtle moody header banner fading to canvas */}
        <div
          className="relative flex items-start justify-between bg-gradient-to-b from-[#232730] via-[#151820] to-[#101010] px-4 pb-6"
          style={{ paddingTop: "calc(12px + var(--safe-top))" }}
        >
          <div>
            {onBack && (
              <button
                onClick={onBack}
                className="flex h-9 w-9 items-center justify-center rounded-full border border-[#262626] bg-black/40 text-[#F3F5F7]"
              >
                <ArrowLeft className="h-4 w-4" />
              </button>
            )}
          </div>
          <div className="flex items-center gap-2">
            <button
              onClick={() => setTab("activities")}
              className="flex h-9 w-9 items-center justify-center rounded-full border border-[#262626] bg-black/40 text-[#F3F5F7]"
            >
              <Clock className="h-4 w-4" />
            </button>
            <button
              onClick={onOpenSettings}
              className="flex h-9 w-9 items-center justify-center rounded-full border border-[#262626] bg-black/40 text-[#F3F5F7]"
            >
              <Settings className="h-4 w-4" />
            </button>
          </div>
        </div>

        {/* Threads signature header: Left info / Right avatar */}
        <div className="flex items-start justify-between gap-4 px-4">
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-1.5">
              <h1 className="truncate text-[22px] font-bold text-[#F3F5F7]">{c.name}</h1>
              {c.is_verified && <VerifiedBadge />}
            </div>
            <div className="text-sm text-[#8A8F98]">
              @{c.handle} · {c.gender_type}
            </div>
            <p className="mt-2 text-sm text-[#F3F5F7]">
              {c.description || (c.is_blank_slate ? "Blank slate" : c.behavior)}
            </p>
            <div className="mt-2 tabular-nums text-sm text-[#8A8F98]">
              {formatCount(c.followers)} followers
            </div>
          </div>
          <Avatar name={c.name} size={72} availability={c.availability} />
        </div>

        {/* Two side-by-side outlined pills */}
        <div className="mt-4 grid grid-cols-2 gap-2.5 px-4">
          {c.is_player ? (
            <>
              <button
                onClick={() => setShowEdit(true)}
                className="rounded-full border border-[#262626] bg-[#101010] py-2 text-sm font-semibold text-[#F3F5F7]"
              >
                Edit profile
              </button>
              <button
                onClick={cycleDifficulty}
                className="rounded-full border border-[#262626] bg-[#101010] py-2 text-sm font-semibold text-[#F3F5F7]"
              >
                Arc: {profile.difficulty}
              </button>
            </>
          ) : (
            <>
              <button
                onClick={() => onMessageNpc?.(c.id, c.name)}
                className="blue-pill flex items-center justify-center gap-1.5 py-2 text-sm"
              >
                <MessageCircle className="h-4 w-4" /> Message
              </button>
              <button
                onClick={() => setShowInspector(true)}
                className="flex items-center justify-center gap-1.5 rounded-full border border-[#262626] bg-[#101010] py-2 text-sm font-semibold text-[#F3F5F7]"
              >
                <Brain className="h-4 w-4 text-[#2F80ED]" /> Memories
              </button>
            </>
          )}
        </div>

        {/* Threads underline tabs */}
        <div className="mt-4 flex border-b border-[#262626]">
          {[
            { id: "overview" as const, label: "Overview" },
            { id: "posts" as const, label: "Posts" },
            { id: "activities" as const, label: "Activities" },
            { id: "memories" as const, label: "Memories" },
          ].map((t) => (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className={`relative flex-1 py-2.5 text-xs font-semibold ${
                tab === t.id ? "text-[#F3F5F7]" : "text-[#8A8F98]"
              }`}
            >
              {t.label}
              {tab === t.id && (
                <span className="absolute bottom-0 left-3 right-3 h-[2px] rounded-full bg-[#F3F5F7]" />
              )}
            </button>
          ))}
        </div>

        <div className="space-y-3.5 px-4 pt-4">
          {tab === "overview" && (
            <>
              <section className="rounded-2xl border border-[#262626] bg-[#181B22] p-4">
                <h2 className="mb-3 text-[15px] font-bold text-[#F3F5F7]">
                  Social Media Presence
                </h2>
                <div className="space-y-3">
                  <div className="flex items-center gap-3">
                    <span className="flex w-20 items-center gap-1.5 text-xs font-medium text-[#F3F5F7]">
                      <Smile className="h-4 w-4 text-[#FACC15]" /> Humor
                    </span>
                    <div className="h-2.5 flex-1 overflow-hidden rounded-full bg-[#222630]">
                      <div
                        className="h-full rounded-full bg-[#FACC15]"
                        style={{ width: `${Math.min(100, c.humor)}%` }}
                      />
                    </div>
                    <span className="w-12 text-right tabular-nums text-xs font-semibold text-[#FACC15]">
                      {c.humor.toFixed(1)}%
                    </span>
                  </div>
                  <div className="flex items-center gap-3">
                    <span className="flex w-20 items-center gap-1.5 text-xs font-medium text-[#F3F5F7]">
                      <Star className="h-4 w-4 text-[#84CC16]" /> Aura
                    </span>
                    <div className="h-2.5 flex-1 overflow-hidden rounded-full bg-[#222630]">
                      <div
                        className="h-full rounded-full bg-[#84CC16]"
                        style={{ width: `${Math.min(100, c.aura)}%` }}
                      />
                    </div>
                    <span className="w-12 text-right tabular-nums text-xs font-semibold text-[#84CC16]">
                      {c.aura.toFixed(1)}%
                    </span>
                  </div>
                </div>
              </section>

              {c.relationship && (
                <section className="rounded-2xl border border-[#262626] bg-[#181B22] p-4">
                  <div className="mb-2 flex items-center justify-between">
                    <h2 className="text-[15px] font-bold text-[#F3F5F7]">Relationship</h2>
                    <span className="rounded-full bg-[#2F80ED]/20 px-2.5 py-0.5 text-xs font-semibold text-[#60A5FA]">
                      {c.relationship.label}
                    </span>
                  </div>
                  <div className="grid grid-cols-3 gap-2 text-center text-xs">
                    <div className="rounded-xl bg-[#101010] p-2">
                      <div className="tabular-nums text-base font-bold text-[#F3F5F7]">
                        {c.relationship.affinity}
                      </div>
                      <div className="text-[10px] text-[#8A8F98]">Affinity</div>
                    </div>
                    <div className="rounded-xl bg-[#101010] p-2">
                      <div className="tabular-nums text-base font-bold text-[#F3F5F7]">
                        {c.relationship.trust}
                      </div>
                      <div className="text-[10px] text-[#8A8F98]">Trust</div>
                    </div>
                    <div className="rounded-xl bg-[#101010] p-2">
                      <div className="tabular-nums text-base font-bold text-[#F3F5F7]">
                        {c.relationship.tension}
                      </div>
                      <div className="text-[10px] text-[#8A8F98]">Tension</div>
                    </div>
                  </div>
                </section>
              )}

              {c.is_blank_slate && c.inferred_profile && (
                <section className="rounded-2xl border border-[#2F80ED]/40 bg-[#2F80ED]/10 p-4">
                  <h2 className="mb-1 text-xs font-bold uppercase tracking-wider text-[#60A5FA]">
                    How the world sees you
                  </h2>
                  <p className="text-xs leading-relaxed text-[#E5E7EB]">{c.inferred_profile}</p>
                </section>
              )}

              <section className="rounded-2xl border border-[#262626] bg-[#181B22] p-4">
                <div className="mb-2 flex items-center justify-between">
                  <h2 className="text-[15px] font-bold text-[#F3F5F7]">Recent Memories</h2>
                  <button
                    onClick={() => setShowInspector(true)}
                    className="rounded-full bg-[#2F80ED]/15 px-2.5 py-0.5 text-[10px] font-semibold text-[#60A5FA]"
                  >
                    Private &amp; Public
                  </button>
                </div>
                {profile.recent_memories.length === 0 ? (
                  <p className="text-xs text-[#8A8F98]">No memories logged yet.</p>
                ) : (
                  <div className="divide-y divide-[#262626]">
                    {profile.recent_memories.slice(0, 3).map((m) => (
                      <div key={m.id} className="py-2 text-xs text-[#D1D5DB]">
                        <span className="tabular-nums text-[#8A8F98]">{m.game_time_label} — </span>
                        {m.memory_text}
                      </div>
                    ))}
                  </div>
                )}
              </section>
            </>
          )}

          {tab === "posts" && (
            <div className="divide-y divide-[#262626] rounded-2xl border border-[#262626] bg-[#181B22] px-4">
              {profile.posts.length === 0 ? (
                <div className="py-6 text-center text-xs text-[#8A8F98]">No posts yet.</div>
              ) : (
                profile.posts.map((p) => (
                  <div key={p.id} className="py-3">
                    <div className="tabular-nums text-[11px] text-[#8A8F98]">{p.game_time_label}</div>
                    <p className="mt-1 text-sm text-[#F3F5F7]">{p.content}</p>
                  </div>
                ))
              )}
            </div>
          )}

          {tab === "activities" && (
            <div className="divide-y divide-[#262626] rounded-2xl border border-[#262626] bg-[#181B22] px-4">
              {activities.length === 0 ? (
                <div className="py-6 text-center text-xs text-[#8A8F98]">No raw events logged.</div>
              ) : (
                activities.map((a) => (
                  <div key={a.id} className="py-3 text-xs">
                    <div className="flex justify-between text-[#8A8F98]">
                      <span className="uppercase">{a.event_type} · {a.visibility}</span>
                      <span className="tabular-nums">{a.game_time_label}</span>
                    </div>
                    <p className="mt-1 truncate text-[#D1D5DB]">{a.summary}</p>
                  </div>
                ))
              )}
            </div>
          )}

          {tab === "memories" && (
            <div className="text-center">
              <button
                onClick={() => setShowInspector(true)}
                className="blue-pill px-6 py-2.5 text-sm"
              >
                Open Full Memory Inspector ({profile.recent_memories.length})
              </button>
              {!c.is_player && profile.schedule.length > 0 && (
                <div className="mt-4 rounded-2xl border border-[#262626] bg-[#181B22] p-4 text-left">
                  <h3 className="mb-2 text-xs font-bold uppercase text-[#8A8F98]">
                    Routine: {c.routine_preset}
                  </h3>
                  <div className="space-y-1.5 text-xs">
                    {profile.schedule.map((s, idx) => (
                      <div key={idx} className="flex justify-between text-[#D1D5DB]">
                        <span className="capitalize text-[#8A8F98]">
                          {s.day_kind} · {s.start_label}–{s.end_label}
                        </span>
                        <span>{s.activity} ({s.availability})</span>
                      </div>
                    ))}
                  </div>
                </div>
              )}
            </div>
          )}
        </div>
      </div>

      {showInspector && (
        <MemoryInspectorDrawer
          charId={c.id}
          charName={c.name}
          onClose={async () => {
            setShowInspector(false);
            await load();
          }}
        />
      )}

      {showEdit && (
        <div className="fixed inset-0 z-50 flex items-end bg-black/75" onClick={() => setShowEdit(false)}>
          <div
            className="w-full space-y-3 rounded-t-3xl border-t border-[#262626] bg-[#181B22] p-5"
            style={{ paddingBottom: "calc(20px + var(--safe-bottom))" }}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between">
              <h3 className="text-base font-bold text-[#F3F5F7]">Edit Profile</h3>
              <button onClick={() => setShowEdit(false)} className="text-[#8A8F98]">
                <X className="h-5 w-5" />
              </button>
            </div>
            <input
              value={eName}
              onChange={(e) => setEName(e.target.value)}
              placeholder="Display name"
              className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3.5 py-2.5 text-sm text-[#F3F5F7] outline-none"
            />
            <input
              value={eDesc}
              onChange={(e) => setEDesc(e.target.value)}
              placeholder="Bio / how you're viewed"
              className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3.5 py-2.5 text-sm text-[#F3F5F7] outline-none"
            />
            <input
              value={eBeh}
              onChange={(e) => setEBeh(e.target.value)}
              placeholder="Behavior"
              className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3.5 py-2.5 text-sm text-[#F3F5F7] outline-none"
            />
            <button onClick={saveEdit} className="blue-pill w-full py-3 text-sm">
              Save changes
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
