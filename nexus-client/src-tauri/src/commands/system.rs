use crate::error::{CmdResult, CommandError};
use crate::state::AppState;
use crate::system::{self, PlatformInfo};
use nexus_core::minecraft::java::{self, JavaRuntime};
use nexus_core::minecraft::installer::{InstallProgress, Stage};
use nexus_core::performance::{cleanup, monitor, recommend, Recommendation, SystemSnapshot};
use nexus_core::storage::settings::AppSettings;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathsView {
    pub root: String,
    pub instances: String,
    pub versions: String,
    pub logs: String,
    pub assets: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsView {
    pub total_play_ms: i64,
    pub launch_count: i64,
    pub accounts: usize,
    pub instances: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningView {
    pub pid: u32,
    pub instance_id: String,
    pub version_id: String,
    pub started_at: i64,
}

/// Всё, что нужно фронтенду на старте: один запрос вместо десяти.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub app_version: String,
    pub paths: PathsView,
    pub settings: AppSettings,
    pub system: SystemSnapshot,
    pub accounts: Vec<nexus_core::storage::Account>,
    pub active_account: Option<nexus_core::storage::Account>,
    pub instances: Vec<nexus_core::storage::Instance>,
    pub installed_versions: Vec<String>,
    pub java_runtimes: Vec<JavaRuntime>,
    pub keychain_backend: String,
    pub running: Option<RunningView>,
    pub stats: StatsView,
    /// Настроен ли Microsoft Client ID (без него вход невозможен).
    pub client_id_configured: bool,
    /// Данные о платформе (версия macOS, архитектура).
    pub platform: PlatformInfo,
}

#[tauri::command]
pub async fn bootstrap(state: State<'_, AppState>) -> CmdResult<Bootstrap> {
    let settings = state.settings_snapshot();
    let installed_versions = state
        .installer
        .installed_versions()
        .await
        .unwrap_or_default();
    let java_runtimes = java::detect_runtimes(Some(&state.paths));
    let accounts = state.db.accounts().unwrap_or_default();
    let instances = state.db.instances().unwrap_or_default();
    let running = state.running.lock().ok().and_then(|g| {
        g.as_ref().map(|r| RunningView {
            pid: r.pid,
            instance_id: r.instance_id.clone(),
            version_id: r.version_id.clone(),
            started_at: r.started_at,
        })
    });
    let stats = StatsView {
        total_play_ms: state.db.total_playtime_ms().unwrap_or(0),
        launch_count: state.db.launch_count().unwrap_or(0),
        accounts: accounts.len(),
        instances: instances.len(),
    };

    Ok(Bootstrap {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        paths: PathsView {
            root: state.paths.root().display().to_string(),
            instances: state.paths.instances().display().to_string(),
            versions: state.paths.versions().display().to_string(),
            logs: state.paths.logs().display().to_string(),
            assets: state.paths.assets().display().to_string(),
        },
        client_id_configured: !settings.microsoft_client_id.is_empty(),
        platform: system::platform_info(),
        settings,
        system: monitor::snapshot(),
        accounts,
        active_account: state.db.active_account().unwrap_or(None),
        instances,
        installed_versions,
        java_runtimes,
        keychain_backend: format!("{:?}", state.keychain.backend()).to_lowercase(),
        running,
        stats,
    })
}

#[tauri::command]
pub fn system_snapshot() -> SystemSnapshot {
    monitor::snapshot()
}

#[tauri::command]
pub fn recommend_settings() -> Recommendation {
    recommend::recommend(&monitor::snapshot())
}

#[tauri::command]
pub fn java_runtimes(state: State<'_, AppState>) -> Vec<JavaRuntime> {
    java::detect_runtimes(Some(&state.paths))
}

#[tauri::command]
pub async fn validate_java_path(path: String) -> CmdResult<JavaRuntime> {
    let p = PathBuf::from(&path);
    if !system::is_executable_file(&p) {
        return Err(CommandError::new(
            "not_found",
            format!("Файл не найден или не является исполняемым: {path}"),
        ));
    }
    Ok(java::validate_java_path(&p)?)
}

/// Скачивает официальный рантайм Mojang под нужную мажорную версию Java.
#[tauri::command]
pub async fn install_java(
    app: AppHandle,
    state: State<'_, AppState>,
    major: u32,
) -> CmdResult<String> {
    let key = "java";
    if state.is_installing(key) {
        return Err(CommandError::new("busy", "Установка Java уже идёт"));
    }
    let token = state.begin_operation(key);
    let emitter = app.clone();
    let sink: nexus_core::downloader::ProgressSink = Arc::new(move |p| {
        let _ = emitter.emit(
            "install:progress",
            InstallProgress {
                stage: Stage::Java,
                stage_label: "Java Runtime".into(),
                percent: p.percent(),
                done_bytes: p.done_bytes,
                total_bytes: p.total_bytes,
                speed_bps: p.speed_bps,
                done_files: p.done_files,
                total_files: p.total_files,
                current: p.current,
                message: format!("Загрузка Java {} от Mojang", major),
            },
        );
    });

    let result = java::install_mojang_runtime(&state.http, &state.paths, major, sink, &token).await;
    state.finish_operation(key);
    Ok(result?.display().to_string())
}

#[tauri::command]
pub async fn cancel_operation(state: State<'_, AppState>, key: String) -> CmdResult<bool> {
    Ok(state.cancel_operation(&key))
}

/// Открывает путь в Finder (файл — с выделением, каталог — в новом окне).
#[tauri::command]
pub fn reveal_in_finder(path: String) -> CmdResult<()> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(CommandError::new("not_found", format!("Путь не существует: {path}")));
    }
    #[cfg(target_os = "macos")]
    {
        system::reveal(&p)?;
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = p;
        return Err(CommandError::new("unsupported", "Доступно только на macOS"));
    }
    #[allow(unreachable_code)]
    Ok(())
}

/// Экспорт диагностики: системная информация, состояние установок, хвост логов.
#[tauri::command]
pub async fn export_diagnostics(state: State<'_, AppState>) -> CmdResult<String> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let dir = state.paths.logs();
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("nexus-diagnostics-{stamp}.txt"));

    let snapshot = monitor::snapshot();
    let mut out = String::new();
    out.push_str(&format!(
        "Nexus Client {} — диагностика\nСформировано: {}\n\n",
        env!("CARGO_PKG_VERSION"),
        chrono::Local::now().to_rfc3339()
    ));
    out.push_str("== Система ==\n");
    out.push_str(&format!(
        "OS: {} {}\nАрхитектура: {}\nCPU: {} ({} ядер)\nRAM: {} всего / {} свободно\nТемпература: недоступна без приватных API macOS\n\n",
        std::env::consts::OS,
        std::env::consts::FAMILY,
        std::env::consts::ARCH,
        snapshot.cpu_model,
        snapshot.cpu_cores,
        nexus_core::util::human_bytes(snapshot.total_ram_bytes),
        nexus_core::util::human_bytes(snapshot.free_ram_bytes),
    ));

    out.push_str("== Пути ==\n");
    for (label, path) in [
        ("Данные", state.paths.root().to_path_buf()),
        ("Версии", state.paths.versions()),
        ("Профили", state.paths.instances()),
        ("Логи", state.paths.logs()),
    ] {
        out.push_str(&format!(
            "{label}: {} ({})\n",
            path.display(),
            nexus_core::util::human_bytes(cleanup::dir_size(&path))
        ));
    }

    out.push_str("\n== Установленные версии ==\n");
    for v in state.installer.installed_versions().await.unwrap_or_default() {
        out.push_str(&format!("— {v}\n"));
    }

    out.push_str("\n== Java ==\n");
    for rt in java::detect_runtimes(Some(&state.paths)) {
        out.push_str(&format!(
            "— {} [{}] {}\n",
            rt.label(),
            rt.path.display(),
            rt.full_version
        ));
    }

    out.push_str("\n== Настройки (без секретов) ==\n");
    let s = state.settings_snapshot();
    out.push_str(&format!(
        "тема: {}\nязык: {}\nпотоки загрузки: {}\nClient ID задан: {}\nтелеметрия: {}\n",
        s.theme,
        s.language,
        s.download_concurrency,
        if s.microsoft_client_id.is_empty() { "нет" } else { "да" },
        if s.telemetry { "вкл" } else { "выкл" }
    ));

    out.push_str("\n== Последние записи лога игры ==\n");
    let log_dir = state.paths.logs();
    if let Ok(entries) = std::fs::read_dir(&log_dir) {
        let mut logs: Vec<_> = entries
            .flatten()
            .filter(|e| {
                e.path()
                    .extension()
                    .and_then(|x| x.to_str())
                    .map(|x| x == "log" || x == "txt")
                    .unwrap_or(false)
            })
            .collect();
        logs.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
        if let Some(latest) = logs.last() {
            if let Ok(text) = std::fs::read_to_string(latest.path()) {
                let tail: Vec<&str> = text.lines().rev().take(80).collect();
                out.push_str(&format!("({})\n", latest.path().display()));
                for line in tail.into_iter().rev() {
                    out.push_str(line);
                    out.push('\n');
                }
            }
        }
    }

    std::fs::write(&file, out)?;
    Ok(file.display().to_string())
}

#[tauri::command]
pub async fn clean_temp(state: State<'_, AppState>) -> CmdResult<cleanup::CleanupReport> {
    let settings = state.settings_snapshot();
    let report = cleanup::clean_temporary(&state.paths, settings.keep_logs_days)?;
    // ВАЖНО: чистим только каталог резервных копий, а не сами профили
    cleanup::prune_backups(
        &state.paths.instances().join(".backups"),
        settings.keep_backups.max(1) as usize,
    )?;
    Ok(report)
}

/// Размер игры/данных на диске.
#[tauri::command]
pub async fn storage_usage(state: State<'_, AppState>) -> CmdResult<serde_json::Value> {
    Ok(serde_json::json!({
        "versions": cleanup::dir_size(&state.paths.versions()),
        "libraries": cleanup::dir_size(&state.paths.libraries()),
        "assets": cleanup::dir_size(&state.paths.assets()),
        "instances": cleanup::dir_size(&state.paths.instances()),
        "java": cleanup::dir_size(&state.paths.java_dir()),
        "logs": cleanup::dir_size(&state.paths.logs()),
    }))
}
