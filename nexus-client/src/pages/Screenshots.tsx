import { motion } from "framer-motion";
import { FolderOpen, Image as ImageIcon } from "lucide-react";
import { useEffect, useState } from "react";
import { EmptyState, SectionTitle, Spinner } from "../components/ui";
import { formatBytes, formatDate } from "../hooks/useEvents";
import { useStore } from "../hooks/useStore";
import { api } from "../services/api";
import { fileUrl, isTauri } from "../services/bridge";
import type { Screenshot } from "../types";

/** Демо-градиенты, чтобы галерея выглядела осмысленно без реальных файлов. */
const GRADIENTS = [
  "linear-gradient(135deg,#1e1b4b,#7c3aed)",
  "linear-gradient(135deg,#0f172a,#0ea5e9)",
  "linear-gradient(135deg,#312e81,#8b5cf6)",
  "linear-gradient(135deg,#082f49,#38bdf8)",
  "linear-gradient(135deg,#1f2937,#6366f1)",
  "linear-gradient(135deg,#3b0764,#a855f7)",
];

export function Screenshots() {
  const boot = useStore((s) => s.boot);
  const toast = useStore((s) => s.toast);
  const [instanceId, setInstanceId] = useState<string>("");
  const [items, setItems] = useState<Screenshot[]>([]);
  const [loading, setLoading] = useState(true);

  const load = async (id?: string) => {
    setLoading(true);
    try {
      setItems(await api.listScreenshots(id || undefined));
    } catch (e) {
      toast("error", "Не удалось прочитать скриншоты", (e as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load(instanceId);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [instanceId]);

  const open = async (path: string) => {
    try {
      await api.revealInFinder(path);
    } catch (e) {
      toast("error", "Не удалось открыть", (e as Error).message);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="card p-4">
        <SectionTitle
          title="Галерея скриншотов"
          subtitle="Файлы берутся из папки screenshots выбранного профиля — ничего не копируется."
          right={
            <select
              className="field w-[240px]"
              value={instanceId}
              onChange={(e) => setInstanceId(e.target.value)}
            >
              <option value="" className="bg-[#111522]">
                Все профили
              </option>
              {boot?.instances.map((i) => (
                <option key={i.id} value={i.id} className="bg-[#111522]">
                  {i.name}
                </option>
              ))}
            </select>
          }
        />
      </div>

      {loading ? (
        <div className="card flex items-center justify-center gap-3 py-14 text-[rgb(var(--muted))]">
          <Spinner /> Ищем скриншоты…
        </div>
      ) : items.length === 0 ? (
        <EmptyState
          icon={<ImageIcon size={38} />}
          title="Скриншотов нет"
          hint="Сделайте снимок в игре (F2) — он появится здесь автоматически."
        />
      ) : (
        <div className="grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-4">
          {items.map((shot, idx) => {
            const url = isTauri ? fileUrl(shot.path) : "";
            return (
              <motion.button
                key={shot.path}
                initial={{ opacity: 0, scale: 0.97 }}
                animate={{ opacity: 1, scale: 1 }}
                transition={{ delay: Math.min(idx * 0.02, 0.2) }}
                whileHover={{ y: -3 }}
                onClick={() => void open(shot.path)}
                className="card group relative aspect-video overflow-hidden p-0 text-left"
                title={shot.name}
              >
                {url ? (
                  <img src={url} alt={shot.name} className="h-full w-full object-cover" />
                ) : (
                  <div
                    className="h-full w-full"
                    style={{ background: GRADIENTS[idx % GRADIENTS.length] }}
                  />
                )}
                <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/80 to-transparent p-2.5">
                  <div className="truncate text-[11.5px] font-medium text-white/90">
                    {shot.name}
                  </div>
                  <div className="text-[10.5px] text-white/60">
                    {formatBytes(shot.size)} · {formatDate(shot.modifiedMs)}
                  </div>
                </div>
                <div className="absolute right-2 top-2 rounded-lg bg-black/45 p-1.5 opacity-0 transition-opacity group-hover:opacity-100">
                  <FolderOpen size={13} />
                </div>
              </motion.button>
            );
          })}
        </div>
      )}
    </div>
  );
}
