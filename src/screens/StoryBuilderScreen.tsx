import { useState } from "react";
import { ArrowLeft, Calendar, ChevronDown, ChevronUp, Loader2, Minus, Plus, Sparkles, Trash2 } from "lucide-react";
import { api } from "../api";
import { Avatar } from "../components/Avatar";
import type { CharacterDraft, StorySummary } from "../types";

const GENDER_OPTIONS = ["Male", "Female", "Non-binary", "Custom"];
const ROUTINES = ["Student", "Night Owl", "Athlete", "Early Bird", "Always Online"];
const RELATIONS = ["Stranger", "Acquaintance", "Friend", "Best Friend", "Rival", "Crush", "Ex"];
const GENRES = ["School", "Drama", "Slice of Life", "Dark Fantasy", "Sci-Fi", "Thriller"];
const DIFFICULTIES = ["Chill", "Standard", "Chaos"];
const FOLLOWER_PRESETS = [
  { label: "Low-key (120)", value: 120 },
  { label: "Known (1.5K)", value: 1500 },
  { label: "Famous (6.5K)", value: 6500 },
];

type NpcForm = CharacterDraft & { customGender: string; socialStanding?: string };

function makeEmptyNpc(index: number): NpcForm {
  return {
    name: "",
    handle: "",
    gender_type: "Female",
    customGender: "",
    description: "",
    behavior: "",
    starting_relation: index === 0 ? "Acquaintance" : "Rival",
    routine_preset: "Student",
    secret_fact: "",
  };
}

export function StoryBuilderScreen({
  onBack,
  onCreated,
}: {
  onBack: () => void;
  onCreated: (s: StorySummary) => void;
}) {
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [genre, setGenre] = useState("School");
  const [difficulty, setDifficulty] = useState("Standard");
  const [autoBeats, setAutoBeats] = useState(true);
  const [startIso, setStartIso] = useState("2026-09-07T07:30");
  const [characters, setCharacters] = useState<NpcForm[]>([makeEmptyNpc(0)]);
  const [expandedIdx, setExpandedIdx] = useState<number>(0);

  const [isBlankSlate, setIsBlankSlate] = useState(false);
  const [playerName, setPlayerName] = useState("");
  const [playerHandle, setPlayerHandle] = useState("");
  const [playerGender, setPlayerGender] = useState("Male");
  const [playerCustomGender, setPlayerCustomGender] = useState("");
  const [playerBehavior, setPlayerBehavior] = useState("");
  const [playerDescription, setPlayerDescription] = useState("");
  const [startingFollowers, setStartingFollowers] = useState(1500);

  const [castCount, setCastCount] = useState(4);
  const [generatingCast, setGeneratingCast] = useState(false);
  const [castFeedback, setCastFeedback] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const applyPreset = (preset: string) => {
    if (preset === "school") {
      setTitle("Westbridge High");
      setDescription("Rivalries, late-night texts, and team drama at Westbridge High.");
      setGenre("School");
      setDifficulty("Standard");
      setStartIso("2026-09-07T07:30");
      setCharacters([
        {
          name: "Lia Zhang",
          handle: "liaz",
          gender_type: "Female",
          customGender: "",
          description: "Varsity captain, guarded, popular",
          behavior: "Dry humor in public, loyal in DMs, hates being ignored",
          starting_relation: "Acquaintance",
          routine_preset: "Athlete",
          secret_fact: "Thinking about transferring next semester.",
        },
        {
          name: "Jared Alexander",
          handle: "jareda",
          gender_type: "Male",
          customGender: "",
          description: "Competitive star player used to running the hallway",
          behavior: "Loud, petty on the timeline, respects honesty",
          starting_relation: "Rival",
          routine_preset: "Athlete",
          secret_fact: "",
        },
      ]);
      setIsBlankSlate(false);
      setPlayerName("Jace");
      setPlayerHandle("JaceHale");
      setPlayerGender("Male");
      setPlayerBehavior("Calm, sharp, observant");
      setPlayerDescription("New transfer, rumored trouble");
      setStartingFollowers(6500);
      setExpandedIdx(0);
    } else if (preset === "blank") {
      setTitle("");
      setDescription("");
      setCharacters([makeEmptyNpc(0)]);
      setIsBlankSlate(true);
      setPlayerName("");
      setPlayerHandle("");
      setPlayerBehavior("");
      setPlayerDescription("");
      setStartingFollowers(120);
      setExpandedIdx(0);
    }
  };

  const updateNpc = (idx: number, patch: Partial<NpcForm>) => {
    setCharacters((prev) => prev.map((c, i) => (i === idx ? { ...c, ...patch } : c)));
  };

  const addNpc = () => {
    setCharacters((prev) => {
      const next = [...prev, makeEmptyNpc(prev.length)];
      setExpandedIdx(next.length - 1);
      return next;
    });
  };

  const removeNpc = (idx: number) => {
    setCharacters((prev) => {
      if (prev.length <= 1) return prev;
      return prev.filter((_, i) => i !== idx);
    });
    setExpandedIdx(0);
  };

  const handleGenerateCast = async () => {
    setGeneratingCast(true);
    setErr(null);
    setCastFeedback(null);
    try {
      const generated = await api.generateStoryCast(
        title.trim() || `${genre} Story`,
        description.trim() || `A ${genre} social narrative with rivalries, friendships, and secrets.`,
        genre,
        castCount
      );
      const mapped: NpcForm[] = generated.map((g) => {
        const isStdGender = GENDER_OPTIONS.slice(0, 3).includes(g.gender_type);
        return {
          name: g.name,
          handle: g.handle,
          gender_type: isStdGender ? g.gender_type : "Custom",
          customGender: isStdGender ? "" : g.gender_type,
          description: g.description,
          behavior: g.behavior,
          starting_relation: g.starting_relation,
          routine_preset: g.routine_preset,
          socialStanding: g.social_standing,
          secret_fact: g.secret_fact || "",
        };
      });
      setCharacters(mapped);
      setExpandedIdx(0);
      setCastFeedback(`Generated ${mapped.length} unique characters — expand any card to tweak.`);
    } catch (e) {
      setErr(String(e));
    } finally {
      setGeneratingCast(false);
    }
  };

  const validNpcs = characters.filter((c) => c.name.trim().length > 0);
  const canStart = title.trim().length > 0 && validNpcs.length >= 1 && !busy;

  const handleStart = async () => {
    if (!canStart) return;
    setBusy(true);
    setErr(null);
    try {
      const resolvedChars: CharacterDraft[] = validNpcs.map((c) => ({
        name: c.name.trim(),
        handle: c.handle.trim(),
        gender_type:
          c.gender_type === "Custom" ? c.customGender.trim() || "Custom" : c.gender_type,
        description: c.socialStanding ? `[${c.socialStanding}] ${c.description.trim()}` : c.description.trim(),
        behavior: c.behavior.trim(),
        starting_relation: c.starting_relation,
        routine_preset: c.routine_preset,
        secret_fact: c.secret_fact?.trim() || null,
      }));
      const summary = await api.createStory({
        title: title.trim(),
        description: description.trim() || `A ${genre} story.`,
        genre,
        start_iso: startIso.length === 16 ? `${startIso}:00` : startIso,
        difficulty,
        auto_beats: autoBeats,
        characters: resolvedChars,
        player: {
          is_blank_slate: isBlankSlate,
          name: playerName.trim(),
          handle: playerHandle.trim(),
          gender_type:
            playerGender === "Custom"
              ? playerCustomGender.trim() || "Custom"
              : playerGender,
          behavior: playerBehavior.trim(),
          description: playerDescription.trim(),
          starting_followers: startingFollowers,
        },
      });
      onCreated(summary);
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex h-full flex-col bg-[#101010]">
      <header
        className="flex shrink-0 items-center justify-between border-b border-[#262626] px-4 pb-3"
        style={{ paddingTop: "calc(12px + var(--safe-top))" }}
      >
        <div className="flex items-center gap-3">
          <button onClick={onBack} className="rounded-full p-1 text-[#F3F5F7]">
            <ArrowLeft className="h-5 w-5" />
          </button>
          <h1 className="text-[18px] font-bold text-[#F3F5F7]">Create Your Story</h1>
        </div>
        <select
          aria-label="Load preset"
          onChange={(e) => {
            if (e.target.value) applyPreset(e.target.value);
            e.target.value = "";
          }}
          defaultValue=""
          className="rounded-full border border-[#262626] bg-[#181B22] px-3 py-1.5 text-xs font-medium text-[#F3F5F7] outline-none"
        >
          <option value="" disabled>
            Preset ▾
          </option>
          <option value="school">Westbridge High</option>
          <option value="blank">Blank Slate</option>
        </select>
      </header>

      <div className="scroll-area flex-1 space-y-4 px-4 py-4 pb-8">
        {err && (
          <div className="rounded-2xl border border-red-500/40 bg-red-500/10 px-3 py-2 text-xs text-red-300">
            {err}
          </div>
        )}

        {/* Story Title & Description Card */}
        <section className="space-y-3 rounded-2xl border border-[#262626] bg-[#181B22] p-4">
          <div>
            <label className="mb-1 block text-xs font-medium text-[#8A8F98]">Story title</label>
            <input
              value={title}
              maxLength={60}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="e.g. Westbridge High"
              className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3.5 py-2.5 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
            />
          </div>
          <div>
            <label className="mb-1 block text-xs font-medium text-[#8A8F98]">Description</label>
            <textarea
              value={description}
              rows={3}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="Setting, premise, tone, and starting conflict..."
              className="w-full resize-none rounded-xl border border-[#262626] bg-[#101010] px-3.5 py-2.5 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
            />
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <div className="flex flex-1 items-center gap-2 rounded-xl border border-[#262626] bg-[#101010] px-3 py-2">
              <Calendar className="h-4 w-4 shrink-0 text-[#8A8F98]" />
              <input
                type="datetime-local"
                value={startIso}
                onChange={(e) => setStartIso(e.target.value)}
                className="w-full bg-transparent text-xs text-[#F3F5F7] outline-none [color-scheme:dark]"
              />
            </div>
            <select
              value={genre}
              onChange={(e) => setGenre(e.target.value)}
              className="rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none"
            >
              {GENRES.map((g) => (
                <option key={g} value={g}>
                  {g}
                </option>
              ))}
            </select>
          </div>
          <div className="flex items-center justify-between gap-2 pt-1">
            <div className="flex rounded-full border border-[#262626] bg-[#101010] p-0.5">
              {DIFFICULTIES.map((d) => (
                <button
                  key={d}
                  type="button"
                  onClick={() => setDifficulty(d)}
                  className={`rounded-full px-3 py-1 text-[11px] font-medium ${
                    difficulty === d ? "bg-[#2F80ED] text-white" : "text-[#8A8F98]"
                  }`}
                >
                  {d}
                </button>
              ))}
            </div>
            <button
              type="button"
              onClick={() => setAutoBeats((v) => !v)}
              className={`rounded-full border px-3 py-1 text-[11px] font-medium ${
                autoBeats
                  ? "border-[#2F80ED]/60 bg-[#2F80ED]/15 text-[#60A5FA]"
                  : "border-[#262626] bg-[#101010] text-[#8A8F98]"
              }`}
            >
              Auto-beats: {autoBeats ? "On" : "Off"}
            </button>
          </div>
        </section>

        {/* Characters Section */}
        <section className="space-y-2.5">
          <div className="flex items-center justify-between">
            <h2 className="text-[16px] font-bold text-[#F3F5F7]">
              Characters <span className="text-xs font-normal text-[#8A8F98]">({characters.length})</span>
            </h2>
            <button
              onClick={addNpc}
              className="flex items-center gap-1 rounded-full border border-[#2F80ED] px-3.5 py-1.5 text-xs font-semibold text-[#2F80ED]"
            >
              <Plus className="h-3.5 w-3.5" /> Add character
            </button>
          </div>

          {/* AI Auto-Cast Generator */}
          <div className="rounded-2xl border border-[#2F80ED]/30 bg-gradient-to-br from-[#162032] to-[#14171F] p-3.5 space-y-2.5">
            <div className="flex items-start justify-between gap-2">
              <div>
                <div className="flex items-center gap-1.5 text-xs font-bold text-[#F3F5F7]">
                  <Sparkles className="h-3.5 w-3.5 text-[#60A5FA]" />
                  AI Auto-Cast
                </div>
                <p className="mt-0.5 text-[11px] text-[#9CA3AF]">
                  Pick how many people you want — AI creates gender, bio, personality &amp; social standing.
                </p>
              </div>
              <div className="flex items-center gap-1 rounded-full border border-[#262626] bg-[#101010] p-1">
                <button
                  type="button"
                  onClick={() => setCastCount((n) => Math.max(1, n - 1))}
                  className="flex h-6 w-6 items-center justify-center rounded-full text-[#9CA3AF] hover:bg-[#1E222B] hover:text-white"
                  aria-label="Decrease character count"
                >
                  <Minus className="h-3.5 w-3.5" />
                </button>
                <span className="w-6 text-center tabular-nums text-xs font-bold text-[#F3F5F7]">
                  {castCount}
                </span>
                <button
                  type="button"
                  onClick={() => setCastCount((n) => Math.min(12, n + 1))}
                  className="flex h-6 w-6 items-center justify-center rounded-full text-[#9CA3AF] hover:bg-[#1E222B] hover:text-white"
                  aria-label="Increase character count"
                >
                  <Plus className="h-3.5 w-3.5" />
                </button>
              </div>
            </div>

            <div className="flex items-center gap-2">
              <input
                type="range"
                min={1}
                max={12}
                value={castCount}
                onChange={(e) => setCastCount(Number(e.target.value))}
                className="flex-1 accent-[#2F80ED]"
              />
              <button
                type="button"
                disabled={generatingCast || busy}
                onClick={handleGenerateCast}
                className="flex shrink-0 items-center gap-1.5 rounded-full bg-[#2F80ED] px-4 py-2 text-xs font-semibold text-white active:scale-[0.98] disabled:opacity-50"
              >
                {generatingCast ? (
                  <>
                    <Loader2 className="h-3.5 w-3.5 animate-spin" /> Generating...
                  </>
                ) : (
                  <>
                    <Sparkles className="h-3.5 w-3.5" /> Generate {castCount}
                  </>
                )}
              </button>
            </div>

            {castFeedback && (
              <p className="text-[11px] font-medium text-[#60A5FA]">{castFeedback}</p>
            )}
          </div>

          {characters.map((c, idx) => {
            const open = expandedIdx === idx;
            const genderLabel =
              c.gender_type === "Custom" ? c.customGender || "Custom" : c.gender_type;
            return (
              <div key={idx} className="rounded-2xl border border-[#262626] bg-[#181B22] p-3.5">
                <div
                  className="flex cursor-pointer items-center justify-between"
                  onClick={() => setExpandedIdx(open ? -1 : idx)}
                >
                  <div className="flex items-center gap-2.5">
                    <Avatar name={c.name || `C${idx + 1}`} size={34} />
                    <div>
                      <div className="text-sm font-semibold text-[#F3F5F7]">
                        {c.name || `Character ${idx + 1}`}
                      </div>
                      <div className="text-[11px] text-[#8A8F98]">
                        {genderLabel} · {c.starting_relation} · {c.routine_preset}{c.socialStanding ? ` · ${c.socialStanding}` : ""}
                      </div>
                    </div>
                  </div>
                  <div className="flex items-center gap-1">
                    {characters.length > 1 && (
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          removeNpc(idx);
                        }}
                        className="p-1.5 text-[#8A8F98] hover:text-red-400"
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    )}
                    {open ? (
                      <ChevronUp className="h-4 w-4 text-[#8A8F98]" />
                    ) : (
                      <ChevronDown className="h-4 w-4 text-[#8A8F98]" />
                    )}
                  </div>
                </div>

                {open && (
                  <div className="mt-3.5 space-y-3 border-t border-[#262626] pt-3">
                    <div className="grid grid-cols-2 gap-2.5">
                      <div>
                        <label className="mb-1 block text-[11px] text-[#8A8F98]">Name</label>
                        <input
                          value={c.name}
                          onChange={(e) => updateNpc(idx, { name: e.target.value })}
                          placeholder="Lia Zhang"
                          className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                        />
                      </div>
                      <div>
                        <label className="mb-1 block text-[11px] text-[#8A8F98]">Handle</label>
                        <input
                          value={c.handle}
                          onChange={(e) => updateNpc(idx, { handle: e.target.value })}
                          placeholder="@liaz"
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
                            onClick={() => updateNpc(idx, { gender_type: g })}
                            className={`flex-1 rounded-full py-1.5 text-[11px] font-medium transition ${
                              c.gender_type === g ? "bg-[#2F80ED] text-white" : "text-[#8A8F98]"
                            }`}
                          >
                            {g}
                          </button>
                        ))}
                      </div>
                      {c.gender_type === "Custom" && (
                        <input
                          value={c.customGender}
                          onChange={(e) => updateNpc(idx, { customGender: e.target.value })}
                          placeholder="Type identity, pronouns, or archetype (e.g. Android, Fluid)"
                          className="mt-2 w-full rounded-xl border border-[#2F80ED]/60 bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none"
                        />
                      )}
                    </div>

                    <div>
                      <label className="mb-1 block text-[11px] text-[#8A8F98]">Description</label>
                      <input
                        value={c.description}
                        onChange={(e) => updateNpc(idx, { description: e.target.value })}
                        placeholder="Appearance, role, background..."
                        className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                      />
                    </div>

                    <div>
                      <label className="mb-1 block text-[11px] text-[#8A8F98]">How they behave</label>
                      <input
                        value={c.behavior}
                        onChange={(e) => updateNpc(idx, { behavior: e.target.value })}
                        placeholder="Personality, texting habits, triggers..."
                        className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                      />
                    </div>

                    <div>
                      <label className="mb-1 block text-[11px] text-[#8A8F98]">
                        Private secret (optional · Layer 1 pinned)
                      </label>
                      <input
                        value={c.secret_fact ?? ""}
                        onChange={(e) => updateNpc(idx, { secret_fact: e.target.value })}
                        placeholder="Only this NPC knows this initially..."
                        className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                      />
                    </div>

                    <div className="grid grid-cols-2 gap-2.5">
                      <div>
                        <label className="mb-1 block text-[11px] text-[#8A8F98]">Starting bond</label>
                        <select
                          value={c.starting_relation}
                          onChange={(e) => updateNpc(idx, { starting_relation: e.target.value })}
                          className="w-full rounded-xl border border-[#262626] bg-[#101010] px-2.5 py-2 text-xs text-[#F3F5F7] outline-none"
                        >
                          {RELATIONS.map((r) => (
                            <option key={r} value={r}>
                              {r}
                            </option>
                          ))}
                        </select>
                      </div>
                      <div>
                        <label className="mb-1 block text-[11px] text-[#8A8F98]">Daily schedule</label>
                        <select
                          value={c.routine_preset}
                          onChange={(e) => updateNpc(idx, { routine_preset: e.target.value })}
                          className="w-full rounded-xl border border-[#262626] bg-[#101010] px-2.5 py-2 text-xs text-[#F3F5F7] outline-none"
                        >
                          {ROUTINES.map((r) => (
                            <option key={r} value={r}>
                              {r}
                            </option>
                          ))}
                        </select>
                      </div>
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </section>

        {/* Your Character / Blank Slate Card */}
        <section className="space-y-3 rounded-2xl border border-[#262626] bg-[#181B22] p-4">
          <h2 className="text-[16px] font-bold text-[#F3F5F7]">Your Character</h2>
          <div className="flex rounded-full border border-[#262626] bg-[#101010] p-1">
            <button
              type="button"
              onClick={() => setIsBlankSlate(false)}
              className={`flex-1 rounded-full py-2 text-xs font-semibold ${
                !isBlankSlate ? "bg-[#2F80ED] text-white" : "text-[#8A8F98]"
              }`}
            >
              Create my character
            </button>
            <button
              type="button"
              onClick={() => setIsBlankSlate(true)}
              className={`flex-1 rounded-full py-2 text-xs font-semibold ${
                isBlankSlate ? "bg-[#2F80ED] text-white" : "text-[#8A8F98]"
              }`}
            >
              Blank slate
            </button>
          </div>

          {isBlankSlate ? (
            <p className="rounded-xl border border-[#262626] bg-[#101010] p-3 text-xs leading-relaxed text-[#8A8F98]">
              You enter the story as an undefined newcomer. NPCs will form their perception strictly from what you post, text, and do over time.
            </p>
          ) : (
            <div className="space-y-3">
              <div className="grid grid-cols-2 gap-2.5">
                <div>
                  <label className="mb-1 block text-[11px] text-[#8A8F98]">Your name</label>
                  <input
                    value={playerName}
                    onChange={(e) => setPlayerName(e.target.value)}
                    placeholder="Jace"
                    className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[#8A8F98]">Handle</label>
                  <input
                    value={playerHandle}
                    onChange={(e) => setPlayerHandle(e.target.value)}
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
                      onClick={() => setPlayerGender(g)}
                      className={`flex-1 rounded-full py-1.5 text-[11px] font-medium ${
                        playerGender === g ? "bg-[#2F80ED] text-white" : "text-[#8A8F98]"
                      }`}
                    >
                      {g}
                    </button>
                  ))}
                </div>
                {playerGender === "Custom" && (
                  <input
                    value={playerCustomGender}
                    onChange={(e) => setPlayerCustomGender(e.target.value)}
                    placeholder="Enter custom identity or type..."
                    className="mt-2 w-full rounded-xl border border-[#2F80ED]/60 bg-[#101010] px-3 py-2 text-xs text-[#F3F5F7] outline-none"
                  />
                )}
              </div>

              <div>
                <label className="mb-1 block text-[11px] text-[#8A8F98]">How you behave</label>
                <input
                  value={playerBehavior}
                  onChange={(e) => setPlayerBehavior(e.target.value)}
                  placeholder="Calm, sharp, observant..."
                  className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                />
              </div>

              <div>
                <label className="mb-1 block text-[11px] text-[#8A8F98]">How you&apos;re viewed</label>
                <input
                  value={playerDescription}
                  onChange={(e) => setPlayerDescription(e.target.value)}
                  placeholder="New transfer, rumored trouble..."
                  className="w-full rounded-xl border border-[#262626] bg-[#101010] px-3 py-2 text-sm text-[#F3F5F7] outline-none focus:border-[#2F80ED]"
                />
              </div>

              <div>
                <label className="mb-1 block text-[11px] text-[#8A8F98]">Starting followers</label>
                <div className="grid grid-cols-3 gap-1.5">
                  {FOLLOWER_PRESETS.map((fp) => (
                    <button
                      key={fp.value}
                      type="button"
                      onClick={() => setStartingFollowers(fp.value)}
                      className={`rounded-full py-1.5 text-[11px] font-medium ${
                        startingFollowers === fp.value
                          ? "bg-[#2F80ED] text-white"
                          : "border border-[#262626] bg-[#101010] text-[#9CA3AF]"
                      }`}
                    >
                      {fp.label}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          )}
        </section>
      </div>

      <footer
        className="shrink-0 border-t border-[#262626] bg-[#101010] px-4 pt-3"
        style={{ paddingBottom: "calc(12px + var(--safe-bottom))" }}
      >
        <button
          disabled={!canStart}
          onClick={handleStart}
          className="blue-pill h-[50px] w-full text-[15px]"
        >
          {busy ? "Creating world..." : "Start story"}
        </button>
      </footer>
    </div>
  );
}
