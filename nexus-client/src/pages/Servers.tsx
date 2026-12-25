import { motion } from "framer-motion";
import { Play, Plus, Star, Trash2, Wifi } from "lucide-react";
import { useEffect, useState } from "react";
import { Chip, EmptyState, SectionTitle, Spinner } from "../components/ui";
import { formatDate } from "../hooks/useEvents";
import { useStore } from "../hooks/useStore";
import { api } from "../services/api";
import type { ServerEntry } from "../types";

export function Servers() {
  const boot = useStore((s) => s.boot);
  const session = useStore((s) => s.session);
  const toast = useStore((s) => s.toast);
  const setPage = useStore((s) => s.setPage);
  const setLaunching = useStore((s) => s.setLaunching);
  const setRunning = useStore((s) => s.setRunning);

  const [servers, setServers] = useState<ServerEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const [instanceId, setInstanceId] = useState(boot?.instances[0]?.id ?? "");
  const [busy, setBusy] = useState<number | null>(null);

  const load = async () => {
    setLoading(true);
    try {
      setServers(await api.listServers());
    } catch (e) {
      toast("error", "Не удалось загрузить серверы", (e as Error).message);
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const add = async () => {
    if (!address.trim()) {
      toast("info", "Укажите адрес", "Например mc.hypixel.net");
      return;
    }
    try {
      await api.saveServer(name.trim(), address.trim(), instanceId || null);
      setName("");
      setAddress("");
      toast("success", "Сервер сохранён");
      await load();
    } catch (e) {
      toast("error", "Проверьте адрес", (e as Error).message);
    }
  };

  const join = async (server: ServerEntry) => {
    const targetInstance = server.instanceId ?? boot?.instances[0]?.id;
    if (!targetInstance) {
      toast("info", "Сначала создайте профиль", "Версии → Профиль");
      setPage("versions");
      return;
    }
    if (!session) {
      toast("error", "Нужен вход", "Подключите аккаунт Microsoft");
      setPage("settings");
      return;
    }
    setBusy(server.id);
    setLaunching(true);
    try {
      const res = await api.launch(targetInstance, true, server.address);
      setRunning(res.pid);
      await api.touchServer(server.id);
      toast("success", `Подключаемся к ${server.address}`, `PID ${res.pid}`);
    } catch (e) {
      setLaunching(false);
      toast("error", "Не удалось подключиться", (e as Error).message);
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="flex flex-col gap-4">
      <div className="card p-4">
        <SectionTitle
          title="Избранные серверы"
          subtitle="Адрес проверяется структурно (host:port), а подключение выполняется официальным аргументом --server."
        />
        <div className="flex flex-wrap items-end gap-2">
          <div className="w-[180px]">
            <div className="label mb-1.5">Название</div>
            <input
              className="field"
              placeholder="Hypixel"
              value={name}
              onChange={(e) => setName(e.target.value)}
            />
          </div>
          <div className="min-w-[200px] flex-1">
            <div className="label mb-1.5">Адрес</div>
            <input
              className="field font-mono"
              placeholder="mc.hypixel.net:25565"
              value={address}
              onChange={(e) => setAddress(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && void add()}
            />
          </div>
          <div className="w-[220px]">
            <div className="label mb-1.5">Профиль</div>
            <select
              className="field"
              value={instanceId}
              onChange={(e) => setInstanceId(e.target.value)}
            >
              {boot?.instances.length === 0 && <option value="">Нет профилей</option>}
              {boot?.instances.map((i) => (
                <option key={i.id} value={i.id} className="bg-[#111522]">
                  {i.name}
                </option>
              ))}
            </select>
          </div>
          <button className="btn-accent" onClick={() => void add()}>
            <Plus size={15} /> Добавить
          </button>
        </div>
      </div>

      {loading ? (
        <div className="card flex items-center justify-center gap-3 py-14 text-[rgb(var(--muted))]">
          <Spinner /> Загружаем серверы…
        </div>
      ) : servers.length === 0 ? (
        <EmptyState
          icon={<Wifi size={36} />}
          title="Список серверов пуст"
          hint="Добавьте адрес сервера выше — он сохранится в локальной базе и появится в этом списке."
        />
      ) : (
        <div className="flex flex-col gap-2">
          {servers.map((s, idx) => (
            <motion.div
              key={s.id}
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ delay: Math.min(idx * 0.02, 0.2) }}
              className="card flex flex-wrap items-center justify-between gap-3 px-4 py-3"
            >
              <div className="flex min-w-[200px] items-center gap-3">
                <button
                  onClick={async () => {
                    await api.toggleServerFavorite(s.id);
                    await load();
                  }}
                  className={`transition-colors ${
                    s.favorite ? "text-amber-300" : "text-[rgb(var(--muted))] hover:text-amber-200"
                  }`}
                  title="В избранное"
                >
                  <Star size={16} fill={s.favorite ? "currentColor" : "none"} />
                </button>
                <div>
                  <div className="flex items-center gap-2">
                    <span className="text-[13.5px] font-medium">{s.name}</span>
                    {s.favorite && <Chip tone="warn">избранное</Chip>}
                  </div>
                  <div className="font-mono text-[11.5px] text-[rgb(var(--muted))]">
                    {s.address}
                  </div>
                </div>
              </div>

              <div className="flex items-center gap-4">
                <div className="text-right text-[11px] text-[rgb(var(--muted))]">
                  <div>Заходов: {s.playCount}</div>
                  <div>{s.lastPlayedAt ? formatDate(s.lastPlayedAt) : "не заходили"}</div>
                </div>
                <button
                  className="btn-ghost border border-white/10"
                  onClick={() => void join(s)}
                  disabled={busy === s.id}
                >
                  {busy === s.id ? <Spinner size={13} /> : <Play size={14} />} Играть
                </button>
                <button
                  className="btn-ghost border border-white/10 text-rose-300/80 hover:text-rose-200"
                  onClick={async () => {
                    await api.deleteServer(s.id);
                    await load();
                  }}
                >
                  <Trash2 size={14} />
                </button>
              </div>
            </motion.div>
          ))}
        </div>
      )}
    </div>
  );
}
