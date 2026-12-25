import { create } from "zustand";
import { api } from "../services/api";
import { ApiError, isTauri } from "../services/bridge";
import type {
  AppSettings,
  Bootstrap,
  InstallProgress,
  NewsItem,
  SessionView,
} from "../types";

export type Page =
  | "dashboard"
  | "versions"
  | "mods"
  | "servers"
  | "screenshots"
  | "settings";

export interface Toast {
  id: number;
  kind: "info" | "success" | "error";
  title: string;
  message?: string;
}

interface StoreState {
  ready: boolean;
  demoMode: boolean;
  boot: Bootstrap | null;
  settings: AppSettings | null;
  session: SessionView | null;
  page: Page;
  progress: InstallProgress | null;
  launching: boolean;
  runningPid: number | null;
  news: NewsItem[];
  toasts: Toast[];
  consoleLines: string[];
  init: () => Promise<void>;
  setPage: (p: Page) => void;
  toast: (kind: Toast["kind"], title: string, message?: string) => void;
  dismiss: (id: number) => void;
  refreshSession: () => Promise<void>;
  refreshBoot: () => Promise<void>;
  applySettings: (s: AppSettings) => Promise<void>;
  setProgress: (p: InstallProgress | null) => void;
  setLaunching: (v: boolean) => void;
  setRunning: (pid: number | null) => void;
  pushConsole: (line: string) => void;
  clearConsole: () => void;
}

let toastSeq = 0;

export const useStore = create<StoreState>()((set, get) => ({
  ready: false,
  demoMode: !isTauri,
  boot: null,
  settings: null,
  session: null,
  page: "dashboard",
  progress: null,
  launching: false,
  runningPid: null,
  news: [],
  toasts: [],
  consoleLines: [],

  init: async () => {
    try {
      const boot = await api.bootstrap();
      document.documentElement.classList.toggle("light", boot.settings.theme === "light");
      document.documentElement.style.setProperty(
        "--ui-scale",
        String(boot.settings.uiScale)
      );
      set({
        boot,
        settings: boot.settings,
        ready: true,
        runningPid: boot.running?.pid ?? null,
      });
      // сессию и новости подтягиваем параллельно, не блокируя первый экран
      void get().refreshSession();
      void api
        .fetchNews()
        .then((news) => set({ news }))
        .catch(() => set({ news: [] }));
    } catch (e) {
      const err = e as ApiError;
      set({ ready: true });
      get().toast("error", "Не удалось загрузить состояние", err.message);
    }
  },

  setPage: (page) => set({ page }),

  toast: (kind, title, message) => {
    const id = ++toastSeq;
    set((s) => ({ toasts: [...s.toasts, { id, kind, title, message }] }));
    setTimeout(() => get().dismiss(id), kind === "error" ? 9000 : 4500);
  },

  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),

  refreshSession: async () => {
    try {
      const session = await api.currentSession();
      set({ session });
    } catch {
      set({ session: null });
    }
  },

  refreshBoot: async () => {
    try {
      const boot = await api.bootstrap();
      set({
        boot,
        settings: boot.settings,
        runningPid: boot.running?.pid ?? null,
      });
    } catch (e) {
      get().toast("error", "Ошибка обновления", (e as ApiError).message);
    }
  },

  applySettings: async (settings) => {
    const saved = await api.saveSettings(settings);
    document.documentElement.classList.toggle("light", saved.theme === "light");
    document.documentElement.style.setProperty("--ui-scale", String(saved.uiScale));
    set({ settings: saved });
  },

  setProgress: (progress) => set({ progress }),
  setLaunching: (launching) => set({ launching }),
  setRunning: (runningPid) => set({ runningPid }),

  pushConsole: (line) =>
    set((s) => ({
      consoleLines: [...s.consoleLines.slice(-400), line],
    })),

  clearConsole: () => set({ consoleLines: [] }),
}));
