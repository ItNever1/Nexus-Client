/**
 * ДЕМО-ДАННЫЕ ДЛЯ БРАУЗЕРА.
 *
 * Используются ТОЛЬКО когда приложение открыто в обычном браузере (без Tauri IPC) —
 * например, для предпросмотра интерфейса. В собранном .app всегда работает
 * настоящий Rust-бэкенд, и этот файл в логику не попадает.
 */
import type {
  Account,
  AppSettings,
  Bootstrap,
  InstalledMod,
  Instance,
  JavaRuntime,
  LaunchRecord,
  ModrinthHit,
  NewsItem,
  Screenshot,
  ServerEntry,
  Stats,
  SystemSnapshot,
  VersionView,
} from "../types";

const GB = 1024 ** 3;
const now = Date.now();

export const demoSystem: SystemSnapshot = {
  totalRamBytes: 24 * GB,
  usedRamBytes: 15.4 * GB,
  freeRamBytes: 8.6 * GB,
  cpuModel: "Apple M3 Pro",
  cpuCores: 12,
  loadAverage1m: 1.42,
  temperatureC: null,
  notes: [
    "Температура CPU не читается: на macOS для этого нужен приватный SMC/IOKit API, который лаунчер не использует.",
  ],
  timestampMs: now,
};

export const demoSettings: AppSettings = {
  theme: "dark",
  language: "ru",
  microsoftClientId: "",
  lastInstanceId: "inst-main",
  closeLauncherOnLaunch: false,
  checkUpdates: true,
  downloadConcurrency: 8,
  keepLogsDays: 7,
  uiScale: 1,
  accent: "violet",
  showSnapshots: false,
  keepBackups: 5,
  telemetry: false,
};

export const demoAccounts: Account[] = [
  {
    id: "069a79f444e94726a5befca90e38aaf5",
    username: "Steve",
    uuid: "069a79f4-44e9-4726-a5be-fca90e38aaf5",
    skinUrl: null,
    addedAt: now - 86400000 * 12,
    lastUsedAt: now - 3600000,
    active: true,
  },
];

export const demoInstances: Instance[] = [
  {
    id: "inst-main",
    name: "Fabric 1.21.4",
    versionId: "fabric-loader-0.16.9-1.21.4",
    loader: "fabric",
    loaderVersion: "0.16.9",
    gameDir: "~/Library/Application Support/Nexus Client/instances/Fabric 1.21.4",
    javaPath: null,
    ramMb: 6144,
    jvmArgs: "-XX:+UseG1GC",
    width: 1920,
    height: 1080,
    fullscreen: false,
    vsync: true,
    fpsLimit: 0,
    createdAt: now - 86400000 * 20,
    lastPlayedAt: now - 3600000,
    totalPlayMs: 42 * 3600000,
  },
  {
    id: "inst-vanilla",
    name: "Vanilla 1.21.4",
    versionId: "1.21.4",
    loader: "vanilla",
    loaderVersion: null,
    gameDir: "~/Library/Application Support/Nexus Client/instances/Vanilla 1.21.4",
    javaPath: null,
    ramMb: 4096,
    jvmArgs: "",
    width: 1600,
    height: 900,
    fullscreen: false,
    vsync: true,
    fpsLimit: 0,
    createdAt: now - 86400000 * 5,
    lastPlayedAt: null,
    totalPlayMs: 0,
  },
];

export const demoVersions: VersionView[] = [
  ["1.21.4", "release", "2024-12-03", true],
  ["1.21.3", "release", "2024-10-23", false],
  ["1.21.1", "release", "2024-08-08", true],
  ["1.20.1", "release", "2023-06-12", true],
  ["1.8.9", "release", "2015-12-09", false],
  ["1.7.10", "release", "2014-06-26", false],
  ["25w03a", "snapshot", "2025-01-15", false],
].map(([id, type, date, installed]) => ({
  id: id as string,
  versionType: type as string,
  releaseTime: date as string,
  installed: installed as boolean,
  loader: "vanilla",
  url: "",
  sha1: null,
}));

export const demoJava: JavaRuntime[] = [
  {
    path: "/Library/Java/JavaVirtualMachines/temurin-21.jdk/Contents/Home/bin/java",
    major: 21,
    fullVersion: "21.0.5",
    vendor: "Temurin",
    arch: "aarch64",
    managed: false,
  },
  {
    path: "~/Library/Application Support/Nexus Client/java/java-runtime-delta-21.0.5/Contents/Home/bin/java",
    major: 21,
    fullVersion: "21.0.5",
    vendor: "Mojang",
    arch: "aarch64",
    managed: true,
  },
  {
    path: "/Library/Java/JavaVirtualMachines/zulu-17.jdk/Contents/Home/bin/java",
    major: 17,
    fullVersion: "17.0.13",
    vendor: "Zulu",
    arch: "aarch64",
    managed: false,
  },
];

export const demoMods: InstalledMod[] = [
  {
    fileName: "sodium-fabric-0.6.5.jar",
    path: "mods/sodium-fabric-0.6.5.jar",
    size: 1_240_000,
    enabled: true,
    id: "sodium",
    name: "Sodium",
    version: "0.6.5",
    loader: "fabric",
    mcVersion: "1.21.4",
    description: "Современный рендер-движок: выше FPS, меньше нагрузка на GPU.",
  },
  {
    fileName: "iris-1.8.8.jar",
    path: "mods/iris-1.8.8.jar",
    size: 2_100_000,
    enabled: true,
    id: "iris",
    name: "Iris Shaders",
    version: "1.8.8",
    loader: "fabric",
    mcVersion: "1.21.4",
    description: "Шейдеры с совместимостью с Sodium.",
  },
  {
    fileName: "lithium-fabric-0.14.3.jar",
    path: "mods/lithium-fabric-0.14.3.jar",
    size: 900_000,
    enabled: true,
    id: "lithium",
    name: "Lithium",
    version: "0.14.3",
    loader: "fabric",
    mcVersion: "1.21.4",
    description: "Оптимизация игровой логики и тиков.",
  },
  {
    fileName: "old-mod-1.16.jar.disabled",
    path: "mods/old-mod-1.16.jar.disabled",
    size: 320_000,
    enabled: false,
    id: "oldmod",
    name: "Old Mod",
    version: "1.0.0",
    loader: "fabric",
    mcVersion: "1.16.5",
    description: "Отключён: не совместим с текущей версией.",
  },
];

export const demoModrinth: ModrinthHit[] = [
  {
    projectId: "AANobbMI",
    slug: "sodium",
    title: "Sodium",
    description: "Modern rendering engine and optimizations for Minecraft.",
    author: "jellysquid3",
    downloads: 52_000_000,
    iconUrl: null,
    categories: ["optimization"],
    versions: ["1.21.4", "1.21.1", "1.20.1"],
  },
  {
    projectId: "YL57xq9U",
    slug: "iris",
    title: "Iris Shaders",
    description: "A modern shader pack loader for Minecraft.",
    author: "coderbot",
    downloads: 21_400_000,
    iconUrl: null,
    categories: ["graphics"],
    versions: ["1.21.4", "1.20.1"],
  },
  {
    projectId: "gvQqBUqZ",
    slug: "lithium",
    title: "Lithium",
    description: "No-compromises game logic and performance optimizations.",
    author: "jellysquid3",
    downloads: 18_900_000,
    iconUrl: null,
    categories: ["optimization"],
    versions: ["1.21.4"],
  },
];

export const demoServers: ServerEntry[] = [
  {
    id: 1,
    name: "Hypixel",
    address: "mc.hypixel.net",
    instanceId: "inst-main",
    favorite: true,
    lastPlayedAt: now - 7200000,
    playCount: 63,
  },
  {
    id: 2,
    name: "The Hive",
    address: "play.hivemc.com",
    instanceId: "inst-main",
    favorite: false,
    lastPlayedAt: now - 86400000 * 3,
    playCount: 12,
  },
  {
    id: 3,
    name: "Локальный сервер",
    address: "localhost:25565",
    instanceId: "inst-vanilla",
    favorite: false,
    lastPlayedAt: null,
    playCount: 0,
  },
];

export const demoHistory: LaunchRecord[] = Array.from({ length: 8 }).map((_, i) => ({
  id: 100 - i,
  instanceId: "inst-main",
  versionId: i % 3 === 0 ? "1.21.4" : "fabric-loader-0.16.9-1.21.4",
  startedAt: now - i * 86400000 - 3600000,
  endedAt: now - i * 86400000,
  durationMs: (40 + i * 7) * 60000,
  exitCode: 0,
  crashed: false,
}));

export const demoStats: Stats = {
  totalPlayMs: 42 * 3600000,
  launchCount: 63,
  last7DaysMs: 6.5 * 3600000,
  favoriteVersion: "fabric-loader-0.16.9-1.21.4",
  perDay: Array.from({ length: 7 }).map((_, i) => ({
    day: new Date(now - (6 - i) * 86400000).toISOString().slice(0, 10),
    playMs: (0.3 + ((i * 37) % 11) / 6) * 3600000,
    launches: 1 + ((i * 5) % 4),
  })),
};

export const demoScreenshots: Screenshot[] = Array.from({ length: 6 }).map((_, i) => ({
  path: `/demo/screenshot-${i}.png`,
  name: `2026-01-0${i + 1}_12.30.1${i}.png`,
  size: 1_800_000 + i * 90_000,
  modifiedMs: now - i * 86400000,
}));

export const demoNews: NewsItem[] = [
  {
    title: "Minecraft 1.21.4: The Garden Awakens",
    link: "https://www.minecraft.net/",
    date: "2024-12-03",
    summary:
      "Новый биом, обновлённые мобы и улучшения производительности. Лаунчер поддерживает версию сразу после релиза.",
    category: "Release",
  },
  {
    title: "Изменения в Java Edition: производительность и стабильность",
    link: "https://www.minecraft.net/",
    date: "2024-11-20",
    summary: "Список исправлений и оптимизаций в последнем снапшоте.",
    category: "Snapshot",
  },
  {
    title: "Fabric Loader 0.16.9 доступен",
    link: "https://fabricmc.net/",
    date: "2024-11-02",
    summary: "Обновление лоадера: совместимость с 1.21.4 и исправления.",
    category: "Mods",
  },
];

export const demoBootstrap: Bootstrap = {
  appVersion: "1.0.0",
  paths: {
    root: "~/Library/Application Support/Nexus Client",
    instances: "~/Library/Application Support/Nexus Client/instances",
    versions: "~/Library/Application Support/Nexus Client/versions",
    logs: "~/Library/Application Support/Nexus Client/logs",
    assets: "~/Library/Application Support/Nexus Client/assets",
  },
  settings: demoSettings,
  system: demoSystem,
  accounts: demoAccounts,
  activeAccount: demoAccounts[0],
  instances: demoInstances,
  installedVersions: ["1.21.4", "1.21.1", "1.20.1", "fabric-loader-0.16.9-1.21.4"],
  javaRuntimes: demoJava,
  keychainBackend: "memory",
  running: null,
  stats: { totalPlayMs: 42 * 3600000, launchCount: 63, accounts: 1, instances: 2 },
  clientIdConfigured: false,
  platform: {
    os: "macos",
    osVersion: "14.4.1",
    arch: "aarch64",
    appleSilicon: true,
    family: "unix",
  },
};
