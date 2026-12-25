import { AnimatePresence, motion } from "framer-motion";
import { useEffect } from "react";
import { ProgressOverlay } from "./components/ProgressOverlay";
import { Sidebar } from "./components/Sidebar";
import { TitleBar } from "./components/TitleBar";
import { Toasts } from "./components/Toasts";
import { useEvents } from "./hooks/useEvents";
import { useStore } from "./hooks/useStore";
import { Dashboard } from "./pages/Dashboard";
import { Mods } from "./pages/Mods";
import { Screenshots } from "./pages/Screenshots";
import { Servers } from "./pages/Servers";
import { Settings } from "./pages/Settings";
import { Versions } from "./pages/Versions";

const PAGES = {
  dashboard: Dashboard,
  versions: Versions,
  mods: Mods,
  servers: Servers,
  screenshots: Screenshots,
  settings: Settings,
} as const;

export default function App() {
  const page = useStore((s) => s.page);
  const ready = useStore((s) => s.ready);
  const init = useStore((s) => s.init);

  useEvents();

  useEffect(() => {
    void init();
  }, [init]);

  const Page = PAGES[page];

  return (
    <div className="app-canvas flex h-full w-full flex-col overflow-hidden">
      <TitleBar />
      <div className="flex min-h-0 flex-1">
        <Sidebar />
        <main className="min-w-0 flex-1 overflow-y-auto px-4 pb-5 pr-4">
          {!ready ? (
            <div className="flex h-full items-center justify-center text-[13px] text-[rgb(var(--muted))]">
              Загружаем Nexus Client…
            </div>
          ) : (
            <AnimatePresence mode="wait">
              <motion.div
                key={page}
                initial={{ opacity: 0, y: 10 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -8 }}
                transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }}
              >
                <Page />
              </motion.div>
            </AnimatePresence>
          )}
        </main>
      </div>
      <ProgressOverlay />
      <Toasts />
    </div>
  );
}
