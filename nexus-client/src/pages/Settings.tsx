import {
  AlertTriangle,
  BarChart3,
  Download,
  ExternalLink,
  FileText,
  FolderOpen,
  Info,
  KeyRound,
  Loader2,
  LogOut,
  Monitor,
  Moon,
  RefreshCw,
  Shield,
  Sparkles,
  Sun,
  Trash2,
  Wand2,
} from "lucide-react";
import { useEffect, useState } from "react";
import { Modal } from "../components/Modal";
import { Chip, SectionTitle, Slider, Spinner, Switch, StatCard } from "../components/ui";
import { formatBytes, formatDate, formatDuration } from "../hooks/useEvents";
import { useStore } from "../hooks/useStore";
import { api } from "../services/api";
import { isTauri } from "../services/bridge";
import logo from "../assets/logo.png";
import type {
  AppSettings,
  DeviceCodeView,
  LaunchRecord,
  LogFile,
  Recommendation,
  Stats,
} from "../types";

export function Settings() {
  const boot = useStore((s) => s.boot);
  const session = useStore((s) => s.session);
  const settings = useStore((s) => s.settings);
  const toast = useStore((s) => s.toast);
  const applySettings = useStore((s) => s.applySettings);
  const refreshSession = useStore((s) => s.refreshSession);
  const refreshBoot = useStore((s) => s.refreshBoot);

  const [clientId, setClientId] = useState(settings?.microsoftClientId ?? "");
  const [deviceCode, setDeviceCode] = useState<DeviceCodeView | null>(null);
  const [loginBusy, setLoginBusy] = useState(false);

  const [recommendation, setRecommendation] = useState<Recommendation | null>(null);
  const [usage, setUsage] = useState<Record<string, number> | null>(null);
  const [logs, setLogs] = useState<LogFile[]>([]);
  const [logContent, setLogContent] = useState<string | null>(null);
  const [stats, setStats] = useState<Stats | null>(null);
  const [history, setHistory] = useState<LaunchRecord[]>([]);

  useEffect(() => {
    void api
      .stats()
      .then(setStats)
      .catch(() => setStats(null));
    void api
      .listLogs()
      .then(setLogs)
      .catch(() => setLogs([]));
    void api
      .storageUsage()
      .then(setUsage)
      .catch(() => setUsage(null));
    void api
      .history(20)
      .then(setHistory)
      .catch(() => setHistory([]));
  }, []);

  if (!settings) {
    return (
      <div className="card flex items-center justify-center gap-3 py-16 text-[rgb(var(--muted))]">
        <Spinner /> Загружаем настройки…
      </div>
    );
  }

  const patch = async (next: Partial<AppSettings>) => {
    try {
      await applySettings({ ...settings, ...next });
    } catch (e) {
      toast("error", "Не удалось сохранить", (e as Error).message);
    }
  };

  const startLogin = async () => {
    if (!isTauri) {
      toast("info", "Только в приложении", "Вход через Microsoft работает в собранном Nexus Client");
      return;
    }
    setLoginBusy(true);
    try {
      const device = await api.beginLogin();
      setDeviceCode(device);
    } catch (e) {
      toast("error", "Не удалось начать вход", (e as Error).message);
    } finally {
      setLoginBusy(false);
    }
  };

  const saveClientId = async () => {
    try {
      const saved = await api.setClientId(clientId);
      await applySettings(saved);
      toast("success", "Client ID сохранён");
    } catch (e) {
      toast("error", "Проверьте Client ID", (e as Error).message);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      {/* ---------- Внешний вид ---------- */}
      <div className="card p-5">
        <SectionTitle
          title="Внешний вид"
          subtitle="Тема и масштаб интерфейса применяются мгновенно и сохраняются в базе"
        />
        <div className="grid gap-4 md:grid-cols-2">
          <div>
            <div className="label mb-2">Тема</div>
            <div className="flex gap-2">
              {(
                [
                  ["dark", "Тёмная", Moon],
                  ["light", "Светлая", Sun],
                  ["system", "Системная", Monitor],
                ] as const
              ).map(([id, label, Icon]) => (
                <button
                  key={id}
                  onClick={() => {
                    const resolved =
                      id === "system"
                        ? window.matchMedia("(prefers-color-scheme: light)").matches
                          ? "light"
                          : "dark"
                        : id;
                    void patch({ theme: resolved as AppSettings["theme"] });
                  }}
                  className={`flex flex-1 flex-col items-center gap-1.5 rounded-xl border px-3 py-3 text-[12px] transition-colors ${
                    settings.theme === id
                      ? "border-accent/60 bg-accent/10"
                      : "border-white/10 hover:border-white/20"
                  }`}
                >
                  <Icon size={16} />
                  {label}
                </button>
              ))}
            </div>
          </div>
          <div>
            <div className="label mb-2">Масштаб интерфейса</div>
            <Slider
              value={Math.round(settings.uiScale * 100)}
              min={85}
              max={135}
              step={5}
              suffix="%"
              onChange={(v) => void patch({ uiScale: v / 100 })}
            />
            <p className="mt-2 text-[11.5px] text-[rgb(var(--muted))]">
              Помогает на Retina-дисплеях MacBook Air 13" и внешних 4K-мониторах.
            </p>
          </div>
        </div>
      </div>

      {/* ---------- Аккаунт ---------- */}
      <div className="card p-5">
        <SectionTitle
          title="Аккаунт Microsoft"
          subtitle="Официальный OAuth 2.0 (device code). Токены хранятся в macOS Keychain, пароль никогда не запрашивается."
          right={
            session ? (
              <Chip tone="ok">вход выполнен</Chip>
            ) : (
              <Chip tone="warn">вход не выполнен</Chip>
            )
          }
        />

        <div className="grid gap-4 md:grid-cols-2">
          <div>
            <div className="label mb-2">Azure Application (client) ID</div>
            <div className="flex gap-2">
              <input
                className="field font-mono"
                placeholder="xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx"
                value={clientId}
                onChange={(e) => setClientId(e.target.value)}
              />
              <button className="btn-ghost border border-white/10" onClick={() => void saveClientId()}>
                Сохранить
              </button>
            </div>
            <p className="mt-2 text-[11.5px] leading-relaxed text-[rgb(var(--muted))]">
              Без собственного Client ID вход невозможен: Mojang не выдаёт публичный client id
              третьим сторонам. Инструкция — <span className="font-mono">docs/MICROSOFT_OAUTH_SETUP.md</span>.
            </p>
          </div>

          <div className="flex flex-col justify-center gap-2">
            {session ? (
              <>
                <div className="glass-soft rounded-xl px-3 py-2.5">
                  <div className="label">Профиль</div>
                  <div className="text-[13px] font-medium">{session.name}</div>
                  <div className="font-mono text-[11px] text-[rgb(var(--muted))]">{session.uuid}</div>
                </div>
                <div className="flex gap-2">
                  <button
                    className="btn-ghost flex-1 border border-white/10"
                    onClick={async () => {
                      await api.refreshSession();
                      await refreshSession();
                      toast("success", "Сессия обновлена");
                    }}
                  >
                    <RefreshCw size={14} /> Обновить токен
                  </button>
                  <button
                    className="btn-ghost flex-1 border border-white/10 text-rose-300/80"
                    onClick={async () => {
                      await api.logout();
                      await refreshSession();
                      await refreshBoot();
                      toast("info", "Вы вышли из аккаунта");
                    }}
                  >
                    <LogOut size={14} /> Выйти
                  </button>
                </div>
              </>
            ) : (
              <button className="btn-accent" onClick={() => void startLogin()} disabled={loginBusy}>
                {loginBusy ? <Loader2 size={15} className="animate-spin" /> : <KeyRound size={15} />}
                Войти через Microsoft
              </button>
            )}
            <p className="text-[11px] text-[rgb(var(--muted))]">
              Хранилище секретов: <span className="font-mono">{boot?.keychainBackend ?? "keychain"}</span>
              {boot?.keychainBackend === "memory" && " (только для разработки — не сохраняется между запусками)"}
            </p>
          </div>
        </div>
      </div>

      {/* ---------- Загрузки ---------- */}
      <div className="card p-5">
        <SectionTitle
          title="Загрузки и обслуживание"
          subtitle="Параллельность, хранение логов и бэкапов"
          right={
            <button
              className="btn-ghost border border-white/10"
              onClick={async () => {
                try {
                  const r = await api.recommendSettings();
                  setRecommendation(r);
                } catch (e) {
                  toast("error", "Не удалось получить рекомендации", (e as Error).message);
                }
              }}
            >
              <Wand2 size={14} /> Рекомендации
            </button>
          }
        />
        <div className="grid gap-5 md:grid-cols-2">
          <div>
            <div className="label mb-2">Параллельных загрузок</div>
            <Slider
              value={settings.downloadConcurrency}
              min={2}
              max={24}
              onChange={(v) => void patch({ downloadConcurrency: v })}
            />
            <div className="mt-4">
              <Switch
                checked={settings.checkUpdates}
                label="Проверять обновления лаунчера"
                hint="Лаунчер не скачивает обновления без вашего подтверждения"
                onChange={(v) => void patch({ checkUpdates: v })}
              />
              <Switch
                checked={settings.showSnapshots}
                label="Показывать снапшоты"
                hint="Нестабильные версии Mojang в списке версий"
                onChange={(v) => void patch({ showSnapshots: v })}
              />
              <Switch
                checked={settings.telemetry}
                label="Анонимная диагностика"
                hint="По умолчанию выключена. Лаунчер не отправляет данные без согласия"
                onChange={(v) => void patch({ telemetry: v })}
              />
            </div>
          </div>
          <div className="flex flex-col gap-2">
            {recommendation && (
              <div className="glass-soft rounded-xl p-3">
                <div className="label mb-1">Рекомендация для этой системы</div>
                <div className="text-[12.5px]">
                  RAM: <b>{recommendation.ramMb} МБ</b> · окно{" "}
                  <b>
                    {recommendation.width}×{recommendation.height}
                  </b>{" "}
                  · VSync {recommendation.vsync ? "вкл" : "выкл"}
                </div>
                <div className="mt-1 font-mono text-[11px] text-[rgb(var(--muted))]">
                  {recommendation.jvmArgs}
                </div>
                <ul className="mt-2 flex flex-col gap-0.5 text-[11px] text-[rgb(var(--muted))]">
                  {recommendation.reason.map((r) => (
                    <li key={r}>• {r}</li>
                  ))}
                </ul>
              </div>
            )}
            <div className="flex flex-wrap gap-2">
              <button
                className="btn-ghost border border-white/10"
                onClick={async () => {
                  try {
                    const r = await api.cleanTemp();
                    toast(
                      "success",
                      "Временные файлы удалены",
                      `Файлов: ${r.removedFiles}, освобождено ${formatBytes(r.freedBytes)}`
                    );
                    setUsage(await api.storageUsage());
                  } catch (e) {
                    toast("error", "Очистка не удалась", (e as Error).message);
                  }
                }}
              >
                <Trash2 size={14} /> Очистить временные файлы
              </button>
              <button
                className="btn-ghost border border-white/10"
                onClick={async () => {
                  try {
                    const path = await api.exportDiagnostics();
                    toast("success", "Диагностика экспортирована", path);
                  } catch (e) {
                    toast("error", "Экспорт не удался", (e as Error).message);
                  }
                }}
              >
                <FileText size={14} /> Экспорт диагностики
              </button>
              <button
                className="btn-ghost border border-white/10"
                onClick={() => void api.revealInFinder(boot?.paths.root ?? "").catch(() => {})}
              >
                <FolderOpen size={14} /> Папка данных
              </button>
            </div>

            {usage && (
              <div className="glass-soft rounded-xl p-3">
                <div className="label mb-1">Занято на диске</div>
                <div className="grid grid-cols-2 gap-1 text-[11.5px] text-[rgb(var(--muted))]">
                  <span>Версии: {formatBytes(usage.versions ?? 0)}</span>
                  <span>Библиотеки: {formatBytes(usage.libraries ?? 0)}</span>
                  <span>Ассеты: {formatBytes(usage.assets ?? 0)}</span>
                  <span>Профили: {formatBytes(usage.instances ?? 0)}</span>
                  <span>Java: {formatBytes(usage.java ?? 0)}</span>
                  <span>Логи: {formatBytes(usage.logs ?? 0)}</span>
                </div>
              </div>
            )}
          </div>
        </div>
      </div>

      {/* ---------- Статистика ---------- */}
      <div className="card p-5">
        <SectionTitle title="Статистика" subtitle="Считается по истории запусков в локальной базе" />
        <div className="mb-3 grid grid-cols-2 gap-3 md:grid-cols-4">
          <StatCard
            icon={<BarChart3 size={16} />}
            label="Всего в игре"
            value={stats ? formatDuration(stats.totalPlayMs) : "—"}
          />
          <StatCard
            icon={<Sparkles size={16} />}
            label="Запусков"
            value={String(stats?.launchCount ?? 0)}
          />
          <StatCard
            icon={<Monitor size={16} />}
            label="За 7 дней"
            value={stats ? formatDuration(stats.last7DaysMs) : "—"}
          />
          <StatCard
            icon={<Download size={16} />}
            label="Любимая версия"
            value={stats?.favoriteVersion ?? "—"}
          />
        </div>
        {stats && (
          <div className="flex h-[92px] items-end gap-2">
            {stats.perDay.map((d) => {
              const max = Math.max(...stats.perDay.map((x) => x.playMs), 1);
              const h = Math.max(4, (d.playMs / max) * 84);
              return (
                <div key={d.day} className="flex flex-1 flex-col items-center gap-1">
                  <div
                    className="w-full rounded-t-md"
                    style={{
                      height: h,
                      background: "linear-gradient(180deg,#8B5CF6,#38BDF8)",
                      opacity: d.playMs > 0 ? 1 : 0.25,
                    }}
                    title={`${d.day}: ${formatDuration(d.playMs)}`}
                  />
                  <span className="text-[10px] text-[rgb(var(--muted))]">
                    {d.day.slice(5)}
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* ---------- История запусков ---------- */}
      <div className="card p-5">
        <SectionTitle
          title="История запусков"
          subtitle="Реальные записи из локальной базы: когда, какая версия, сколько длилось"
          right={<Chip tone="neutral">{history.length} записей</Chip>}
        />
        {history.length === 0 ? (
          <p className="py-6 text-center text-[13px] text-[rgb(var(--muted))]">
            Пока пусто — первый запуск появится здесь автоматически.
          </p>
        ) : (
          <div className="divide-y divide-white/[0.06] overflow-hidden rounded-xl border border-white/[0.08]">
            {history.map((h) => (
              <div
                key={h.id}
                className="flex flex-wrap items-center gap-3 px-4 py-2.5 text-[13px] transition-colors hover:bg-white/[0.03]"
              >
                <span
                  className={`h-2 w-2 shrink-0 rounded-full ${
                    h.crashed ? "bg-rose-400" : h.endedAt ? "bg-emerald-400" : "bg-amber-400"
                  }`}
                />
                <span className="min-w-[130px] font-medium">{h.versionId}</span>
                <span className="text-[rgb(var(--muted))]">{formatDate(h.startedAt)}</span>
                <span className="ml-auto text-[rgb(var(--muted))]">
                  {formatDuration(h.durationMs)}
                </span>
                <span className="w-[92px] text-right text-[12px] text-[rgb(var(--muted))]">
                  {h.crashed ? "сбой" : h.exitCode != null ? `код ${h.exitCode}` : "—"}
                </span>
              </div>
            ))}
          </div>
        )}
      </div>

      {/* ---------- Логи ---------- */}
      <div className="card p-5">
        <SectionTitle
          title="Логи"
          subtitle="Файлы в папке logs. Читаются только они — произвольные пути запрещены."
          right={
            <button
              className="btn-ghost border border-white/10"
              onClick={async () => setLogs(await api.listLogs())}
            >
              <RefreshCw size={14} /> Обновить
            </button>
          }
        />
        {logs.length === 0 ? (
          <p className="text-[12.5px] text-[rgb(var(--muted))]">
            Логов пока нет — они появятся после первого запуска игры.
          </p>
        ) : (
          <div className="flex flex-col gap-1.5">
            {logs.slice(0, 8).map((l) => (
              <button
                key={l.path}
                onClick={async () => setLogContent(await api.readLog(l.path))}
                className="glass-soft flex items-center justify-between rounded-xl px-3 py-2 text-left transition-colors hover:border-accent/40"
              >
                <span className="font-mono text-[11.5px]">{l.name}</span>
                <span className="text-[11px] text-[rgb(var(--muted))]">
                  {formatBytes(l.size)} · {formatDate(l.modifiedMs)}
                </span>
              </button>
            ))}
          </div>
        )}
      </div>

      {/* ---------- О приложении и честные ограничения ---------- */}
      <div className="card p-5">
        <div className="mb-4 flex items-center gap-4">
          <img
            src={logo}
            alt="Nexus Client"
            width={56}
            height={56}
            className="rounded-2xl shadow-lg shadow-black/40"
          />
          <div className="text-[12px] leading-relaxed text-[rgb(var(--muted))]">
            Rust + Tauri 2 · React 18 · SQLite · Keychain
            <br />
            Лаунчер не изменяет клиент Minecraft и не обещает «ускорения игры» —
            ускоряется только установка, проверка файлов и запуск.
          </div>
        </div>
        <SectionTitle
          title={`Nexus Client ${boot?.appVersion ?? ""}`}
          subtitle={`Tauri 2 · Rust · React · SQLite${
            boot?.platform?.osVersion
              ? ` · macOS ${boot.platform.osVersion} · ${boot.platform.arch}`
              : ""
          }`}
        />
        <div className="grid gap-3 md:grid-cols-2">
          <div className="glass-soft rounded-xl p-3 text-[12px] leading-relaxed">
            <div className="mb-1 flex items-center gap-1.5 font-medium">
              <Shield size={13} className="text-emerald-300" /> Безопасность
            </div>
            <ul className="flex flex-col gap-0.5 text-[rgb(var(--muted))]">
              <li>• Токены только в Keychain, в SQLite их нет</li>
              <li>• SHA-1 проверка клиента, библиотек и ассетов</li>
              <li>• Защита от path traversal при распаковке и модах</li>
              <li>• JVM-аргументы фильтруются (-javaagent и подобное запрещены)</li>
              <li>• Загрузка модов только с cdn.modrinth.com</li>
            </ul>
          </div>
          <div className="glass-soft rounded-xl p-3 text-[12px] leading-relaxed">
            <div className="mb-1 flex items-center gap-1.5 font-medium">
              <AlertTriangle size={13} className="text-amber-300" /> Ограничения (честно)
            </div>
            <ul className="flex flex-col gap-0.5 text-[rgb(var(--muted))]">
              <li>• Температура CPU недоступна: нужны приватные API macOS</li>
              <li>• Нужен свой Azure Client ID для входа Microsoft</li>
              <li>• OptiFine не скачивается автоматически (нет открытой лицензии)</li>
              <li>• Для Forge/NeoForge требуется установленная Java 17+</li>
              <li>• Распространение .dmg требует подписи Developer ID</li>
            </ul>
          </div>
        </div>
        <div className="mt-3 flex flex-wrap items-center gap-2 text-[11.5px] text-[rgb(var(--muted))]">
          <Info size={13} />
          <span>Данные: {boot?.paths.root}</span>
          <button
            className="text-accent hover:underline"
            onClick={() => void api.revealInFinder(boot?.paths.root ?? "").catch(() => {})}
          >
            открыть в Finder
          </button>
        </div>
      </div>

      {/* ---------- Модалка кода устройства ---------- */}
      <Modal
        open={deviceCode !== null}
        onClose={() => setDeviceCode(null)}
        title="Вход через Microsoft"
        subtitle="Откройте ссылку в браузере и введите код. Лаунчер ждёт подтверждения — пароль вводится только на сайте Microsoft."
      >
        <div className="flex flex-col gap-3">
          <div className="glass-soft rounded-xl p-4 text-center">
            <div className="label mb-1">Код</div>
            <div className="font-mono text-[26px] font-bold tracking-[0.18em] text-accent">
              {deviceCode?.userCode}
            </div>
          </div>
          <a
            className="btn-accent"
            href={deviceCode?.verificationUri}
            target="_blank"
            rel="noreferrer"
          >
            <ExternalLink size={15} /> Открыть microsoft.com/link
          </a>
          <div className="flex items-center justify-center gap-2 text-[12px] text-[rgb(var(--muted))]">
            <Spinner size={12} /> Ожидаем подтверждения…
          </div>
          <button
            className="btn-ghost border border-white/10"
            onClick={async () => {
              await api.cancelLogin();
              setDeviceCode(null);
            }}
          >
            Отменить вход
          </button>
        </div>
      </Modal>

      {/* ---------- Просмотр лога ---------- */}
      <Modal
        open={logContent !== null}
        onClose={() => setLogContent(null)}
        title="Лог игры"
        width={760}
      >
        <pre className="max-h-[55vh] overflow-auto rounded-xl bg-black/45 p-3 font-mono text-[11.5px] leading-relaxed text-[rgb(var(--muted))]">
          {logContent}
        </pre>
      </Modal>
    </div>
  );
}
