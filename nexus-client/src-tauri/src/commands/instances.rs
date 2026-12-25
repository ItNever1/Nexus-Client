use crate::commands::auth::refresh_session_internal;
use crate::error::{CmdResult, CommandError};
use crate::state::{AppState, RunningGame};
use nexus_core::minecraft::installer::{InstallOptions, InstallProgress, Stage};
use nexus_core::minecraft::java::{self, JavaRuntime};
use nexus_core::minecraft::launcher::{self, LaunchSettings};
use nexus_core::minecraft::version::VersionJson;
use nexus_core::performance::{monitor, GameProcessStats};
use nexus_core::storage::Instance;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub pid: u32,
    pub instance_id: String,
    pub version_id: String,
    pub history_id: i64,
    pub log_path: String,
    pub command_preview: String,
}

#[tauri::command]
pub fn list_instances(state: State<'_, AppState>) -> CmdResult<Vec<Instance>> {
    Ok(state.db.instances()?)
}

#[tauri::command]
pub fn save_instance(state: State<'_, AppState>, instance: Instance) -> CmdResult<Instance> {
    state.db.upsert_instance(&instance)?;
    Ok(instance)
}

#[tauri::command]
pub fn create_instance(
    state: State<'_, AppState>,
    name: String,
    version_id: String,
    ram_mb: u32,
) -> CmdResult<Instance> {
    let safe_name = nexus_core::paths::safe_component(&name)?;
    let dir = state.paths.instance_dir(&safe_name)?;
    std::fs::create_dir_all(&dir)?;
    let mut instance = Instance::new(
        &safe_name,
        &version_id,
        &dir.display().to_string(),
        ram_mb.max(2048),
    );
    // Лучшие практики: рекомендуемые JVM-флаги не задаём принудительно,
    // но подставляем VSync и разрешение по умолчанию.
    instance.vsync = true;
    state.db.upsert_instance(&instance)?;
    Ok(instance)
}

#[tauri::command]
pub fn delete_instance(state: State<'_, AppState>, instance_id: String) -> CmdResult<()> {
    state.db.delete_instance(&instance_id)?;
    Ok(())
}

/// Подбирает Java под требуемую версию: настройки профиля → системные JDK →
/// официальный рантайм Mojang (если разрешено).
async fn resolve_java(
    app: &AppHandle,
    state: &AppState,
    instance: &Instance,
    required_major: u32,
    auto_install: bool,
) -> CmdResult<PathBuf> {
    if let Some(path) = &instance.java_path {
        let p = PathBuf::from(path);
        if p.exists() {
            return Ok(p);
        }
    }
    let runtimes: Vec<JavaRuntime> = java::detect_runtimes(Some(&state.paths));
    if let Some(rt) = java::select_runtime(&runtimes, required_major) {
        return Ok(rt.path);
    }
    if !auto_install {
        return Err(CommandError::new(
            "not_configured",
            format!(
                "Не найдена Java {required_major}+. Установите её в разделе «Java» или включите автозагрузку рантайма"
            ),
        ));
    }

    let token = state.begin_operation("java");
    let emitter = app.clone();
    let sink: Arc<dyn Fn(nexus_core::downloader::PoolProgress) + Send + Sync> = Arc::new(move |p| {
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
                message: format!("Скачивание Java {required_major} от Mojang"),
            },
        );
    });
    let result =
        java::install_mojang_runtime(&state.http, &state.paths, required_major, sink, &token).await;
    state.finish_operation("java");
    Ok(result?)
}

/// Главная операция: проверить файлы, при необходимости доустановить, запустить игру.
#[tauri::command]
pub async fn launch(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    auto_install_java: bool,
    server: Option<String>,
) -> CmdResult<LaunchResult> {
    // 1. Профиль
    let instance = state
        .db
        .instance(&instance_id)?
        .ok_or_else(|| CommandError::new("not_found", "Профиль не найден"))?;

    // 2. Уже запущено?
    {
        let running = state
            .running
            .lock()
            .map_err(|_| CommandError::new("error", "Состояние заблокировано"))?;
        if let Some(r) = running.as_ref() {
            return Err(CommandError::new(
                "already_running",
                format!("Minecraft уже запущен (PID {})", r.pid),
            ));
        }
    }

    // 3. Аккаунт и сессия
    let session = refresh_session_internal(&state).await?;

    // 4. Версия и Java
    let version: VersionJson = state
        .installer
        .resolve_version(&instance.version_id, None)
        .await?;
    let java_path = resolve_java(&app, &state, &instance, version.required_java(), auto_install_java).await?;

    // 5. Проверка/установка файлов игры
    let key = format!("install:{}", instance.version_id);
    let token = state.begin_operation(&key);
    let emitter = app.clone();
    let sink = Arc::new(move |p: InstallProgress| {
        let _ = emitter.emit("install:progress", p);
    });
    let settings = state.settings_snapshot();
    let install_result = state
        .installer
        .install(
            &instance.version_id,
            InstallOptions {
                concurrency: settings.download_concurrency as usize,
                verify_existing: false,
            },
            sink,
            &token,
        )
        .await;
    state.finish_operation(&key);
    let report = install_result?;
    if !report.failures.is_empty() {
        return Err(CommandError::new(
            "integrity",
            format!(
                "Часть файлов не удалось получить: {}. Запуск отменён, попробуйте «Проверить целостность».",
                report.failures.join("; ")
            ),
        ));
    }

    // 6. План запуска
    let game_dir = PathBuf::from(&instance.game_dir);
    std::fs::create_dir_all(&game_dir)?;
    let launch_settings = LaunchSettings {
        java_path,
        game_dir: game_dir.clone(),
        ram_mb: instance.ram_mb,
        jvm_args: instance.jvm_args.clone(),
        width: instance.width.max(320),
        height: instance.height.max(240),
        fullscreen: instance.fullscreen,
        demo: false,
        server: server.clone(),
        port: None,
        username: session.profile.name.clone(),
        uuid: session.profile.uuid_dashed(),
        access_token: session.access_token.clone(),
        user_type: "msa".into(),
        xuid: session.xuid.clone(),
        client_id: session.client_id.clone(),
        extra_game_args: vec![],
    };
    let plan = launcher::build_plan(&version, &state.paths, &launch_settings)?;

    // 7. История
    let history_id = state.db.start_launch(&instance.id, &instance.version_id)?;
    let log_path = state
        .paths
        .logs()
        .join(format!("game-{}.log", chrono::Local::now().format("%Y%m%d-%H%M%S")));

    // 8. Запуск процесса с потоковой передачей лога в UI (с троттлингом)
    let emitter = app.clone();
    let last_emit = Arc::new(AtomicU64::new(0));
    let on_line = move |line: String| {
        let now = nexus_core::util::now_ms() as u64;
        let prev = last_emit.load(Ordering::Relaxed);
        let is_important = line.contains("ERROR")
            || line.contains("FATAL")
            || line.contains("Exception")
            || line.contains("Setting user");
        if is_important || now.saturating_sub(prev) > 120 {
            last_emit.store(now, Ordering::Relaxed);
            let _ = emitter.emit("game:log", line);
        }
    };
    let spawned = launcher::spawn(&plan, log_path.clone(), on_line)
        .map_err(|e| {
            let _ = state
                .db
                .finish_launch(history_id, None, 0, true);
            CommandError::from(e)
        })?;

    let pid = spawned.pid;
    let (kill_tx, kill_rx) = tokio::sync::mpsc::channel::<()>(1);

    {
        let mut running = state
            .running
            .lock()
            .map_err(|_| CommandError::new("error", "Состояние заблокировано"))?;
        *running = Some(RunningGame {
            pid,
            instance_id: instance.id.clone(),
            version_id: instance.version_id.clone(),
            started_at: nexus_core::util::now_ms(),
            history_id,
            kill_tx,
        });
    }

    // 9. Ожидание завершения в фоне: обновляем историю, статистику и UI
    let app_waiter = app.clone();
    let instance_id_owned = instance.id.clone();
    let version_owned = instance.version_id.clone();
    let mut child = spawned.child;
    tauri::async_runtime::spawn(async move {
        let exit_status = {
            let mut kill_rx = kill_rx;
            tokio::select! {
                status = child.wait() => status.ok(),
                _ = kill_rx.recv() => {
                    let _ = child.start_kill();
                    child.wait().await.ok()
                }
            }
        };
        let code = exit_status.and_then(|s| s.code());
        let duration = {
            let st = app_waiter.state::<AppState>();
            let started = st
                .running
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|r| r.started_at))
                .unwrap_or_else(nexus_core::util::now_ms);
            nexus_core::util::now_ms() - started
        };
        let crashed = !matches!(code, Some(0)) ;
        {
            let st = app_waiter.state::<AppState>();
            let _ = st.db.finish_launch(history_id, code, duration, crashed);
            let _ = st.db.touch_instance_played(&instance_id_owned, duration);
            let cleared = st.running.lock().map(|mut g| *g = None);
            drop(cleared);
        }
        let _ = app_waiter.emit(
            "game:exit",
            serde_json::json!({
                "code": code,
                "durationMs": duration,
                "crashed": crashed,
                "versionId": version_owned,
            }),
        );
    });

    Ok(LaunchResult {
        pid,
        instance_id: instance.id,
        version_id: instance.version_id,
        history_id,
        log_path: log_path.display().to_string(),
        command_preview: plan.preview,
    })
}

/// Завершает игру (мягко: SIGTERM через kill(), затем ожидание).
#[tauri::command]
pub async fn kill_game(state: State<'_, AppState>) -> CmdResult<bool> {
    let mut guard = state
        .running
        .lock()
        .map_err(|_| CommandError::new("error", "Состояние заблокировано"))?;
    match guard.as_mut() {
        Some(run) => {
            tracing::info!(
                pid = run.pid,
                history_id = run.history_id,
                "пользователь остановил игру"
            );
            let _ = run.kill_tx.try_send(());
            Ok(true)
        }
        None => Ok(false),
    }
}

/// Статус игрового процесса: жив ли, CPU/RSS, сколько работает.
#[tauri::command]
pub fn game_status(state: State<'_, AppState>) -> CmdResult<GameProcessStats> {
    let guard = state
        .running
        .lock()
        .map_err(|_| CommandError::new("error", "Состояние заблокировано"))?;
    match guard.as_ref() {
        Some(run) => Ok(monitor::game_process_stats(run.pid)),
        None => Ok(GameProcessStats::default()),
    }
}

/// Что именно будет запущено: класс, память, JVM-аргументы, число библиотек.
/// Секреты (токен доступа) сюда не попадают.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPreview {
    pub version_id: String,
    pub main_class: String,
    pub required_java: u32,
    pub memory_mb: u32,
    pub jvm_args: String,
    pub library_count: usize,
    pub asset_index: String,
    pub classpath_size: usize,
}

#[tauri::command]
pub async fn preview_launch(
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<LaunchPreview> {
    let instance = state
        .db
        .instance(&instance_id)?
        .ok_or_else(|| CommandError::new("not_found", "Профиль не найден"))?;
    let version = state
        .installer
        .resolve_version(&instance.version_id, None)
        .await?;
    let env = nexus_core::minecraft::version::LaunchEnv::macos();
    let libs = version.resolve_libraries(&state.paths, &env)?;
    let classpath_size = libs.iter().filter(|l| !l.is_native).count() + 1;
    Ok(LaunchPreview {
        version_id: version.id.clone(),
        main_class: version.main_class.clone(),
        required_java: version.required_java(),
        memory_mb: instance.ram_mb,
        jvm_args: instance.jvm_args.clone(),
        library_count: libs.len(),
        asset_index: version.asset_index_id(),
        classpath_size,
    })
}
