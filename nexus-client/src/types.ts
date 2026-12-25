/** Типы, зеркалящие serde-структуры Rust (все — camelCase). */

export type Stage =
  | "resolve"
  | "java"
  | "libraries"
  | "client"
  | "assets"
  | "logging"
  | "natives"
  | "done";

export interface InstallProgress {
  stage: Stage;
  stageLabel: string;
  percent: number;
  doneBytes: number;
  totalBytes: number;
  speedBps: number;
  doneFiles: number;
  totalFiles: number;
  current: string;
  message: string;
}

export interface InstallReport {
  versionId: string;
  downloadedFiles: number;
  skippedFiles: number;
  downloadedBytes: number;
  durationMs: number;
  requiredJava: number;
  failures: string[];
}

export interface IntegrityReport {
  versionId: string;
  checkedFiles: number;
  missing: string[];
  corrupt: string[];
  healthy: boolean;
}

export interface Account {
  id: string;
  username: string;
  uuid: string;
  skinUrl: string | null;
  addedAt: number;
  lastUsedAt: number | null;
  active: boolean;
}

export interface SessionView {
  accountId: string;
  name: string;
  uuid: string;
  skinUrl: string | null;
  expiresAt: number;
  expired: boolean;
  keychainBackend: string;
}

export interface DeviceCodeView {
  userCode: string;
  verificationUri: string;
  message: string;
  expiresIn: number;
}

export interface Instance {
  id: string;
  name: string;
  versionId: string;
  loader: string;
  loaderVersion: string | null;
  gameDir: string;
  javaPath: string | null;
  ramMb: number;
  jvmArgs: string;
  width: number;
  height: number;
  fullscreen: boolean;
  vsync: boolean;
  fpsLimit: number;
  createdAt: number;
  lastPlayedAt: number | null;
  totalPlayMs: number;
}

export interface JavaRuntime {
  path: string;
  major: number;
  fullVersion: string;
  vendor: string;
  arch: string;
  managed: boolean;
}

export interface VersionView {
  id: string;
  versionType: string;
  releaseTime: string | null;
  installed: boolean;
  loader: string;
  url: string;
  sha1: string | null;
}

export interface LoaderBuild {
  version: string;
  stable: boolean;
  gameVersion: string;
}

export interface AppSettings {
  theme: "dark" | "light" | "system";
  language: "ru" | "en";
  microsoftClientId: string;
  lastInstanceId: string | null;
  closeLauncherOnLaunch: boolean;
  checkUpdates: boolean;
  downloadConcurrency: number;
  keepLogsDays: number;
  uiScale: number;
  accent: string;
  showSnapshots: boolean;
  keepBackups: number;
  telemetry: boolean;
}

export interface SystemSnapshot {
  totalRamBytes: number;
  usedRamBytes: number;
  freeRamBytes: number;
  cpuModel: string;
  cpuCores: number;
  loadAverage1m: number;
  temperatureC: number | null;
  notes: string[];
  timestampMs: number;
}

export interface Recommendation {
  ramMb: number;
  width: number;
  height: number;
  fpsLimit: number;
  vsync: boolean;
  jvmArgs: string;
  reason: string[];
}

export interface GameProcessStats {
  running: boolean;
  pid: number | null;
  cpuPercent: number;
  rssBytes: number;
  elapsedSecs: number;
  children: number;
}

export interface RunningView {
  pid: number;
  instanceId: string;
  versionId: string;
  startedAt: number;
}

export interface Bootstrap {
  appVersion: string;
  paths: {
    root: string;
    instances: string;
    versions: string;
    logs: string;
    assets: string;
  };
  settings: AppSettings;
  system: SystemSnapshot;
  accounts: Account[];
  activeAccount: Account | null;
  instances: Instance[];
  installedVersions: string[];
  javaRuntimes: JavaRuntime[];
  keychainBackend: string;
  running: RunningView | null;
  stats: { totalPlayMs: number; launchCount: number; accounts: number; instances: number };
  clientIdConfigured: boolean;
  platform: {
    os: string;
    osVersion: string;
    arch: string;
    appleSilicon: boolean;
    family: string;
  };
}

export interface InstalledMod {
  fileName: string;
  path: string;
  size: number;
  enabled: boolean;
  id: string | null;
  name: string | null;
  version: string | null;
  loader: string | null;
  mcVersion: string | null;
  description: string | null;
}

export interface ModConflict {
  kind: string;
  message: string;
  mods: string[];
}

export interface ModsView {
  mods: InstalledMod[];
  conflicts: ModConflict[];
  modsDir: string;
  enabledCount: number;
  totalCount: number;
}

export interface ModrinthHit {
  projectId: string;
  slug: string;
  title: string;
  description: string;
  author: string | null;
  downloads: number;
  iconUrl: string | null;
  categories: string[];
  versions: string[];
}

export interface ServerEntry {
  id: number;
  name: string;
  address: string;
  instanceId: string | null;
  favorite: boolean;
  lastPlayedAt: number | null;
  playCount: number;
}

export interface LaunchRecord {
  id: number;
  instanceId: string;
  versionId: string;
  startedAt: number;
  endedAt: number | null;
  durationMs: number;
  exitCode: number | null;
  crashed: boolean;
}

export interface DayStat {
  day: string;
  playMs: number;
  launches: number;
}

export interface Stats {
  totalPlayMs: number;
  launchCount: number;
  last7DaysMs: number;
  favoriteVersion: string | null;
  perDay: DayStat[];
}

export interface Screenshot {
  path: string;
  name: string;
  size: number;
  modifiedMs: number;
}

export interface NewsItem {
  title: string;
  link: string;
  date: string | null;
  summary: string;
  category: string;
}

export interface LaunchResult {
  pid: number;
  instanceId: string;
  versionId: string;
  historyId: number;
  logPath: string;
  commandPreview: string;
}

export interface LaunchPreview {
  versionId: string;
  mainClass: string;
  requiredJava: number;
  memoryMb: number;
  jvmArgs: string;
  libraryCount: number;
  assetIndex: string;
  classpathSize: number;
}

export interface LogFile {
  path: string;
  name: string;
  size: number;
  modifiedMs: number;
}
