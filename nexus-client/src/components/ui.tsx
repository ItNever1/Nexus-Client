import { motion } from "framer-motion";
import type { ReactNode } from "react";

export function SectionTitle({
  title,
  subtitle,
  right,
}: {
  title: string;
  subtitle?: string;
  right?: ReactNode;
}) {
  return (
    <div className="mb-3 flex items-end justify-between gap-4">
      <div>
        <h2 className="text-[17px] font-semibold tracking-tight">{title}</h2>
        {subtitle && (
          <p className="mt-0.5 text-[12.5px] text-[rgb(var(--muted))]">{subtitle}</p>
        )}
      </div>
      {right}
    </div>
  );
}

export function StatCard({
  icon,
  label,
  value,
  hint,
}: {
  icon: ReactNode;
  label: string;
  value: string;
  hint?: string;
}) {
  return (
    <div className="card flex items-center gap-3 p-3.5">
      <div
        className="flex h-9 w-9 items-center justify-center rounded-xl border border-white/10 text-accent2"
        style={{ background: "rgba(56,189,248,0.08)" }}
      >
        {icon}
      </div>
      <div className="min-w-0">
        <div className="label">{label}</div>
        <div className="truncate text-[15px] font-semibold">{value}</div>
        {hint && (
          <div className="truncate text-[11px] text-[rgb(var(--muted))]">{hint}</div>
        )}
      </div>
    </div>
  );
}

export function ProgressBar({
  value,
  height = 8,
}: {
  value: number;
  height?: number;
}) {
  return (
    <div
      className="w-full overflow-hidden rounded-full bg-white/8"
      style={{ height }}
      role="progressbar"
      aria-valuenow={Math.round(value)}
      aria-valuemin={0}
      aria-valuemax={100}
    >
      <motion.div
        className="h-full rounded-full"
        style={{
          background: "linear-gradient(90deg, #8B5CF6, #38BDF8)",
          boxShadow: "0 0 18px rgba(139,92,246,0.55)",
        }}
        animate={{ width: `${Math.min(100, Math.max(0, value))}%` }}
        transition={{ type: "spring", stiffness: 120, damping: 22 }}
      />
    </div>
  );
}

export function Switch({
  checked,
  onChange,
  label,
  hint,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  label: string;
  hint?: string;
}) {
  return (
    <label className="flex cursor-pointer items-center justify-between gap-4 py-2">
      <span>
        <span className="block text-[13.5px]">{label}</span>
        {hint && (
          <span className="block text-[11.5px] text-[rgb(var(--muted))]">{hint}</span>
        )}
      </span>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        onClick={() => onChange(!checked)}
        className={`relative h-[26px] w-[46px] shrink-0 rounded-full border transition-colors ${
          checked ? "border-transparent" : "border-white/12 bg-white/8"
        }`}
        style={
          checked
            ? { background: "linear-gradient(135deg,#8B5CF6,#38BDF8)" }
            : undefined
        }
      >
        <motion.span
          className="absolute top-[3px] h-[20px] w-[20px] rounded-full bg-white shadow"
          animate={{ left: checked ? 23 : 3 }}
          transition={{ type: "spring", stiffness: 500, damping: 32 }}
        />
      </button>
    </label>
  );
}

export function Slider({
  value,
  min,
  max,
  step = 1,
  onChange,
  suffix,
}: {
  value: number;
  min: number;
  max: number;
  step?: number;
  onChange: (v: number) => void;
  suffix?: string;
}) {
  return (
    <div className="flex items-center gap-3">
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        onChange={(e) => onChange(Number(e.target.value))}
        className="h-1.5 w-full cursor-pointer appearance-none rounded-full bg-white/12 accent-accent"
        style={{ accentColor: "#8B5CF6" }}
      />
      <span className="w-[92px] shrink-0 text-right font-mono text-[13px] text-[rgb(var(--muted))]">
        {value}
        {suffix ? ` ${suffix}` : ""}
      </span>
    </div>
  );
}

export function Chip({
  children,
  tone = "neutral",
}: {
  children: ReactNode;
  tone?: "neutral" | "accent" | "ok" | "warn" | "danger";
}) {
  const tones: Record<string, string> = {
    neutral: "",
    accent: "border-accent/40 text-accent",
    ok: "border-emerald-400/35 text-emerald-300",
    warn: "border-amber-400/35 text-amber-200",
    danger: "border-rose-400/35 text-rose-300",
  };
  return <span className={`chip ${tones[tone]}`}>{children}</span>;
}

export function EmptyState({
  icon,
  title,
  hint,
  action,
}: {
  icon: ReactNode;
  title: string;
  hint?: string;
  action?: ReactNode;
}) {
  return (
    <div className="card flex flex-col items-center justify-center gap-2 px-6 py-12 text-center">
      <div className="mb-1 text-[rgb(var(--muted))] opacity-70">{icon}</div>
      <div className="text-[14px] font-medium">{title}</div>
      {hint && (
        <div className="max-w-[420px] text-[12.5px] leading-relaxed text-[rgb(var(--muted))]">
          {hint}
        </div>
      )}
      {action && <div className="mt-2">{action}</div>}
    </div>
  );
}

export function Spinner({ size = 16 }: { size?: number }) {
  return (
    <span
      className="inline-block animate-spin rounded-full border-2 border-white/20 border-t-white/80"
      style={{ width: size, height: size }}
    />
  );
}
