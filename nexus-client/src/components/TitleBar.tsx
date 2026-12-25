import { useStore } from "../hooks/useStore";

/**
 * Верхняя полоса окна. На macOS кнопки управления окном рисует система
 * (titleBarStyle: Overlay), поэтому слева оставлен отступ под «светофор».
 */
export function TitleBar() {
  const demoMode = useStore((s) => s.demoMode);
  const page = useStore((s) => s.page);

  const titles: Record<string, string> = {
    dashboard: "Главная",
    versions: "Версии и лоадеры",
    mods: "Моды",
    servers: "Серверы",
    screenshots: "Скриншоты",
    settings: "Настройки",
  };

  return (
    <div className="drag-region flex h-11 shrink-0 items-center justify-between pl-[92px] pr-4">
      <div className="flex items-center gap-3">
        <span className="text-[11px] font-semibold uppercase tracking-[0.22em] text-[rgb(var(--muted))]">
          Nexus Client
        </span>
        <span className="h-3 w-px bg-white/10" />
        <span className="text-[12px] text-[rgb(var(--muted))]">{titles[page]}</span>
      </div>
      <div className="flex items-center gap-2">
        {demoMode && (
          <span className="chip border-amber-400/30 text-amber-200/90">
            Демо-режим · браузер
          </span>
        )}
      </div>
    </div>
  );
}
