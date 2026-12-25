import { motion } from "framer-motion";
import {
  Boxes,
  CheckCircle2,
  Download,
  Plus,
  RefreshCw,
  Search,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { Modal } from "../components/Modal";
import { Chip, EmptyState, SectionTitle, Spinner } from "../components/ui";
import { useStore } from "../hooks/useStore";
import { api } from "../services/api";
import type { LoaderBuild, VersionView } from "../types";

const LOADERS = [
  { id: "vanilla", title: "Vanilla", hint: "Официальный клиент Mojang" },
  { id: "fabric", title: "Fabric", hint: "Лёгкий, быстрые обновления" },
  { id: "quilt", title: "Quilt", hint: "Форк Fabric" },
  { id: "forge", title: "Forge", hint: "Классика моддинга (нужна Java)" },
  { id: "neoforge", title: "NeoForge", hint: "Современный форк Forge (нужна Java)" },
];

export function Versions() {
  const toast = useStore((s) => s.toast);
  const refreshBoot = useStore((s) => s.refreshBoot);
  const showSnapshots = useStore((s) => s.settings?.showSnapshots ?? false);

  const [versions, setVersions] = useState<VersionView[]>([]);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<"all" | "release" | "snapshot" | "installed">("release");
  const [working, setWorking] = useState<string | null>(null);

  const [loaderOpen, setLoaderOpen] = useState(false);
  const [loaderKind, setLoaderKind] = useState("fabric");
  const [mcVersion, setMcVersion] = useState("");
  const [builds, setBuilds] = useState<LoaderBuild[]>([]);
  const [buildsLoading, setBuildsLoading] = useState(false);
  const [chosenBuild, setChosenBuild] = useState("");

  const load = async (snapshots: boolean) => {
    setLoading(true);
    try {
      const list = await api.fetchVersions(snapshots);
      setVersions(list);
    } catch (e) {
      toast("error", "Не удалось получить список версий", (e as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load(showSnapshots);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [showSnapshots]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return versions.filter((v) => {
      if (filter === "release" && v.versionType !== "release") return false;
      if (filter === "snapshot" && v.versionType !== "snapshot") return false;
      if (filter === "installed" && !v.installed) return false;
      if (q && !v.id.toLowerCase().includes(q)) return false;
      return true;
    });
  }, [versions, filter, query]);

  const install = async (id: string) => {
    setWorking(id);
    try {
      const report = await api.installVersion(id);
      toast(
        report.failures.length ? "error" : "success",
        report.failures.length ? "Установлено с ошибками" : `${id} установлен`,
        `Файлов: ${report.downloadedFiles}, пропущено: ${report.skippedFiles}`
      );
      await load(showSnapshots);
      await refreshBoot();
    } catch (e) {
      toast("error", "Ошибка установки", (e as Error).message);
    } finally {
      setWorking(null);
    }
  };

  const verify = async (id: string) => {
    setWorking(id);
    try {
      const r = await api.verifyVersion(id);
      toast(
        r.healthy ? "success" : "error",
        r.healthy ? "Файлы целы" : "Нужна починка",
        r.healthy
          ? `Проверено: ${r.checkedFiles}`
          : `Отсутствует: ${r.missing.length}, повреждено: ${r.corrupt.length}. Нажмите «Переустановить»`
      );
    } catch (e) {
      toast("error", "Проверка не удалась", (e as Error).message);
    } finally {
      setWorking(null);
    }
  };

  const remove = async (id: string) => {
    setWorking(id);
    try {
      await api.removeVersion(id);
      toast("success", `${id} удалён с диска`);
      await load(showSnapshots);
      await refreshBoot();
    } catch (e) {
      toast("error", "Не удалось удалить", (e as Error).message);
    } finally {
      setWorking(null);
    }
  };

  const createProfile = async (id: string) => {
    try {
      await api.createInstance(`Профиль ${id}`, id, 4096);
      toast("success", "Профиль создан", "Он появился на главном экране");
      await refreshBoot();
    } catch (e) {
      toast("error", "Не удалось создать профиль", (e as Error).message);
    }
  };

  const loadBuilds = async () => {
    if (!mcVersion.trim()) {
      toast("info", "Укажите версию Minecraft", "Например 1.21.4");
      return;
    }
    setBuildsLoading(true);
    try {
      const list = await api.loaderBuilds(loaderKind, mcVersion.trim());
      setBuilds(list);
      setChosenBuild(list[0]?.version ?? "");
      if (list.length === 0) {
        toast("info", "Нет сборок", `Для ${mcVersion} у ${loaderKind} ничего не найдено`);
      }
    } catch (e) {
      toast("error", "Не удалось получить сборки", (e as Error).message);
    } finally {
      setBuildsLoading(false);
    }
  };

  const installLoader = async () => {
    setLoaderOpen(false);
    setWorking(`loader:${chosenBuild}`);
    try {
      const versionId = await api.installLoader(
        loaderKind,
        mcVersion.trim(),
        chosenBuild
      );
      toast("success", "Модлоадер установлен", versionId);
      await load(showSnapshots);
      await refreshBoot();
    } catch (e) {
      toast("error", "Ошибка установки лоадера", (e as Error).message);
    } finally {
      setWorking(null);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="card p-4">
        <SectionTitle
          title="Версии Minecraft"
          subtitle="Официальный манифест Mojang. «Установить» скачивает клиент, библиотеки и ассеты с проверкой SHA-1."
          right={
            <div className="flex gap-2">
              <button className="btn-ghost border border-white/10" onClick={() => void load(showSnapshots)}>
                <RefreshCw size={14} /> Обновить
              </button>
              <button className="btn-accent" onClick={() => setLoaderOpen(true)}>
                <Plus size={14} /> <span className="whitespace-nowrap">Модлоадер</span>
              </button>
            </div>
          }
        />

        <div className="flex flex-wrap items-center gap-2">
          <div className="relative flex-1 min-w-[220px]">
            <Search size={14} className="absolute left-3 top-1/2 -translate-y-1/2 text-[rgb(var(--muted))]" />
            <input
              className="field pl-9"
              placeholder="Поиск версии: 1.21.4, 1.20.1, 25w03a…"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
            />
          </div>
          {(
            [
              ["release", "Релизы"],
              ["snapshot", "Снапшоты"],
              ["installed", "Установленные"],
              ["all", "Все"],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              onClick={() => setFilter(id)}
              className={`chip transition-colors ${
                filter === id ? "border-accent/50 text-accent" : "hover:text-white"
              }`}
            >
              {label}
            </button>
          ))}
        </div>
      </div>

      {loading ? (
        <div className="card flex items-center justify-center gap-3 py-16 text-[rgb(var(--muted))]">
          <Spinner /> Загружаем манифест Mojang…
        </div>
      ) : filtered.length === 0 ? (
        <EmptyState
          icon={<Boxes size={38} />}
          title="Версии не найдены"
          hint="Измените фильтр или поисковый запрос. Снапшоты включаются в настройках."
        />
      ) : (
        <div className="flex flex-col gap-2">
          {filtered.map((v, idx) => (
            <motion.div
              key={v.id}
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: Math.min(idx * 0.012, 0.25) }}
              className="card flex flex-wrap items-center justify-between gap-3 px-4 py-3"
            >
              <div className="flex min-w-[180px] items-center gap-3">
                <div
                  className="flex h-9 w-9 items-center justify-center rounded-xl border border-white/10"
                  style={{ background: "rgba(139,92,246,0.12)" }}
                >
                  <Boxes size={16} className="text-accent" />
                </div>
                <div>
                  <div className="flex items-center gap-2">
                    <span className="font-mono text-[14px] font-semibold">{v.id}</span>
                    {v.installed && (
                      <Chip tone="ok">
                        <CheckCircle2 size={11} /> установлена
                      </Chip>
                    )}
                    {v.versionType === "snapshot" && <Chip tone="warn">снапшот</Chip>}
                  </div>
                  <div className="text-[11.5px] text-[rgb(var(--muted))]">
                    {v.releaseTime ? new Date(v.releaseTime).toLocaleDateString("ru-RU") : "—"}
                  </div>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                {working === v.id ? (
                  <span className="flex items-center gap-2 px-3 text-[12px] text-[rgb(var(--muted))]">
                    <Spinner size={13} /> работаем…
                  </span>
                ) : (
                  <>
                    <button
                      className="btn-ghost border border-white/10"
                      onClick={() => void install(v.id)}
                      title={v.installed ? "Переустановить / починить" : "Скачать и установить"}
                    >
                      <Download size={14} />
                      {v.installed ? "Переустановить" : "Установить"}
                    </button>
                    <button
                      className="btn-ghost border border-white/10"
                      onClick={() => void verify(v.id)}
                      title="Проверить SHA-1 всех файлов"
                    >
                      <ShieldCheck size={14} /> Проверить
                    </button>
                    <button
                      className="btn-ghost border border-white/10"
                      onClick={() => void createProfile(v.id)}
                      disabled={!v.installed}
                      title="Создать профиль запуска"
                    >
                      <Plus size={14} /> Профиль
                    </button>
                    <button
                      className="btn-ghost border border-white/10 text-rose-300/80 hover:text-rose-200"
                      onClick={() => void remove(v.id)}
                      disabled={!v.installed}
                      title="Удалить файлы версии"
                    >
                      <Trash2 size={14} />
                    </button>
                  </>
                )}
              </div>
            </motion.div>
          ))}
        </div>
      )}

      {/* ---------- Модалка установки лоадера ---------- */}
      <Modal
        open={loaderOpen}
        onClose={() => setLoaderOpen(false)}
        title="Установка модлоадера"
        subtitle="Fabric и Quilt ставятся из официальных meta-API. Forge и NeoForge — через их официальный installer (требуется Java 17+)."
      >
        <div className="flex flex-col gap-4">
          <div>
            <div className="label mb-2">Тип</div>
            <div className="grid grid-cols-2 gap-2">
              {LOADERS.map((l) => (
                <button
                  key={l.id}
                  onClick={() => {
                    setLoaderKind(l.id);
                    setBuilds([]);
                    setChosenBuild("");
                  }}
                  className={`rounded-xl border px-3 py-2.5 text-left transition-colors ${
                    loaderKind === l.id
                      ? "border-accent/60 bg-accent/10"
                      : "border-white/10 hover:border-white/20"
                  }`}
                >
                  <div className="text-[13px] font-medium">{l.title}</div>
                  <div className="text-[11px] text-[rgb(var(--muted))]">{l.hint}</div>
                </button>
              ))}
            </div>
          </div>

          <div className="flex items-end gap-2">
            <div className="flex-1">
              <div className="label mb-2">Версия Minecraft</div>
              <input
                className="field font-mono"
                placeholder="1.21.4"
                value={mcVersion}
                onChange={(e) => setMcVersion(e.target.value)}
              />
            </div>
            <button className="btn-ghost border border-white/10" onClick={() => void loadBuilds()}>
              {buildsLoading ? <Spinner size={13} /> : <RefreshCw size={14} />} Найти
            </button>
          </div>

          {builds.length > 0 && (
            <div>
              <div className="label mb-2">Сборка {loaderKind}</div>
              <select
                className="field font-mono"
                value={chosenBuild}
                onChange={(e) => setChosenBuild(e.target.value)}
              >
                {builds.map((b) => (
                  <option key={b.version} value={b.version} className="bg-[#111522]">
                    {b.version}
                    {b.stable ? "" : " (beta)"}
                  </option>
                ))}
              </select>
            </div>
          )}

          {loaderKind === "vanilla" && (
            <p className="text-[12px] text-[rgb(var(--muted))]">
              Vanilla не требует отдельного лоадера — просто установите версию в списке.
            </p>
          )}

          <button
            className="btn-accent"
            disabled={!chosenBuild || loaderKind === "vanilla"}
            onClick={() => void installLoader()}
          >
            <Download size={15} /> Установить {loaderKind} {chosenBuild}
          </button>
        </div>
      </Modal>
    </div>
  );
}
