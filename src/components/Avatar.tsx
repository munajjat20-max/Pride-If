import { Moon } from "lucide-react";

const GRADIENTS = [
  "from-sky-500 to-indigo-700",
  "from-rose-500 to-purple-700",
  "from-emerald-500 to-teal-700",
  "from-amber-500 to-orange-700",
  "from-fuchsia-500 to-pink-700",
  "from-cyan-500 to-blue-700",
];

function pickGradient(seed: string): string {
  let h = 0;
  for (let i = 0; i < seed.length; i++) h = (h * 31 + seed.charCodeAt(i)) >>> 0;
  return GRADIENTS[h % GRADIENTS.length];
}

export function VerifiedBadge() {
  return (
    <span className="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-full bg-[#3898EC] text-[9px] font-bold text-white">
      ✓
    </span>
  );
}

export function Avatar({
  name,
  size = 40,
  availability,
  className = "",
}: {
  name: string;
  size?: number;
  availability?: string;
  className?: string;
}) {
  const initials = name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => w[0]?.toUpperCase() || "")
    .join("") || "?";

  return (
    <div
      className={`relative inline-flex shrink-0 items-center justify-center rounded-full bg-gradient-to-br ${pickGradient(name)} font-semibold text-white ring-1 ring-white/10 ${className}`}
      style={{ width: size, height: size, fontSize: Math.max(11, Math.round(size * 0.36)) }}
    >
      {initials}
      {availability === "online" && (
        <span className="absolute -bottom-0.5 -right-0.5 h-3 w-3 rounded-full bg-[#22C55E] ring-2 ring-[#101010]" />
      )}
      {availability === "busy" && (
        <span className="absolute -bottom-0.5 -right-0.5 h-3 w-3 rounded-full bg-[#F59E0B] ring-2 ring-[#101010]" />
      )}
      {availability === "asleep" && (
        <span className="absolute -bottom-0.5 -right-0.5 flex h-3.5 w-3.5 items-center justify-center rounded-full bg-[#1E2430] ring-2 ring-[#101010]">
          <Moon className="h-2.5 w-2.5 text-[#94A3B8]" />
        </span>
      )}
    </div>
  );
}
