import { motion } from "framer-motion";
import {
  AlertTriangle,
  Archive,
  Download,
  FolderOpen,
  Package,
  Search,
  ShieldCheck,
  Trash2,
  Upload,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Chip, EmptyState, SectionTitle, Spinner, Switch } from "../components/ui";
import { formatBytes } from "../hooks/useEvents";
import { useStore } from "../hooks/useStore";
import { api } from "../services/api";
import { isTauri } from "../services/bridge";
import type { ModrinthHit, ModsView } from "../types";

export function Mods() {
  const boot = useStore((s) => s.boot);
  const toast = useStore((s) => s.toast);
  const instances = boot?.instances ?? [];
  const [instanceId, setInstanceId] = useState(instances[0]?.id ?? "");
  const [view, setView] = useState<ModsView | null>(null);
  const [tab, setTab] = useState<"installed" | "search">("installed");
  const [loading, setLoading] = useState(false);

  const [query, setQuery] = useState("");
  const [results, setResults] = useState<ModrinthHit[]>([]);
  const [searching, setSearching] = useState(false);

  const instance = useMemo(
    () => instances.find((i) => i.id === instanceId),
    [instances, instanceId]
  );

  const load = async () => {
    if (!instanceId) return;
    setLoading(true);
    try {
      const v = await api.listMods(instanceId);
      setView(v);
    } catch (e) {
      toast("error", "Не удалось прочитать моды", (e as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [instanceId]);

  const toggle = async (fileName: string, enable: boolean) => {
    try {
      await api.toggleMod(instanceId, fileName, enable);
      await load();
    } catch (e) {
      toast("error", "Не удалось переключить мод", (e as Error).message);
    }
  };

  const remove = async (fileName: string) => {
    try {
      await api.deleteMod(instanceId, fileName);
      toast("success", "Мод удалён", fileName);
      await load();
    } catch (e) {
      toast("error", "Не удалось удалить", (e as Error).message);
    }
  };

  const importJar = async () => {
    if (!isTauri) {
      toast("info", "Только в приложении", "Импорт файлов доступен в собранном Nexus Client");
      return;
    }
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const picked = await open({
        multiple: false,
        filters: [{ name: "Minecraft mod", extensions: ["jar"] }],
      });
      if (typeof picked !== "string") return;
      const name = await api.importMod(instanceId, picked);
      toast("success", "Мод импортирован", name);
      await load();
    } catch (e) {
      toast("error", "Импорт не удался", (e as Error).message);
    }
  };

  const search = async () => {
    if (!query.trim()) return;
    setSearching(true);
    try {
      const hits = await api.searchMods(
        query.trim(),
        instance?.loader !== "vanilla" ? instance?.loader : undefined,
        instance ? extractMcVersion(instance.versionId) : undefined
      );
      setResults(hits);
    } catch (e) {
      toast("error", "Поиск не удался", (e as Error).message);
    } finally {
      setSearching(false);
    }
  };

  const installFromSearch = async (hit: ModrinthHit) => {
    try {
      const name = await api.installMod(
        instanceId,
        hit.projectId,
        instance?.loader !== "vanilla" ? instance?.loader : undefined,
        instance ? extractMcVersion(instance.versionId) : undefined
      );
      toast("success", "Мод установлен", name);
      await load();
    } catch (e) {
      toast("error", "Установка не удалась", (e as Error).message);
    }
  };

  const backup = async () => {
    try {
      const path = await api.backupMods(instanceId);
      toast("success", "Резервная копия создана", path);
    } catch (e) {
      toast("error", "Не удалось создать копию", (e as Error).message);
    }
  };

  // Проверка имён файлов: возвращает подозрительные/несовместимые записи
  const sanity = async () => {
    if (!instanceId) return;
    try {
      const found = await api.modSanityCheck(instanceId);
      if (found.length === 0) {
        toast("success", "Проверка пройдена", "Опасных имён и вложенных путей не найдено");
      } else {
        toast(
          "error",
          `Найдено проблем: ${found.length}`,
          found.map((c) => c.message).slice(0, 3).join("; ")
        );
      }
    } catch (e) {
      toast("error", "Проверка не удалась", (e as Error).message);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="card p-4">
        <SectionTitle
          title="Менеджер модов"
          subtitle="Моды лежат в папке профиля. Включение/отключение — переименование .jar ⇄ .jar.disabled, как это делает сам Minecraft."
          right={
            <div className="flex flex-wrap gap-2">
              <button className="btn-ghost border border-white/10" onClick={() => void importJar()}>
                <Upload size={14} /> Импорт .jar
              </button>
              <button className="btn-ghost border border-white/10" onClick={() => void backup()}>
                <Archive size={14} /> Бэкап
              </button>
              <button
                className="btn-ghost border border-white/10"
                onClick={() => void sanity()}
                disabled={!instanceId}
              >
                <ShieldCheck size={14} /> Проверка имён
              </button>
              <button className="btn-ghost border border-white/10" onClick={() => void load()}>
                <FolderOpen size={14} /> Обновить
              </button>
            </div>
          }
        />
        <div className="flex flex-wrap items-center gap-2">
          <select
            className="field w-[300px] max-w-full"
            value={instanceId}
            onChange={(e) => setInstanceId(e.target.value)}
          >
            {instances.length === 0 && <option value="">Нет профилей</option>}
            {instances.map((i) => (
              <option key={i.id} value={i.id} className="bg-[#111522]">
                {i.name} — {i.versionId}
              </option>
            ))}
          </select>
          <div className="flex gap-1 rounded-xl border border-white/10 p-1">
            {(
              [
                ["installed", "Установленные"],
                ["search", "Поиск в Modrinth"],
              ] as const
            ).map(([id, label]) => (
              <button
                key={id}
                onClick={() => setTab(id)}
                className={`rounded-lg px-3 py-1.5 text-[12.5px] transition-colors ${
                  tab === id ? "bg-white/10 text-white" : "text-[rgb(var(--muted))]"
                }`}
              >
                {label}
              </button>
            ))}
          </div>
          {view && (
            <Chip tone="accent">
              {view.enabledCount}/{view.totalCount} включено
            </Chip>
          )}
        </div>
      </div>

      {view && view.conflicts.length > 0 && (
        <div className="card border-amber-400/25 p-4">
          <div className="mb-2 flex items-center gap-2 text-[13px] font-medium text-amber-200">
            <AlertTriangle size={15} /> Обнаружены конфликты
          </div>
          <div className="flex flex-col gap-1.5">
            {view.conflicts.map((c, i) => (
              <div key={i} className="text-[12px] text-[rgb(var(--muted))]">
                • {c.message}
                <span className="ml-1 font-mono text-[11px] opacity-70">
                  [{c.mods.join(", ")}]
                </span>
              </div>
            ))}
          </div>
        </div>
      )}

      {tab === "installed" && (
        <>
          {loading ? (
            <div className="card flex items-center justify-center gap-3 py-14 text-[rgb(var(--muted))]">
              <Spinner /> Читаем папку модов…
            </div>
          ) : !view || view.mods.length === 0 ? (
            <EmptyState
              icon={<Package size={38} />}
              title="Модов пока нет"
              hint="Перетащите .jar через кнопку «Импорт» или найдите мод в Modrinth. Перед изменениями делайте резервную копию."
            />
          ) : (
            <div className="flex flex-col gap-2">
              {view.mods.map((m, idx) => (
                <motion.div
                  key={m.fileName}
                  initial={{ opacity: 0, y: 6 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={{ delay: Math.min(idx * 0.015, 0.2) }}
                  className="card flex flex-wrap items-center justify-between gap-3 px-4 py-3"
                >
                  <div className="min-w-[220px] flex-1">
                    <div className="flex items-center gap-2">
                      <span className="text-[13.5px] font-medium">
                        {m.name ?? m.fileName}
                      </span>
                      {m.version && <Chip>{m.version}</Chip>}
                      {m.loader && <Chip tone="accent">{m.loader}</Chip>}
                      {!m.enabled && <Chip tone="warn">отключён</Chip>}
                    </div>
                    <div className="mt-0.5 font-mono text-[11px] text-[rgb(var(--muted))]">
                      {m.fileName} · {formatBytes(m.size)}
                    </div>
                    {m.description && (
                      <div className="mt-1 line-clamp-1 text-[11.5px] text-[rgb(var(--muted))]">
                        {m.description}
                      </div>
                    )}
                  </div>
                  <div className="flex items-center gap-3">
                    <Switch
                      checked={m.enabled}
                      label=""
                      onChange={(v) => void toggle(m.fileName, v)}
                    />
                    <button
                      className="btn-ghost border border-white/10 text-rose-300/80 hover:text-rose-200"
                      onClick={() => void remove(m.fileName)}
                    >
                      <Trash2 size={14} />
                    </button>
                  </div>
                </motion.div>
              ))}
            </div>
          )}
        </>
      )}

      {tab === "search" && (
        <>
          <div className="card flex items-center gap-2 p-3">
            <div className="relative flex-1">
              <Search size={14} className="absolute left-3 top-1/2 -translate-y-1/2 text-[rgb(var(--muted))]" />
              <input
                className="field pl-9"
                placeholder="sodium, iris, jei…"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && void search()}
              />
            </div>
            <button className="btn-accent" onClick={() => void search()} disabled={searching}>
              {searching ? <Spinner size={13} /> : <Search size={14} />} Искать
            </button>
          </div>

          {results.length === 0 ? (
            <EmptyState
              icon={<Search size={36} />}
              title="Найдите мод в Modrinth"
              hint="Поиск идёт через официальный публичный API Modrinth и фильтруется по лоадеру и версии выбранного профиля. Загрузка разрешена только с cdn.modrinth.com и проверяется по SHA-1."
            />
          ) : (
            <div className="flex flex-col gap-2">
              {results.map((hit) => (
                <div key={hit.projectId} className="card flex items-center justify-between gap-3 px-4 py-3">
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-[13.5px] font-medium">{hit.title}</span>
                      {hit.author && <Chip>{hit.author}</Chip>}
                      <Chip tone="accent">
                        {(hit.downloads / 1000).toFixed(0)}k загрузок
                      </Chip>
                    </div>
                    <div className="mt-0.5 line-clamp-1 text-[11.5px] text-[rgb(var(--muted))]">
                      {hit.description}
                    </div>
                  </div>
                  <button
                    className="btn-ghost border border-white/10"
                    onClick={() => void installFromSearch(hit)}
                  >
                    <Download size={14} /> Установить
                  </button>
                </div>
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}

/** Извлекает версию Minecraft из id версии (например fabric-loader-0.16.9-1.21.4 → 1.21.4). */
function extractMcVersion(versionId: string): string | undefined {
  const match = versionId.match(/(\d+\.\d+(?:\.\d+)?)$/);
  return match?.[1];
}
