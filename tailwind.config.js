/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        canvas: "#101010",
        surface: "#181B22",
        elevated: "#222630",
        hairline: "#262626",
        accent: "#2F80ED",
        "accent-hover": "#3B82F6",
        verified: "#3898EC",
        aura: "#84CC16",
        humor: "#FACC15",
        online: "#22C55E",
        busy: "#F59E0B",
        asleep: "#64748B",
      },
      fontFamily: {
        sans: ["Inter", "system-ui", "-apple-system", "Segoe UI", "Roboto", "sans-serif"],
      },
    },
  },
  plugins: [],
};
