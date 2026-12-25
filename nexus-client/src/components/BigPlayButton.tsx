import { motion } from "framer-motion";
import { Loader2, Play, Square } from "lucide-react";

export type PlayState = "idle" | "busy" | "running";

export function BigPlayButton({
  state,
  disabled,
  onClick,
  hint,
}: {
  state: PlayState;
  disabled?: boolean;
  onClick: () => void;
  hint?: string;
}) {
  const label =
    state === "running" ? "СТОП" : state === "busy" ? "ЗАПУСК" : "ИГРАТЬ";

  return (
    <div className="relative flex flex-col items-center gap-3">
      {/* свечение под кнопкой */}
      <motion.div
        aria-hidden
        className="absolute -inset-6 rounded-full blur-2xl"
        style={{
          background:
            "radial-gradient(circle, rgba(139,92,246,0.55), rgba(56,189,248,0.18) 55%, transparent 72%)",
        }}
        animate={{ opacity: state === "idle" ? [0.5, 0.8, 0.5] : 0.35 }}
        transition={{ duration: 4.5, repeat: Infinity, ease: "easeInOut" }}
      />
      <motion.button
        onClick={onClick}
        disabled={disabled || state === "busy"}
        whileHover={disabled ? undefined : { scale: 1.035 }}
        whileTap={disabled ? undefined : { scale: 0.975 }}
        transition={{ type: "spring", stiffness: 300, damping: 22 }}
        className="relative flex h-[168px] w-[168px] items-center justify-center rounded-full
          border border-white/15 text-white disabled:cursor-not-allowed disabled:opacity-60"
        style={{
          background:
            "linear-gradient(150deg, rgba(139,92,246,0.95), rgba(99,102,241,0.85) 45%, rgba(56,189,248,0.9))",
          boxShadow:
            "0 24px 70px rgba(139,92,246,0.45), inset 0 1px 0 rgba(255,255,255,0.35)",
        }}
      >
        <span className="absolute inset-[10px] rounded-full border border-white/15" />
        <span className="absolute inset-[18px] rounded-full bg-black/10 backdrop-blur-[2px]" />
        <span className="relative flex flex-col items-center gap-1">
          {state === "busy" ? (
            <Loader2 size={38} className="animate-spin" />
          ) : state === "running" ? (
            <Square size={30} fill="currentColor" />
          ) : (
            <Play size={40} fill="currentColor" className="ml-1" />
          )}
          <span className="text-[12px] font-bold tracking-[0.22em]">{label}</span>
        </span>
      </motion.button>
      {hint && (
        <span className="max-w-[220px] text-center text-[11.5px] leading-snug text-[rgb(var(--muted))]">
          {hint}
        </span>
      )}
    </div>
  );
}
