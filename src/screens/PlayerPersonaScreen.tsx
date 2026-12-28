import { useEffect, useState } from "react";
import { Check, Settings, Sparkles } from "lucide-react";
import { api, formatCount } from "../api";
import { Avatar } from "../components/Avatar";
import type { PlayerPersona } from "../types";

const GENDER_OPTIONS = ["Male", "Female", "Non-binary", "Custom"];
const FOLLOWER_PRESETS = [
  { label: "Low-key (120)", value: 120 },
  { label: "Known (1.5K)", value: 1500 },
  { label: "Famous (6.5K)", value: 6500 },
];

export function PlayerPersonaScreen({
  onOpenSettings,
}: {
  onOpenSettings: () => void;
}) {
  const [name, setName] = useState("You");
  const [handle, setHandle] = useState("player");
  const [gender, setGender] = useState("Male");
  const [customGender, setCustomGender] = useState("");
  const [behavior, setBehavior] = useState("");
  const [description, setDescription] = useState("");
  const [startingFollowers, setStartingFollowers] = useState(1500);
  const [saving, setSaving] = useState(false);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);

  useEffect(() => {
    api
      .getPlayerPersona()
      .then((p) => {
        setName(p.name || "You");
        setHandle(p.handle || "player");
        const isStd = GENDER_OPTIONS.slice(0, 3).includes(p.gender_type);
        setGender(isStd ? p.gender_type : "Custom");
        setCustomGender(isStd ? "" : p.gender_type);
        setBehavior(p.behavior || "");
        setDescription(p.description || "");
        setStartingFollowers(p.starting_followers || 1500);
      })
      .catch(() => {});
  }, []);

  const handleSave = async () => {
    setSaving(true);
    setSavedMsg(null);
    try {
      const payload: PlayerPersona = {
        name: name.trim() || "You",
        handle: handle.trim().replace(/^@+/, "") || "player",
        gender_type: gender === "Custom" ? customGender.trim() || "Custom" : gender,
        behavior: behavior.trim(),
        description: description.trim(),
        starting_followers: startingFollowers,
      };
      await api.savePlayerPersona(payload);
      setSavedMsg("Saved! New stories will auto-load this character.");
      setTimeout(() => setSavedMsg(null), 2600);
    } catch (e) {
      setSavedMsg(String(e));
    } finally {
      setSaving(false);
    }
  };

  const displayGender = gender === "Custom" ? customGender.trim() || "Custom" : gender;

  return (
    <div className="flex h-full flex-col bg-[#101010]">
      <header
        className="flex shrink-0 items-center justify-between border-b border-[#202024] px-4 pb-3"
        style={{ paddingTop: "calc(12px + var(--safe-top))" }}
      >
        <div>
          <h1 className="text-[19px] font-bold tracking-tight text-[#F3F5F7]">Your Profile</h1>
          <p className="text-[11px] text-[#8A8F98]">Default character loaded into new stories</p>
        </div>
        <button
          onClick={onOpenSettings}
          aria-label="Open Models & Settings"
          className="flex h-9 w-9 items-center justify-center rounded-full border border-[#26262A] bg-[#181B22] text-[#F3F5F7] active:scale-95"
        >
          <Settings className="h-4 w-4" />
        </button>
      </header>

      <div className="scroll-area flex-1 space-y-4 px-4 py-4 pb-28">
        {/* Threads/Instagram-style Profile Preview Card */}
        <section className="rounded-3xl border border-[#24262D] bg-gradient-to-b from-[#181B22] to-[#13151B] p-4">
          <div className="flex items-start justify-between gap-3">
            <div className="min-w-0 flex-1">
              <h2 className="truncate text-[20px] font-bold text-[#F3F5F7]">{name || "You"}</h2>
              <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-xs text-[#9CA3AF]">
                <span>@{handle.replace(/^@+/, "") || "player"}</span>
                <span>·</span>
                <span className="rounded-full bg-[#222630] px-2 py-0.5 text-[10px] font-medium text-[#D1D5DB]">
                  {displayGender}
                </span>
              </div>
              <p className="mt-2.5 text-xs leading-relaxed text-[#D1D5DB]">
                {description.trim() || "Add a short bio so every cast immediately knows your vibe."}
              </p>
              <div className="mt-3 flex items-center gap-3 text-[11px] text-[#8A8F98]">
                <span className="font-semibold text-[#F3F5F7]">
                  {formatCount(startingFollowers)}
                </span>
                <span>starting followers</span>
              </div>
            </div>
            <Avatar name={name || "You"} size={60} />
          </div>
        </section>

        {/* Edit Persona Form */}
        <section className="space-y-3.5 rounded-3xl border border-[#24262D] bg-[#16181F] p-4">
          <div className="flex items-center gap-1.5 text-xs font-semibold text-[#60A5FA]">
            <Sparkles className="h-3.5 w-3.5" />
            Main Character Identity
          </div>

          <div className="grid grid-cols-2 gap-2.5">
            <div>
              <label className="mb-1 block text-[11px] text-[#8A8F98]">Your name</label>
              <input
                value={name}
                maxLength={40}
                onChange={(e) => setName(e.target.value)}
                placeholder="Jace"
                className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
              />
            </div>
            <div>
              <label className="mb-1 block text-[11px] text-[#8A8F98]">Handle</label>
              <input
                value={handle}
                maxLength={24}
                onChange={(e) => setHandle(e.target.value)}
                placeholder="@JaceHale"
                className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
              />
            </div>
          </div>

          <div>
            <label className="mb-1 block text-[11px] text-[#8A8F98]">Gender / Type</label>
            <div className="flex rounded-full border border-[#262626] bg-[#101010] p-1">
              {GENDER_OPTIONS.map((g) => (
                <button
                  key={g}
                  type="button"
                  onClick={() => setGender(g)}
                  className={`flex-1 rounded-full py-1.5 text-[11px] font-medium transition ${
                    gender === g ? "bg-[#2F80ED] text-white" : "text-[#8A8F98]"
                  }`}
                >
                  {g}
                </button>
              ))}
            </div>
            {gender === "Custom" && (
              <input
                value={customGender}
                onChange={(e) => setCustomGender(e.target.value)}
                placeholder="Enter custom gender or type..."
                className="mt-2 w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
              />
            )}
          </div>

          <div>
            <label className="mb-1 block text-[11px] text-[#8A8F98]">How you behave</label>
            <input
              value={behavior}
              onChange={(e) => setBehavior(e.target.value)}
              placeholder="Calm, sharp, observant..."
              className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
            />
          </div>

          <div>
            <label className="mb-1 block text-[11px] text-[#8A8F98]">How you're viewed</label>
            <textarea
              value={description}
              rows={2}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="New transfer, rumored trouble..."
              className="w-full resize-none rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
            />
          </div>

          <div>
            <label className="mb-1.5 block text-[11px] text-[#8A8F98]">Starting followers</label>
            <div className="grid grid-cols-3 gap-1.5">
              {FOLLOWER_PRESETS.map((p) => (
                <button
                  key={p.value}
                  type="button"
                  onClick={() => setStartingFollowers(p.value)}
                  className={`rounded-full py-2 text-[11px] font-semibold transition ${
                    startingFollowers === p.value
                      ? "bg-[#2F80ED] text-white"
                      : "border border-[#262626] bg-[#101010] text-[#9CA3AF]"
                  }`}
                >
                  {p.label}
                </button>
              ))}
            </div>
          </div>

          <button
            type="button"
            disabled={saving}
            onClick={handleSave}
            className="blue-pill flex w-full items-center justify-center gap-1.5 py-2.5 text-sm"
          >
            <Check className="h-4 w-4" />
            {saving ? "Saving..." : "Save Main Character"}
          </button>

          {savedMsg && (
            <p className="text-center text-xs font-medium text-[#60A5FA]">{savedMsg}</p>
          )}
        </section>
      </div>
    </div>
  );
}