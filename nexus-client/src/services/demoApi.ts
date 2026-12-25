/**
 * Демо-реализация IPC для запуска интерфейса в браузере.
 * В подписанном приложении не используется: там всегда настоящий Rust.
 */
import {
  demoBootstrap,
  demoHistory,
  demoInstances,
  demoJava,
  demoModrinth,
  demoMods,
  demoNews,
  demoScreenshots,
  demoServers,
  demoSettings,
  demoStats,
  demoSystem,
  demoVersions,
} from "./demo";
import type {
  AppSettings,
  Instance,
  IntegrityReport,
  InstallReport,
  LaunchPreview,
  LaunchResult,
  ModsView,
  Recommendation,
  SessionView,
  Stats,
} from "../types";

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Демо-режим: прогресс установки имитируется, но никуда не пишет. */
async function fakeInstall(versionId: string): Promise<InstallReport> {
  await wait(1200);
  return {
    versionId,
    downloadedFiles: 0,
    skippedFiles: 0,
    downloadedBytes: 0,
    durationMs: 1200,
    requiredJava: 21,
    failures: [],
  };
}

export async function demoInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  await wait(60);
  const a = args ?? {};
  switch (cmd) {
    case "bootstrap":
      return { ...demoBootstrap, system: demoSystem } as T;

    case "get_settings":
      return demoSettings as T;

    case "save_settings": {
      demoBootstrap.settings = a.settings as AppSettings;
      return demoBootstrap.settings as T;
    }

    case "set_client_id":
      demoBootstrap.settings = {
        ...demoBootstrap.settings,
        microsoftClientId: (a.clientId as string) ?? "",
      };
      return demoBootstrap.settings as T;

    case "fetch_versions":
      return demoVersions as T;

    case "installed_versions":
      return demoBootstrap.installedVersions as T;

    case "install_version":
      return (await fakeInstall(a.versionId as string)) as T;

    case "verify_version":
      return {
        versionId: a.versionId,
        checkedFiles: 42,
        missing: [],
        corrupt: [],
        healthy: true,
      } as IntegrityReport as T;

    case "remove_version":
    case "delete_instance":
    case "save_instance":
    case "clean_temp":
    case "cancel_install":
    case "cancel_all":
      return undefined as T;

    case "create_instance": {
      const inst: Instance = {
        ...demoInstances[0],
        id: `inst-${Date.now()}`,
        name: a.name as string,
        versionId: a.versionId as string,
        ramMb: (a.ramMb as number) ?? 4096,
        createdAt: Date.now(),
        lastPlayedAt: null,
        totalPlayMs: 0,
      };
      demoInstances.push(inst);
      return inst as T;
    }

    case "list_instances":
      return demoInstances as T;

    case "loader_builds":
      return [
        { version: "0.16.9", stable: true, gameVersion: a.gameVersion as string },
        { version: "0.16.5", stable: true, gameVersion: a.gameVersion as string },
        { version: "0.15.11", stable: true, gameVersion: a.gameVersion as string },
      ] as T;

    case "install_loader":
      return (`${a.kind}-loader-${a.loaderVersion}-${a.gameVersion}`) as T;

    case "java_runtimes":
      return demoJava as T;

    case "list_mods": {
      const view: ModsView = {
        mods: demoMods,
        conflicts: [],
        modsDir: "mods",
        enabledCount: demoMods.filter((m) => m.enabled).length,
        totalCount: demoMods.length,
      };
      return view as T;
    }

    case "toggle_mod":
    case "delete_mod":
    case "import_mod":
    case "backup_mods":
      return "ok" as T;

    case "search_mods":
      return demoModrinth as T;

    case "install_mod":
      return "sodium-fabric-0.6.5.jar" as T;

    case "mod_sanity_check":
      return [] as T;

    case "list_servers":
      return demoServers as T;

    case "save_server": {
      const id = Date.now();
      demoServers.push({
        id,
        name: (a.name as string) || (a.address as string),
        address: a.address as string,
        instanceId: (a.instanceId as string) ?? null,
        favorite: false,
        lastPlayedAt: null,
        playCount: 0,
      });
      return id as T;
    }

    case "toggle_server_favorite": {
      const s = demoServers.find((x) => x.id === a.id);
      if (s) s.favorite = !s.favorite;
      return (s?.favorite ?? false) as T;
    }

    case "delete_server":
    case "touch_server":
      return undefined as T;

    case "history":
      return demoHistory as T;

    case "stats":
      return demoStats as Stats as T;

    case "list_screenshots":
      return demoScreenshots as T;

    case "list_logs":
      return [
        {
          path: "/demo/game-20260101-120000.log",
          name: "game-20260101-120000.log",
          size: 48210,
          modifiedMs: Date.now() - 3600000,
        },
      ] as T;

    case "read_log":
      return [
        "[12:00:01] [main/INFO]: Setting user: Steve",
        "[12:00:02] [main/INFO]: Backend library: LWJGL version 3.3.3+5",
        "[12:00:03] [Render thread/INFO]: OpenGL debug message",
        "[12:00:04] [main/INFO]: Loaded 1234 recipes",
        "[12:00:09] [Render thread/INFO]: Sound engine started",
        "[12:00:11] [Render thread/INFO]: Created: 1024x512x4 minecraft:textures/atlas/blocks.png",
      ].join("\n") as T;

    case "fetch_news":
      return demoNews as T;

    case "system_snapshot":
      return demoSystem as T;

    case "recommend_settings":
      return {
        ramMb: 6144,
        width: 1920,
        height: 1080,
        fpsLimit: 0,
        vsync: true,
        jvmArgs: "-XX:+UseG1GC -XX:G1NewSizePercent=20 -XX:MaxGCPauseMillis=50",
        reason: [
          "Система: 24 ГБ RAM, 12 ядер CPU",
          "Выделено 6144 МБ: половина памяти, но не более 8 ГБ",
          "Много ядер — можно смело включать шейдеры через Iris",
        ],
      } as Recommendation as T;

    case "current_session": {
      if (!demoBootstrap.settings.microsoftClientId) return null as T;
      return {
        accountId: demoBootstrap.accounts[0].id,
        name: demoBootstrap.accounts[0].username,
        uuid: demoBootstrap.accounts[0].uuid,
        skinUrl: null,
        expiresAt: Date.now() + 3600000,
        expired: false,
        keychainBackend: "memory",
      } as SessionView as T;
    }

    case "begin_login":
      return {
        userCode: "NX7-K4QP",
        verificationUri: "https://microsoft.com/link",
        message: "Откройте ссылку и введите код NX7-K4QP",
        expiresIn: 900,
      } as T;

    case "logout":
    case "cancel_login":
    case "set_active_account":
    case "remove_account":
      return undefined as T;

    case "list_accounts":
      return demoBootstrap.accounts as T;

    case "minecraft_profile":
      return null as T;

    case "has_stored_token":
      return false as T;

    case "game_status":
      return {
        running: false,
        pid: 0,
        cpuPercent: 0,
        rssBytes: 0,
        elapsedSecs: 0,
        children: 0,
      } as T;

    case "kill_game":
      return false as T;

    case "preview_launch":
      return {
        versionId: "fabric-loader-0.16.9-1.21.4",
        mainClass: "net.fabricmc.loader.impl.launch.knot.KnotClient",
        requiredJava: 21,
        memoryMb: 6144,
        jvmArgs: "-XX:+UseG1GC",
        libraryCount: 47,
        assetIndex: "19",
        classpathSize: 48,
      } as LaunchPreview as T;

    case "launch":
      return {
        pid: 4242,
        instanceId: a.instanceId as string,
        versionId: "fabric-loader-0.16.9-1.21.4",
        historyId: 1,
        logPath: "/demo/game.log",
        commandPreview: "java -Xmx6144M ... KnotClient",
      } as LaunchResult as T;

    case "export_diagnostics":
      return "/demo/diagnostics.txt" as T;

    case "reveal_in_finder":
    case "validate_java_path":
      return undefined as T;

    case "storage_usage":
      return {
        versions: 3.2 * 1024 ** 3,
        libraries: 1.1 * 1024 ** 3,
        assets: 0.9 * 1024 ** 3,
        instances: 0.4 * 1024 ** 3,
        java: 0.2 * 1024 ** 3,
        logs: 12 * 1024 * 1024,
      } as T;

    default:
      throw new Error(`Демо-режим: команда «${cmd}» не реализована`);
  }
}
