/** Типизированные обёртки над IPC-командами Rust-бэкенда. */
import { call } from "./bridge";
import type {
  AppSettings,
  Bootstrap,
  DeviceCodeView,
  GameProcessStats,
  InstalledMod,
  Instance,
  IntegrityReport,
  InstallReport,
  JavaRuntime,
  LaunchPreview,
  LaunchRecord,
  LaunchResult,
  LoaderBuild,
  LogFile,
  ModConflict,
  ModrinthHit,
  ModsView,
  NewsItem,
  Recommendation,
  Screenshot,
  ServerEntry,
  SessionView,
  Stats,
  SystemSnapshot,
  VersionView,
} from "../types";

export const api = {
  // --- система ---
  bootstrap: () => call<Bootstrap>("bootstrap"),
  systemSnapshot: () => call<SystemSnapshot>("system_snapshot"),
  recommendSettings: () => call<Recommendation>("recommend_settings"),
  javaRuntimes: () => call<JavaRuntime[]>("java_runtimes"),
  validateJavaPath: (path: string) =>
    call<JavaRuntime>("validate_java_path", { path }),
  installJava: (major: number) => call<string>("install_java", { major }),
  cancelOperation: (key: string) => call<boolean>("cancel_operation", { key }),
  revealInFinder: (path: string) => call<void>("reveal_in_finder", { path }),
  exportDiagnostics: () => call<string>("export_diagnostics"),
  cleanTemp: () => call<{ removedFiles: number; freedBytes: number }>("clean_temp"),
  storageUsage: () => call<Record<string, number>>("storage_usage"),

  // --- версии и лоадеры ---
  fetchVersions: (includeSnapshots: boolean) =>
    call<VersionView[]>("fetch_versions", { includeSnapshots }),
  installedVersions: () => call<string[]>("installed_versions"),
  installVersion: (versionId: string, verifyAll = false) =>
    call<InstallReport>("install_version", { versionId, verifyAll }),
  cancelInstall: (versionId: string) =>
    call<boolean>("cancel_install", { versionId }),
  cancelAll: () => call<void>("cancel_all"),
  verifyVersion: (versionId: string) =>
    call<IntegrityReport>("verify_version", { versionId }),
  removeVersion: (versionId: string) =>
    call<void>("remove_version", { versionId }),
  loaderBuilds: (kind: string, gameVersion: string) =>
    call<LoaderBuild[]>("loader_builds", { kind, gameVersion }),
  installLoader: (kind: string, gameVersion: string, loaderVersion: string) =>
    call<string>("install_loader", { kind, gameVersion, loaderVersion }),

  // --- авторизация ---
  setClientId: (clientId: string) =>
    call<AppSettings>("set_client_id", { clientId }),
  beginLogin: () => call<DeviceCodeView>("begin_login"),
  cancelLogin: () => call<boolean>("cancel_login"),
  currentSession: () => call<SessionView | null>("current_session"),
  refreshSession: () => call<SessionView | null>("refresh_session"),
  logout: () => call<void>("logout"),
  listAccounts: () => call<Bootstrap["accounts"]>("list_accounts"),
  setActiveAccount: (accountId: string) =>
    call<void>("set_active_account", { accountId }),
  removeAccount: (accountId: string) =>
    call<void>("remove_account", { accountId }),

  // --- профили и запуск ---
  listInstances: () => call<Instance[]>("list_instances"),
  saveInstance: (instance: Instance) =>
    call<Instance>("save_instance", { instance }),
  createInstance: (name: string, versionId: string, ramMb: number) =>
    call<Instance>("create_instance", { name, versionId, ramMb }),
  deleteInstance: (instanceId: string) =>
    call<void>("delete_instance", { instanceId }),
  launch: (instanceId: string, autoInstallJava: boolean, server?: string) =>
    call<LaunchResult>("launch", {
      instanceId,
      autoInstallJava,
      server: server ?? null,
    }),
  killGame: () => call<boolean>("kill_game"),
  gameStatus: () => call<GameProcessStats>("game_status"),
  previewLaunch: (instanceId: string) =>
    call<LaunchPreview>("preview_launch", { instanceId }),

  // --- моды ---
  listMods: (instanceId: string) => call<ModsView>("list_mods", { instanceId }),
  toggleMod: (instanceId: string, fileName: string, enable: boolean) =>
    call<string>("toggle_mod", { instanceId, fileName, enable }),
  deleteMod: (instanceId: string, fileName: string) =>
    call<void>("delete_mod", { instanceId, fileName }),
  importMod: (instanceId: string, sourcePath: string) =>
    call<string>("import_mod", { instanceId, sourcePath }),
  searchMods: (query: string, loader?: string, gameVersion?: string) =>
    call<ModrinthHit[]>("search_mods", { query, loader, gameVersion }),
  installMod: (
    instanceId: string,
    projectId: string,
    loader?: string,
    gameVersion?: string
  ) => call<string>("install_mod", { instanceId, projectId, loader, gameVersion }),
  backupMods: (instanceId: string) =>
    call<string>("backup_mods", { instanceId }),
  modSanityCheck: (instanceId: string) =>
    call<ModConflict[]>("mod_sanity_check", { instanceId }),

  // --- серверы ---
  listServers: () => call<ServerEntry[]>("list_servers"),
  saveServer: (name: string, address: string, instanceId?: string | null) =>
    call<number>("save_server", { name, address, instanceId: instanceId ?? null }),
  toggleServerFavorite: (id: number) =>
    call<boolean>("toggle_server_favorite", { id }),
  deleteServer: (id: number) => call<void>("delete_server", { id }),
  touchServer: (id: number) => call<void>("touch_server", { id }),

  // --- статистика, логи, новости ---
  history: (limit = 50) => call<LaunchRecord[]>("history", { limit }),
  stats: () => call<Stats>("stats"),
  listScreenshots: (instanceId?: string) =>
    call<Screenshot[]>("list_screenshots", { instanceId: instanceId ?? null }),
  listLogs: () => call<LogFile[]>("list_logs"),
  readLog: (path: string, lines = 400) =>
    call<string>("read_log", { path, lines }),
  fetchNews: () => call<NewsItem[]>("fetch_news"),

  // --- настройки ---
  getSettings: () => call<AppSettings>("get_settings"),
  saveSettings: (settings: AppSettings) =>
    call<AppSettings>("save_settings", { settings }),
};

export type Api = typeof api;
export type { InstalledMod };
