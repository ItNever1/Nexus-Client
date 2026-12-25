import { AnimatePresence, motion } from "framer-motion";
import { AlertTriangle, CheckCircle2, Info, X } from "lucide-react";
import { useStore } from "../hooks/useStore";

export function Toasts() {
  const toasts = useStore((s) => s.toasts);
  const dismiss = useStore((s) => s.dismiss);

  return (
    <div className="pointer-events-none fixed bottom-5 right-5 z-[60] flex w-[340px] flex-col gap-2">
      <AnimatePresence>
        {toasts.map((t) => {
          const Icon =
            t.kind === "error" ? AlertTriangle : t.kind === "success" ? CheckCircle2 : Info;
          const color =
            t.kind === "error"
              ? "text-rose-300"
              : t.kind === "success"
                ? "text-emerald-300"
                : "text-accent2";
          return (
            <motion.div
              key={t.id}
              initial={{ opacity: 0, x: 30, scale: 0.97 }}
              animate={{ opacity: 1, x: 0, scale: 1 }}
              exit={{ opacity: 0, x: 30, scale: 0.97 }}
              transition={{ type: "spring", stiffness: 380, damping: 30 }}
              className="card pointer-events-auto flex items-start gap-3 p-3.5"
            >
              <Icon size={17} className={`mt-0.5 shrink-0 ${color}`} />
              <div className="min-w-0 flex-1">
                <div className="text-[13px] font-semibold">{t.title}</div>
                {t.message && (
                  <div className="mt-0.5 break-words text-[11.5px] leading-relaxed text-[rgb(var(--muted))]">
                    {t.message}
                  </div>
                )}
              </div>
              <button
                onClick={() => dismiss(t.id)}
                className="text-[rgb(var(--muted))] transition-colors hover:text-white"
                aria-label="Закрыть"
              >
                <X size={14} />
              </button>
            </motion.div>
          );
        })}
      </AnimatePresence>
    </div>
  );
}
