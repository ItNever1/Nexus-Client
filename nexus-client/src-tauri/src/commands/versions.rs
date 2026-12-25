use crate::error::{CmdResult, CommandError};
use crate::state::AppState;
use nexus_core::minecraft::installer::{InstallOptions, InstallProgress, InstallReport, IntegrityReport};
use nexus_core::minecraft::loaders::{self, LoaderBuild, LoaderKind};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, State};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionView {
    pub id: String,
    pub version_type: String,
    pub release_time: Option<String>,
    pub installed: bool,
    pub loader: String,
    pub url: String,
    pub sha1: Option<String>,
}

/// Список версий Mojang + отметка «установлено на диск».
#[tauri::command]
pub async fn fetch_versions(
    state: State<'_, AppState>,
    include_snapshots: bool,
) -> CmdResult<Vec<VersionView>> {
    let manifest = state.installer.fetch_manifest().await?;
    let installed: Vec<String> = state
        .installer
        .installed_versions()
        .await
        .unwrap_or_default();
    let mut out = Vec::new();
    for v in &manifest.versions {
        if !include_snapshots && v.version_type != "release" {
            continue;
        }
        out.push(VersionView {
            id: v.id.clone(),
            version_type: v.version_type.clone(),
            release_time: v.release_time.clone(),
            installed: installed.contains(&v.id),
            loader: LoaderKind::Vanilla.as_str().to_string(),
            url: v.url.clone(),
            sha1: v.sha1.clone(),
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn installed_versions(state: State<'_, AppState>) -> CmdResult<Vec<String>> {
    Ok(state.installer.installed_versions().await?)
}

/// Установка/починка версии с прогрессом в UI.
#[tauri::command]
pub async fn install_version(
    app: AppHandle,
    state: State<'_, AppState>,
    version_id: String,
    verify_all: bool,
) -> CmdResult<InstallReport> {
    let key = format!("install:{version_id}");
    if state.is_installing(&key) {
        return Err(CommandError::new(
            "busy",
            "Установка этой версии уже выполняется",
        ));
    }
    let token = state.begin_operation(&key);
    let emitter = app.clone();
    let sink = Arc::new(move |p: InstallProgress| {
        let _ = emitter.emit("install:progress", p);
    });

    let settings = state.settings_snapshot();
    let options = InstallOptions {
        concurrency: settings.download_concurrency as usize,
        verify_existing: verify_all,
    };
    let result = state
        .installer
        .install(&version_id, options, sink, &token)
        .await;
    state.finish_operation(&key);

    match result {
        Ok(report) => {
            let _ = app.emit("install:done", &report);
            Ok(report)
        }
        Err(e) => {
            let _ = app.emit("install:error", e.to_string());
            Err(e.into())
        }
    }
}

#[tauri::command]
pub async fn cancel_install(state: State<'_, AppState>, version_id: String) -> CmdResult<bool> {
    Ok(state.cancel_operation(&format!("install:{version_id}")))
}

#[tauri::command]
pub async fn cancel_all(state: State<'_, AppState>) -> CmdResult<()> {
    // Отменяем всё, что сейчас выполняется: установки, загрузку Java, вход.
    let cancelled = state.cancel_all();
    tracing::info!("отменено операций: {cancelled}");
    Ok(())
}

#[tauri::command]
pub async fn verify_version(
    state: State<'_, AppState>,
    version_id: String,
) -> CmdResult<IntegrityReport> {
    Ok(state.installer.verify(&version_id).await?)
}

#[tauri::command]
pub async fn remove_version(state: State<'_, AppState>, version_id: String) -> CmdResult<()> {
    // Не даём удалить версию, если она используется профилями.
    let used: Vec<String> = state
        .db
        .instances()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| i.version_id == version_id)
        .map(|i| i.name)
        .collect();
    if !used.is_empty() {
        return Err(CommandError::new(
            "in_use",
            format!("Версия используется профилями: {}", used.join(", ")),
        ));
    }
    Ok(state.installer.remove_version(&version_id).await?)
}

/// Доступные сборки модлоадера для версии игры.
#[tauri::command]
pub async fn loader_builds(
    state: State<'_, AppState>,
    kind: String,
    game_version: String,
) -> CmdResult<Vec<LoaderBuild>> {
    let kind = parse_loader(&kind)?;
    let list = match kind {
        LoaderKind::Fabric => loaders::fabric_builds(&state.http, &game_version).await?,
        LoaderKind::Quilt => loaders::quilt_builds(&state.http, &game_version).await?,
        LoaderKind::Forge => loaders::forge_versions_for(&state.http, &game_version).await?,
        LoaderKind::NeoForge => {
            loaders::neoforge_versions_for(&state.http, &game_version).await?
        }
        LoaderKind::Vanilla => Vec::new(),
    };
    Ok(list)
}

/// Установка модлоадера. Возвращает id созданной версии.
#[tauri::command]
pub async fn install_loader(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: String,
    game_version: String,
    loader_version: String,
) -> CmdResult<String> {
    let kind = parse_loader(&kind)?;
    if kind == LoaderKind::Vanilla {
        return Err(CommandError::new("invalid", "Vanilla не требует установки лоадера"));
    }
    let key = format!("install:loader:{game_version}:{loader_version}");
    if state.is_installing(&key) {
        return Err(CommandError::new("busy", "Установка уже выполняется"));
    }

    // Для Forge/NeoForge нужен Java — ищем подходящий рантайм заранее.
    let java_path = if kind.needs_java_installer() {
        let runtimes = nexus_core::minecraft::java::detect_runtimes(Some(&state.paths));
        let rt = nexus_core::minecraft::java::select_runtime(&runtimes, 17).ok_or_else(|| {
            CommandError::new(
                "not_configured",
                "Для установки Forge/NeoForge нужна Java 17+ — установите её в разделе «Java»",
            )
        })?;
        rt.path
    } else {
        std::path::PathBuf::new()
    };

    // Токен живёт до конца установки: по нему работает cancel_operation
    let _token = state.begin_operation(&key);
    let install_id = match kind {
        LoaderKind::Fabric => {
            let v = loaders::install_fabric(&state.http, &state.paths, &game_version, &loader_version)
                .await
                .map(|v| v.id);
            v.map_err(nexus_core::NexusError::from)
        }
        LoaderKind::Quilt => loaders::install_quilt(
            &state.http,
            &state.paths,
            &game_version,
            &loader_version,
        )
        .await
        .map(|v| v.id)
        .map_err(nexus_core::NexusError::from),
        LoaderKind::Forge => {
            loaders::install_forge(&state.http, &state.paths, &loader_version, &java_path).await
        }
        LoaderKind::NeoForge => {
            loaders::install_neoforge(&state.http, &state.paths, &loader_version, &java_path).await
        }
        LoaderKind::Vanilla => unreachable!(),
    };
    state.finish_operation(&key);
    let version_id = install_id?;

    // Fabric/Quilt создают только профиль — сразу доустанавливаем файлы vanilla.
    let emitter = app.clone();
    let sink = Arc::new(move |p: InstallProgress| {
        let _ = emitter.emit("install:progress", p);
    });
    let settings = state.settings_snapshot();
    let install_token = state.begin_operation(&format!("install:{version_id}"));
    let result = state
        .installer
        .install(
            &version_id,
            InstallOptions {
                concurrency: settings.download_concurrency as usize,
                verify_existing: false,
            },
            sink,
            &install_token,
        )
        .await;
    state.finish_operation(&format!("install:{version_id}"));
    result?;
    Ok(version_id)
}

fn parse_loader(kind: &str) -> CmdResult<LoaderKind> {
    match kind.to_ascii_lowercase().as_str() {
        "vanilla" => Ok(LoaderKind::Vanilla),
        "fabric" => Ok(LoaderKind::Fabric),
        "quilt" => Ok(LoaderKind::Quilt),
        "forge" => Ok(LoaderKind::Forge),
        "neoforge" => Ok(LoaderKind::NeoForge),
        other => Err(CommandError::new(
            "invalid",
            format!("Неизвестный тип лоадера: {other}"),
        )),
    }
}
