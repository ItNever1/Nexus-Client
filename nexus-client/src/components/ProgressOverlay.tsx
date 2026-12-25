import { AnimatePresence, motion } from "framer-motion";
import { X } from "lucide-react";
import { api } from "../services/api";
import { useStore } from "../hooks/useStore";
import { formatBytes, formatSpeed } from "../hooks/useEvents";
import { ProgressBar } from "./ui";

/** Оверлей загрузки: этап, проценты, скорость, файлы и кнопка отмены. */
export function ProgressOverlay() {
  const progress = useStore((s) => s.progress);
  const setProgress = useStore((s) => s.setProgress);
  const toast = useStore((s) => s.toast);
  const setLaunching = useStore((s) => s.setLaunching);

  const cancel = async () => {
    try {
      await api.cancelAll();
      toast("info", "Отмена", "Загрузка прервана");
      setProgress(null);
      setLaunching(false);
    } catch (e) {
      toast("error", "Не удалось отменить", (e as Error).message);
    }
  };

  return (
    <AnimatePresence>
      {progress && (
        <motion.div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 backdrop-blur-md"
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
        >
          <motion.div
            className="card w-[520px] max-w-[92vw] p-6"
            initial={{ y: 18, scale: 0.97, opacity: 0 }}
            animate={{ y: 0, scale: 1, opacity: 1 }}
            exit={{ y: 10, scale: 0.98, opacity: 0 }}
            transition={{ type: "spring", stiffness: 320, damping: 28 }}
          >
            <div className="mb-1 flex items-start justify-between gap-4">
              <div>
                <div className="label">Этап</div>
                <div className="text-[17px] font-semibold">{progress.stageLabel}</div>
              </div>
              <button
                onClick={cancel}
                className="btn-ghost h-8 w-8 !rounded-full !px-0"
                title="Отменить"
              >
                <X size={15} />
              </button>
            </div>

            <p className="mb-4 truncate text-[12.5px] text-[rgb(var(--muted))]">
              {progress.message || "Подготовка…"}
            </p>

            <ProgressBar value={progress.percent} height={10} />

            <div className="mt-2 flex items-center justify-between text-[12px] text-[rgb(var(--muted))]">
              <span className="font-mono">{progress.percent.toFixed(1)}%</span>
              <span className="font-mono">
                {formatBytes(progress.doneBytes)} / {formatBytes(progress.totalBytes)}
              </span>
            </div>

            <div className="mt-4 grid grid-cols-3 gap-2 text-center">
              <div className="glass-soft rounded-xl px-2 py-2">
                <div className="label">Скорость</div>
                <div className="font-mono text-[12.5px]">
                  {progress.speedBps > 0 ? formatSpeed(progress.speedBps) : "—"}
                </div>
              </div>
              <div className="glass-soft rounded-xl px-2 py-2">
                <div className="label">Файлы</div>
                <div className="font-mono text-[12.5px]">
                  {progress.doneFiles}/{progress.totalFiles || "—"}
                </div>
              </div>
              <div className="glass-soft rounded-xl px-2 py-2">
                <div className="label">Осталось</div>
                <div className="font-mono text-[12.5px]">
                  {progress.speedBps > 0 && progress.totalBytes > progress.doneBytes
                    ? `${Math.ceil(
                        (progress.totalBytes - progress.doneBytes) / progress.speedBps
                      )} с`
                    : "—"}
                </div>
              </div>
            </div>

            {progress.current && (
              <p className="mt-3 truncate font-mono text-[11px] text-[rgb(var(--muted))]/80">
                {progress.current}
              </p>
            )}

            <button onClick={cancel} className="btn-ghost mt-4 w-full border border-white/10">
              Отменить загрузку
            </button>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
}
