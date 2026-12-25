import { motion } from "framer-motion";
import {
  Boxes,
  Image,
  LayoutDashboard,
  Package,
  Server,
  Settings as SettingsIcon,
  ShieldCheck,
} from "lucide-react";
import { useStore, type Page } from "../hooks/useStore";
import { Avatar } from "./Avatar";

const NAV: Array<{ id: Page; label: string; icon: typeof Boxes }> = [
  { id: "dashboard", label: "Главная", icon: LayoutDashboard },
  { id: "versions", label: "Версии", icon: Boxes },
  { id: "mods", label: "Моды", icon: Package },
  { id: "servers", label: "Серверы", icon: Server },
  { id: "screenshots", label: "Скриншоты", icon: Image },
  { id: "settings", label: "Настройки", icon: SettingsIcon },
];

export function Sidebar() {
  const page = useStore((s) => s.page);
  const setPage = useStore((s) => s.setPage);
  const session = useStore((s) => s.session);
  const activeAccount = useStore((s) => s.boot?.activeAccount ?? null);
  const keychain = useStore((s) => s.boot?.keychainBackend ?? "keychain");

  const name = session?.name ?? activeAccount?.username ?? "Не выполнен вход";
  const skin = session?.skinUrl ?? activeAccount?.skinUrl ?? null;

  return (
    <aside className="flex w-[228px] shrink-0 flex-col gap-2 px-3 pb-3">
      <div className="card flex flex-col gap-1 p-2">
        {NAV.map(({ id, label, icon: Icon }) => {
          const active = page === id;
          return (
            <button
              key={id}
              onClick={() => setPage(id)}
              className={`relative flex items-center gap-3 rounded-xl px-3 py-2.5 text-left text-[13.5px] font-medium transition-colors ${
                active
                  ? "text-white"
                  : "text-[rgb(var(--muted))] hover:text-[rgb(var(--text))]"
              }`}
            >
              {active && (
                <motion.span
                  layoutId="nav-active"
                  className="absolute inset-0 rounded-xl border border-white/10"
                  style={{
                    background:
                      "linear-gradient(135deg, rgba(139,92,246,0.26), rgba(56,189,248,0.14))",
                    boxShadow: "0 8px 26px rgba(139,92,246,0.24)",
                  }}
                  transition={{ type: "spring", stiffness: 420, damping: 34 }}
                />
              )}
              <Icon size={17} className="relative z-10" strokeWidth={2} />
              <span className="relative z-10">{label}</span>
            </button>
          );
        })}
      </div>

      <div className="mt-auto card p-3">
        <button
          onClick={() => setPage("settings")}
          className="flex w-full items-center gap-3 rounded-xl p-1 text-left transition-colors hover:bg-white/[0.04]"
        >
          <Avatar skinUrl={skin} name={name} size={38} />
          <div className="min-w-0 flex-1">
            <div className="truncate text-[13px] font-semibold">{name}</div>
            <div className="flex items-center gap-1 text-[11px] text-[rgb(var(--muted))]">
              <ShieldCheck size={11} />
              <span className="truncate">
                {session ? `Вход · ${keychain}` : "Microsoft не подключён"}
              </span>
            </div>
          </div>
        </button>
      </div>
    </aside>
  );
}
