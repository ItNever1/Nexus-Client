import { useEffect } from "react";
import { on } from "../services/bridge";
import { useStore } from "./useStore";
import type { InstallProgress, InstallReport } from "../types";

/** Подписка на события Rust-бэкенда: прогресс, логи игры, авторизация. */
export function useEvents() {
  const store = useStore;

  useEffect(() => {
    const unlisteners: Array<Promise<() => void>> = [];

    unlisteners.push(
      on<InstallProgress>("install:progress", (p) => store.getState().setProgress(p))
    );

    unlisteners.push(
      on<InstallReport>("install:done", (r) => {
        store.getState().setProgress(null);
        store.getState().setLaunching(false);
        store.getState().toast(
          "success",
          "Установка завершена",
          `${r.versionId}: скачано ${r.downloadedFiles} файлов, пропущено ${r.skippedFiles}` +
            (r.failures.length ? `, ошибок: ${r.failures.length}` : "")
        );
        void store.getState().refreshBoot();
      })
    );

    unlisteners.push(
      on<string>("install:error", (message) => {
        store.getState().setProgress(null);
        store.getState().setLaunching(false);
        store.getState().toast("error", "Ошибка установки", message);
      })
    );

    unlisteners.push(
      on<string>("game:log", (line) => store.getState().pushConsole(line))
    );

    unlisteners.push(
      on<{ code: number | null; durationMs: number; crashed: boolean }>(
        "game:exit",
        (info) => {
          store.getState().setRunning(null);
          store.getState().setLaunching(false);
          store.getState().setProgress(null);
          if (info.crashed) {
            store.getState().toast(
              "error",
              "Игра завершилась с ошибкой",
              `Код выхода: ${info.code ?? "неизвестен"}. Смотрите лог в разделе «Настройки → Логи».`
            );
          } else {
            store.getState().toast("info", "Игра закрыта", "Хорошей следующей сессии!");
          }
          void store.getState().refreshBoot();
        }
      )
    );

    unlisteners.push(
      on<{ code: string; message: string }>("auth:error", (e) => {
        store.getState().toast("error", "Не удалось войти", e.message);
      })
    );

    unlisteners.push(
      on("auth:cancelled", () => {
        store.getState().toast("info", "Вход отменён");
      })
    );

    unlisteners.push(
      on<{ name: string }>("auth:success", (view) => {
        store.getState().toast("success", `Вы вошли как ${view.name}`);
        void store.getState().refreshSession();
        void store.getState().refreshBoot();
      })
    );

    return () => {
      for (const p of unlisteners) {
        p.then((un) => un()).catch(() => {});
      }
    };
  }, [store]);
}

/** Форматирование, общее для страниц. */
export function formatBytes(bytes: number): string {
  if (!bytes || bytes < 0) return "0 Б";
  const units = ["Б", "КБ", "МБ", "ГБ", "ТБ"];
  let v = bytes;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${i === 0 ? v.toFixed(0) : v.toFixed(1)} ${units[i]}`;
}

export function formatDuration(ms: number): string {
  if (!ms || ms < 0) return "—";
  const totalMin = Math.floor(ms / 60000);
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  if (h === 0) return `${m} мин`;
  return `${h} ч ${m} мин`;
}

export function formatSpeed(bps: number): string {
  return `${formatBytes(bps)}/с`;
}

export function formatDate(ms: number | null): string {
  if (!ms) return "—";
  return new Date(ms).toLocaleString("ru-RU", {
    day: "2-digit",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
}
