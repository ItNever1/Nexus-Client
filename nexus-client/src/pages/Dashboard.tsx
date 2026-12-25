import { motion } from "framer-motion";
import {
  ArrowRight,
  Cpu,
  ExternalLink,
  Gamepad2,
  HardDrive,
  MemoryStick,
  RefreshCw,
  ShieldAlert,
  Sparkles,
  Timer,
  Zap,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { BigPlayButton, type PlayState } from "../components/BigPlayButton";
import { Chip, ProgressBar, SectionTitle, Slider, Spinner, StatCard } from "../components/ui";
import { formatBytes, formatDuration, formatDate } from "../hooks/useEvents";
import { useStore } from "../hooks/useStore";
import { api } from "../services/api";
import { isTauri } from "../services/bridge";
import type { GameProcessStats, Instance, LaunchPreview } from "../types";

export function Dashboard() {
  const boot = useStore((s) => s.boot);
  const session = useStore((s) => s.session);
  const settings = useStore((s) => s.settings);
  const progress = useStore((s) => s.progress);
  const launching = useStore((s) => s.launching);
  const runningPid = useStore((s) => s.runningPid);
  const news = useStore((s) => s.news);
  const toast = useStore((s) => s.toast);
  const setPage = useStore((s) => s.setPage);
  const setLaunching = useStore((s) => s.setLaunching);
  const setRunning = useStore((s) => s.setRunning);
  const refreshBoot = useStore((s) => s.refreshBoot);

  const instances = boot?.instances ?? [];
  const [selectedId, setSelectedId] = useState<string | null>(
    settings?.lastInstanceId ?? instances[0]?.id ?? null
  );
  const [ramMb, setRamMb] = useState<number>(instances[0]?.ramMb ?? 4096);
  const [preview, setPreview] = useState<LaunchPreview | null>(null);
  const [busyRam, setBusyRam] = useState(false);
  const [game, setGame] = useState<GameProcessStats | null>(null);

  // Живая статистика запущенного процесса: CPU, RSS, время работы.
  // Опрашиваем только пока игра реально запущена — в фоне ничего не тикает.
  useEffect(() => {
    if (runningPid == null || !isTauri) {
      setGame(null);
      return;
    }
    let alive = true;
    const tick = () =>
      api
        .gameStatus()
        .then((g) => alive && setGame(g))
        .catch(() => {});
    tick();
    const id = window.setInterval(tick, 4000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [runningPid]);

  const selected: Instance | undefined = useMemo(
    () => instances.find((i) => i.id === selectedId) ?? instances[0],
    [instances, selectedId]
  );

  useEffect(() => {
    if (!selected) return;
    setRamMb(selected.ramMb);
    if (isTauri) {
      api
        .previewLaunch(selected.id)
        .then(setPreview)
        .catch(() => setPreview(null));
    }
  }, [selected]);

  const system = boot?.system;
  const stats = boot?.stats;

  const playState: PlayState =
    runningPid != null ? "running" : launching || progress ? "busy" : "idle";

  const onPlay = async () => {
    if (!selected) {
      toast("info", "Сначала создайте профиль", "Версии → Установить версию");
      setPage("versions");
      return;
    }
    if (runningPid != null) {
      try {
        await api.killGame();
        toast("info", "Останавливаем игру", "Процесс завершится в течение пары секунд");
      } catch (e) {
        toast("error", "Не удалось остановить", (e as Error).message);
      }
      return;
    }
    if (!session) {
      toast("error", "Нужен вход", "Подключите аккаунт Microsoft в настройках");
      setPage("settings");
      return;
    }
    setLaunching(true);
    try {
      const res = await api.launch(selected.id, true);
      setRunning(res.pid);
      toast("success", "Minecraft запускается", `PID ${res.pid}`);
    } catch (e) {
      const err = e as Error & { code?: string };
      setLaunching(false);
      if (err.code === "already_running") {
        toast("info", "Игра уже запущена");
      } else {
        toast("error", "Не удалось запустить", err.message);
      }
    }
  };

  const saveRam = async (value: number) => {
    if (!selected) return;
    setRamMb(value);
    setBusyRam(true);
    try {
      await api.saveInstance({ ...selected, ramMb: value });
      await refreshBoot();
    } catch (e) {
      toast("error", "Не удалось сохранить RAM", (e as Error).message);
    } finally {
      setBusyRam(false);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      {/* ================= HERO ================= */}
      <motion.div
        initial={{ opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.35 }}
        className="card relative overflow-hidden p-6"
      >
        <div
          aria-hidden
          className="pointer-events-none absolute -right-24 -top-28 h-[320px] w-[320px] rounded-full blur-3xl animate-pulseGlow"
          style={{
            background:
              "radial-gradient(circle, rgba(56,189,248,0.30), transparent 65%)",
          }}
        />
        <div className="relative flex flex-wrap items-center gap-8">
          {/* Левая часть: профиль и версия */}
          <div className="min-w-[240px] flex-1">
            <div className="mb-2 flex items-center gap-2">
              <Chip tone={session ? "ok" : "warn"}>
                {session ? "Аккаунт подключён" : "Вход не выполнен"}
              </Chip>
              {runningPid != null && <Chip tone="accent">Игра запущена · PID {runningPid}</Chip>}
            </div>

            {runningPid != null && (
              <motion.div
                initial={{ opacity: 0, y: -6 }}
                animate={{ opacity: 1, y: 0 }}
                className="mb-3 flex flex-wrap items-center gap-x-5 gap-y-1 rounded-xl border border-white/10 bg-white/[0.04] px-3 py-2 text-[12px]"
              >
                <span className="flex items-center gap-1.5 text-[rgb(var(--muted))]">
                  <Cpu size={13} className="text-[rgb(var(--accent2))]" /> CPU{" "}
                  <b className="text-white">{game ? `${game.cpuPercent.toFixed(0)} %` : "—"}</b>
                </span>
                <span className="flex items-center gap-1.5 text-[rgb(var(--muted))]">
                  <MemoryStick size={13} className="text-[rgb(var(--accent))]" /> RAM{" "}
                  <b className="text-white">{game ? formatBytes(game.rssBytes) : "—"}</b>
                </span>
                <span className="flex items-center gap-1.5 text-[rgb(var(--muted))]">
                  <Timer size={13} className="text-emerald-300" /> В игре{" "}
                  <b className="text-white">
                    {game ? formatDuration(game.elapsedSecs * 1000) : "—"}
                  </b>
                </span>
                <button
                  className="btn-ghost ml-auto border border-white/10 py-1 text-[12px]"
                  onClick={onPlay}
                >
                  Остановить игру
                </button>
              </motion.div>
            )}

            <h1 className="text-[26px] font-semibold leading-tight tracking-tight">
              {selected ? selected.name : "Профиль не выбран"}
            </h1>
            <p className="mt-1 text-[13px] text-[rgb(var(--muted))]">
              {selected
                ? `${selected.loader.toUpperCase()} · ${selected.versionId}`
                : "Создайте профиль в разделе «Версии»"}
            </p>

            {/* Выбор профиля */}
            <div className="mt-4 flex flex-wrap items-center gap-2">
              <select
                value={selected?.id ?? ""}
                onChange={(e) => setSelectedId(e.target.value)}
                className="field w-[240px] cursor-pointer appearance-none bg-transparent pr-8"
              >
                {instances.length === 0 && <option value="">Нет профилей</option>}
                {instances.map((i) => (
                  <option key={i.id} value={i.id} className="bg-[#111522]">
                    {i.name} — {i.versionId}
                  </option>
                ))}
              </select>
              <button className="btn-ghost border border-white/10" onClick={() => setPage("versions")}>
                <Sparkles size={14} /> Версии
              </button>
            </div>

            {/* RAM */}
            <div className="mt-5 max-w-[380px]">
              <div className="mb-1.5 flex items-center justify-between">
                <span className="label">Выделенная память</span>
                <span className="text-[11.5px] text-[rgb(var(--muted))]">
                  {system ? `из ${formatBytes(system.totalRamBytes)}` : ""}
                </span>
              </div>
              <Slider
                value={ramMb}
                min={1024}
                max={16384}
                step={512}
                suffix="МБ"
                onChange={(v) => {
                  setRamMb(v);
                }}
              />
              <div className="mt-1.5 flex items-center justify-between">
                <span className="text-[11px] text-[rgb(var(--muted))]">
                  Рекомендуем 4–8 ГБ: больше не ускоряет игру, но увеличивает паузы GC
                </span>
                {busyRam ? (
                  <Spinner size={12} />
                ) : (
                  <button
                    className="text-[11px] font-medium text-accent hover:underline"
                    onClick={() => void saveRam(ramMb)}
                  >
                    Сохранить
                  </button>
                )}
              </div>
            </div>
          </div>

          {/* Правая часть: PLAY */}
          <div className="flex flex-1 items-center justify-center">
            <BigPlayButton
              state={playState}
              onClick={onPlay}
              hint={
                selected
                  ? selected.loader === "vanilla"
                    ? "Vanilla-клиент, файлы проверяются перед запуском"
                    : `Модлоадер ${selected.loader} · моды не проверяются антивирусом`
                  : undefined
              }
            />
          </div>
        </div>

        {/* Полоса прогресса на главной, если установка идёт из другого экрана */}
        {progress && (
          <div className="relative mt-5">
            <div className="mb-1 flex justify-between text-[11.5px] text-[rgb(var(--muted))]">
              <span>{progress.stageLabel} — {progress.message}</span>
              <span className="font-mono">{progress.percent.toFixed(0)}%</span>
            </div>
            <ProgressBar value={progress.percent} height={6} />
          </div>
        )}
      </motion.div>

      {/* ================= STATS ================= */}
      <div className="grid grid-cols-2 gap-3 xl:grid-cols-4">
        <StatCard
          icon={<MemoryStick size={16} />}
          label="Память системы"
          value={
            system
              ? `${formatBytes(system.usedRamBytes)} / ${formatBytes(system.totalRamBytes)}`
              : "—"
          }
          hint={system ? `${system.cpuCores} ядер · ${system.cpuModel}` : undefined}
        />
        <StatCard
          icon={<Timer size={16} />}
          label="Всего в игре"
          value={stats ? formatDuration(stats.totalPlayMs) : "—"}
          hint={stats ? `Запусков: ${stats.launchCount}` : undefined}
        />
        <StatCard
          icon={<HardDrive size={16} />}
          label="Последний запуск"
          value={selected?.lastPlayedAt ? formatDate(selected.lastPlayedAt) : "ещё не играли"}
          hint={selected ? formatDuration(selected.totalPlayMs) + " в этом профиле" : undefined}
        />
        <StatCard
          icon={<Zap size={16} />}
          label="Java"
          value={
            boot?.javaRuntimes[0]
              ? `Java ${boot.javaRuntimes[0].major} · ${boot.javaRuntimes[0].vendor}`
              : "не найдена"
          }
          hint={`Найдено рантаймов: ${boot?.javaRuntimes.length ?? 0}`}
        />
      </div>

      {/* ================= НИЖНЯЯ СЕТКА ================= */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
        {/* Что будет запущено */}
        <div className="card self-start p-5 xl:col-span-2">
          <SectionTitle
            title="Готово к запуску"
            subtitle="Параметры, которые реально уйдут в Java-процесс"
            right={
              <button className="btn-ghost" onClick={() => setPage("settings")}>
                Настройки <ArrowRight size={14} />
              </button>
            }
          />
          {preview ? (
            <div className="grid grid-cols-2 gap-2 text-[12.5px] sm:grid-cols-3">
              {[
                ["Версия", preview.versionId],
                ["Java", `${preview.requiredJava}+`],
                ["Память", `${preview.memoryMb} МБ`],
                ["Библиотек", String(preview.libraryCount)],
                ["Classpath", `${preview.classpathSize} файлов`],
                ["Индекс ассетов", preview.assetIndex],
              ].map(([k, v]) => (
                <div key={k} className="glass-soft rounded-xl px-3 py-2">
                  <div className="label">{k}</div>
                  <div className="truncate font-mono text-[12px]">{v}</div>
                </div>
              ))}
              <div className="col-span-2 glass-soft rounded-xl px-3 py-2 sm:col-span-3">
                <div className="label">Main Class</div>
                <div className="truncate font-mono text-[12px]">{preview.mainClass}</div>
              </div>
              {preview.jvmArgs && (
                <div className="col-span-2 glass-soft rounded-xl px-3 py-2 sm:col-span-3">
                  <div className="label">JVM-аргументы</div>
                  <div className="break-words font-mono text-[12px]">{preview.jvmArgs}</div>
                </div>
              )}
            </div>
          ) : (
            <div className="glass-soft flex items-center gap-3 rounded-xl px-4 py-5 text-[12.5px] text-[rgb(var(--muted))]">
              <ShieldAlert size={16} />
              {isTauri
                ? "Выберите профиль, чтобы увидеть точные параметры запуска."
                : "Параметры запуска доступны только в приложении (демо-режим в браузере)."}
            </div>
          )}

          <div className="mt-4 flex flex-wrap items-center gap-2">
            <button
              className="btn-ghost border border-white/10"
              onClick={() => setPage("mods")}
              disabled={!selected}
            >
              <Gamepad2 size={14} /> Моды профиля
            </button>
            <button
              className="btn-ghost border border-white/10"
              onClick={async () => {
                try {
                  const r = await api.verifyVersion(selected?.versionId ?? "");
                  toast(
                    r.healthy ? "success" : "error",
                    r.healthy ? "Файлы в порядке" : "Найдены проблемы",
                    r.healthy
                      ? `Проверено файлов: ${r.checkedFiles}`
                      : `Отсутствует: ${r.missing.length}, повреждено: ${r.corrupt.length}`
                  );
                } catch (e) {
                  toast("error", "Проверка не удалась", (e as Error).message);
                }
              }}
              disabled={!selected}
            >
              <RefreshCw size={14} /> Проверить целостность
            </button>
            <button
              className="btn-ghost border border-white/10"
              onClick={() => void refreshBoot()}
            >
              <Cpu size={14} /> Обновить данные
            </button>
          </div>
        </div>

        {/* Новости */}
        <div className="card flex flex-col p-5">
          <SectionTitle title="Новости Minecraft" subtitle="Официальный RSS Mojang" />
          <div className="flex flex-1 flex-col gap-2 overflow-y-auto pr-1">
            {news.length === 0 && (
              <div className="glass-soft rounded-xl px-3 py-4 text-[12.5px] text-[rgb(var(--muted))]">
                Новости не загрузились — проверьте подключение к интернету.
              </div>
            )}
            {news.map((n) => (
              <a
                key={n.title}
                href={n.link}
                target="_blank"
                rel="noreferrer"
                className="glass-soft group rounded-xl p-3 transition-colors hover:border-accent/40"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="label">{n.category}</span>
                  <ExternalLink size={12} className="opacity-0 transition-opacity group-hover:opacity-70" />
                </div>
                <div className="mt-1 line-clamp-2 text-[13px] font-medium leading-snug">
                  {n.title}
                </div>
                <p className="mt-1 line-clamp-2 text-[11.5px] leading-relaxed text-[rgb(var(--muted))]">
                  {n.summary}
                </p>
              </a>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
