use crate::error::{CmdResult, CommandError};
use crate::state::AppState;
use nexus_core::minecraft::mods as core_mods;
use nexus_core::minecraft::mods::{InstalledMod, ModConflict, ModrinthHit};
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModsView {
    pub mods: Vec<InstalledMod>,
    pub conflicts: Vec<ModConflict>,
    pub mods_dir: String,
    pub enabled_count: usize,
    pub total_count: usize,
}

/// Каталог модов профиля (создаётся при необходимости).
fn mods_dir(state: &AppState, instance_id: &str) -> CmdResult<PathBuf> {
    let instance = state
        .db
        .instance(instance_id)?
        .ok_or_else(|| CommandError::new("not_found", "Профиль не найден"))?;
    let dir = PathBuf::from(&instance.game_dir).join("mods");
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[tauri::command]
pub fn list_mods(state: State<'_, AppState>, instance_id: String) -> CmdResult<ModsView> {
    let dir = mods_dir(&state, &instance_id)?;
    let mods = core_mods::list_mods(&dir)?;
    let conflicts = core_mods::detect_conflicts(&mods);
    let enabled_count = mods.iter().filter(|m| m.enabled).count();
    Ok(ModsView {
        total_count: mods.len(),
        enabled_count,
        mods,
        conflicts,
        mods_dir: dir.display().to_string(),
    })
}

#[tauri::command]
pub fn toggle_mod(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
    enable: bool,
) -> CmdResult<String> {
    let dir = mods_dir(&state, &instance_id)?;
    Ok(core_mods::toggle_mod(&dir, &file_name, enable)?)
}

#[tauri::command]
pub fn delete_mod(
    state: State<'_, AppState>,
    instance_id: String,
    file_name: String,
) -> CmdResult<()> {
    let dir = mods_dir(&state, &instance_id)?;
    Ok(core_mods::delete_mod(&dir, &file_name)?)
}

/// Импорт локального `.jar` (путь приходит из нативного диалога выбора файла).
#[tauri::command]
pub fn import_mod(
    state: State<'_, AppState>,
    instance_id: String,
    source_path: String,
) -> CmdResult<String> {
    let dir = mods_dir(&state, &instance_id)?;
    Ok(core_mods::import_mod(&dir, &PathBuf::from(source_path))?)
}

#[tauri::command]
pub async fn search_mods(
    state: State<'_, AppState>,
    query: String,
    loader: Option<String>,
    game_version: Option<String>,
) -> CmdResult<Vec<ModrinthHit>> {
    if query.trim().len() > 120 {
        return Err(CommandError::new("invalid", "Слишком длинный поисковый запрос"));
    }
    Ok(core_mods::search_modrinth(
        &state.http,
        query.trim(),
        loader.as_deref(),
        game_version.as_deref(),
        30,
    )
    .await?)
}

/// Скачивание мода из Modrinth: загрузка идёт только с их CDN, SHA-1 проверяется.
#[tauri::command]
pub async fn install_mod(
    state: State<'_, AppState>,
    instance_id: String,
    project_id: String,
    loader: Option<String>,
    game_version: Option<String>,
) -> CmdResult<String> {
    if project_id.trim().is_empty() || project_id.len() > 64 {
        return Err(CommandError::new("invalid", "Некорректный идентификатор мода"));
    }
    let dir = mods_dir(&state, &instance_id)?;
    let (url, filename, sha1) = core_mods::resolve_modrinth_download(
        &state.http,
        &project_id,
        loader.as_deref(),
        game_version.as_deref(),
    )
    .await?;

    // Разрешаем только официальный CDN Modrinth — защита от подмены ссылки.
    if !url.starts_with("https://cdn.modrinth.com/") {
        return Err(CommandError::new(
            "untrusted_source",
            "Modrinth вернул файл не со своего CDN — загрузка отклонена",
        ));
    }
    let safe_name = core_mods::sanitize_mod_filename(&filename)?;
    let dest = dir.join(&safe_name);

    let bytes = nexus_core::downloader::fetch_bytes(&state.http, &url, 256 * 1024 * 1024).await?;
    if let Some(expected) = &sha1 {
        let actual = nexus_core::util::sha1_hex(&bytes);
        if &actual != expected {
            return Err(CommandError::new(
                "integrity",
                "Контрольная сумма мода не совпала с Modrinth — файл отклонён",
            ));
        }
    }
    // Проверяем, что это действительно zip/jar
    core_mods::validate_jar_bytes(&bytes)?;
    // Резервная копия перед изменением
    let backups = state.paths.instances().join(".backups");
    let _ = core_mods::backup_mods(&dir, &backups);
    nexus_core::util::atomic_write(&dest, &bytes).await?;
    Ok(safe_name)
}

#[tauri::command]
pub fn backup_mods(state: State<'_, AppState>, instance_id: String) -> CmdResult<String> {
    let dir = mods_dir(&state, &instance_id)?;
    let backups = state.paths.instances().join(".backups");
    let out = core_mods::backup_mods(&dir, &backups)?;
    Ok(out.display().to_string())
}

/// Проверка совместимости: версия игры профиля против метаданных модов.
#[tauri::command]
pub fn mod_sanity_check(
    state: State<'_, AppState>,
    instance_id: String,
) -> CmdResult<Vec<ModConflict>> {
    let dir = mods_dir(&state, &instance_id)?;
    let mods = core_mods::list_mods(&dir)?;
    let instance = state
        .db
        .instance(&instance_id)?
        .ok_or_else(|| CommandError::new("not_found", "Профиль не найден"))?;

    let mut conflicts = core_mods::detect_conflicts(&mods);
    let vanilla_version = instance
        .version_id
        .rsplit('-')
        .find(|part| part.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
        .unwrap_or(&instance.version_id)
        .to_string();

    let mismatched: Vec<String> = mods
        .iter()
        .filter(|m| m.enabled)
        .filter(|m| {
            m.mc_version
                .as_ref()
                .map(|v| !v.is_empty() && !v.contains(&vanilla_version))
                .unwrap_or(false)
        })
        .map(|m| m.file_name.clone())
        .collect();
    if !mismatched.is_empty() {
        conflicts.push(ModConflict {
            kind: "version".into(),
            message: format!(
                "Моды заявляют другую версию Minecraft, чем профиль ({vanilla_version}) — возможны падения"
            ),
            mods: mismatched,
        });
    }
    Ok(conflicts)
}
