/** @type {import('tailwindcss').Config} */
export default {
  darkMode: ["class"],
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        // Палитра из ТЗ
        base: "#090B12",
        surface: "#111522",
        accent: "#8B5CF6",
        accent2: "#38BDF8",
        muted: "#8B93A7",
        line: "rgba(255,255,255,0.08)",
      },
      fontFamily: {
        display: [
          "-apple-system",
          "BlinkMacSystemFont",
          "SF Pro Display",
          "Inter",
          "system-ui",
          "sans-serif",
        ],
        mono: ["SF Mono", "ui-monospace", "Menlo", "monospace"],
      },
      borderRadius: {
        xl2: "18px",
        xl3: "26px",
      },
      boxShadow: {
        glow: "0 0 60px rgba(139,92,246,0.35)",
        glowSoft: "0 0 40px rgba(139,92,246,0.18)",
        card: "0 20px 60px rgba(0,0,0,0.45)",
        inner1: "inset 0 1px 0 rgba(255,255,255,0.06)",
      },
      backdropBlur: { xs: "2px" },
      keyframes: {
        shimmer: {
          "0%": { backgroundPosition: "-200% 0" },
          "100%": { backgroundPosition: "200% 0" },
        },
        float: {
          "0%,100%": { transform: "translateY(0)" },
          "50%": { transform: "translateY(-6px)" },
        },
        pulseGlow: {
          "0%,100%": { opacity: "0.45" },
          "50%": { opacity: "0.85" },
        },
      },
      animation: {
        shimmer: "shimmer 2.2s linear infinite",
        float: "float 6s ease-in-out infinite",
        pulseGlow: "pulseGlow 4s ease-in-out infinite",
      },
    },
  },
  plugins: [],
};
