//! Mod Manager: чтение метаданных модов из `.jar`, включение/отключение,
//! импорт, поиск через Modrinth API, проверка конфликтов и резервные копии.

use crate::error::{NexusError, Result};
use crate::paths::{safe_component, safe_join};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub file_name: String,
    pub path: PathBuf,
    pub size: u64,
    pub enabled: bool,
    pub id: Option<String>,
    pub name: Option<String>,
    pub version: Option<String>,
    pub loader: Option<String>,
    pub mc_version: Option<String>,
    pub description: Option<String>,
}

/// Метаданные `fabric.mod.json`.
#[derive(Debug, Deserialize, Default)]
#[allow(dead_code)]
struct FabricModJson {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    depends: HashMap<String, serde_json::Value>,
}

fn enabled_extension(file_name: &str) -> bool {
    file_name.ends_with(".jar")
}

fn base_name(file_name: &str) -> &str {
    file_name
        .strip_suffix(".jar")
        .or_else(|| file_name.strip_suffix(".jar.disabled"))
        .unwrap_or(file_name)
}

/// Читает метаданные из jar (fabric.mod.json / quilt.mod.json / META-INF/mods.toml).
pub fn read_mod_metadata(jar: &Path) -> Option<(Option<String>, Option<String>, Option<String>, Option<String>, Option<String>)> {
    let file = std::fs::File::open(jar).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;

    // Fabric / Quilt
    for entry_name in ["fabric.mod.json", "quilt.mod.json"] {
        if let Ok(mut entry) = archive.by_name(entry_name) {
            let mut text = String::new();
            if entry.read_to_string(&mut text).is_ok() {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    let quilt = entry_name.starts_with("quilt");
                    let src = if quilt {
                        v.get("quilt_loader").cloned().unwrap_or(serde_json::Value::Null)
                    } else {
                        v.clone()
                    };
                    let id = src.get("id").and_then(|x| x.as_str()).map(String::from);
                    let name = src
                        .get("metadata")
                        .and_then(|m| m.get("name"))
                        .or_else(|| src.get("name"))
                        .and_then(|x| x.as_str())
                        .map(String::from);
                    let version = src
                        .get("version")
                        .and_then(|x| x.as_str())
                        .map(String::from);
                    let depends = src.get("depends");
                    let mc_version = depends
                        .and_then(|d| d.get("minecraft"))
                        .and_then(|m| m.as_str())
                        .map(String::from);
                    let description = src
                        .get("metadata")
                        .and_then(|m| m.get("description"))
                        .or_else(|| src.get("description"))
                        .and_then(|x| x.as_str())
                        .map(String::from);
                    return Some((
                        id,
                        name,
                        version,
                        Some(if quilt { "quilt" } else { "fabric" }.to_string()),
                        mc_version.or(description),
                    ));
                }
            }
        }
    }

    // Forge / NeoForge
    if let Ok(mut entry) = archive.by_name("META-INF/mods.toml") {
        let mut text = String::new();
        if entry.read_to_string(&mut text).is_ok() {
            return Some(parse_toml_meta(&text));
        }
    }
    Some((None, None, None, None, None))
}

/// Примитивный разбор нужных ключей mods.toml (без TOML-зависимости).
fn parse_toml_meta(text: &str) -> (Option<String>, Option<String>, Option<String>, Option<String>, Option<String>) {
    let mut id = None;
    let mut name = None;
    let mut version = None;
    let mut description = None;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('#') {
            continue;
        }
        let Some((key, value)) = l.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let value = value.trim().trim_matches('"').trim_matches('\'');
        match key {
            "modId" if id.is_none() => id = Some(value.to_string()),
            "displayName" if name.is_none() => name = Some(value.to_string()),
            "version" if version.is_none() => version = Some(value.to_string()),
            "description" if description.is_none() => description = Some(value.to_string()),
            _ => {}
        }
    }
    (id, name, version, Some("forge".to_string()), description)
}

/// Список модов в каталоге `mods/`.
pub fn list_mods(mods_dir: &Path) -> Result<Vec<InstalledMod>> {
    let mut out = Vec::new();
    if !mods_dir.exists() {
        return Ok(out);
    }
    for entry in std::fs::read_dir(mods_dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().to_string();
        let enabled = enabled_extension(&file_name);
        let is_mod = enabled || file_name.ends_with(".jar.disabled");
        if !is_mod {
            continue;
        }
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let (id, name, version, loader, extra) = read_mod_metadata(&entry.path())
            .unwrap_or((None, None, None, None, None));
        out.push(InstalledMod {
            file_name: file_name.clone(),
            path: entry.path(),
            size,
            enabled,
            id,
            name,
            version,
            loader,
            mc_version: None,
            description: extra,
        });
    }
    out.sort_by(|a, b| {
        a.name
            .clone()
            .unwrap_or_else(|| a.file_name.clone())
            .to_lowercase()
            .cmp(&b.name.clone().unwrap_or_else(|| b.file_name.clone()).to_lowercase())
    });
    Ok(out)
}

/// Включает/отключает мод переименованием `.jar` ⇄ `.jar.disabled`.
pub fn toggle_mod(mods_dir: &Path, file_name: &str, enable: bool) -> Result<String> {
    let safe = safe_component(file_name)?;
    let src = mods_dir.join(&safe);
    if !src.exists() {
        return Err(NexusError::NotFound(safe));
    }
    let target_name = if enable {
        if safe.ends_with(".jar.disabled") {
            base_name(&safe).to_string() + ".jar"
        } else {
            safe.clone()
        }
    } else if safe.ends_with(".jar") {
        format!("{safe}.disabled")
    } else {
        safe.clone()
    };
    let dst = mods_dir.join(&target_name);
    std::fs::rename(&src, &dst)?;
    Ok(target_name)
}

pub fn delete_mod(mods_dir: &Path, file_name: &str) -> Result<()> {
    let safe = safe_component(file_name)?;
    let path = mods_dir.join(&safe);
    if !path.exists() {
        return Err(NexusError::NotFound(safe));
    }
    std::fs::remove_file(path)?;
    Ok(())
}

/// Импортирует внешний `.jar` в каталог модов (с проверкой, что это zip/jar).
pub fn import_mod(mods_dir: &Path, source: &Path) -> Result<String> {
    if !source.exists() {
        return Err(NexusError::NotFound(source.display().to_string()));
    }
    let file_name = source
        .file_name()
        .and_then(|f| f.to_str())
        .ok_or_else(|| NexusError::msg("некорректное имя файла мода"))?;
    let safe = safe_component(file_name)?;
    if !(safe.ends_with(".jar") || safe.ends_with(".jar.disabled")) {
        return Err(NexusError::unsupported("мод должен быть .jar"));
    }
    // Проверяем, что это действительно zip-архив
    let f = std::fs::File::open(source)?;
    zip::ZipArchive::new(f)
        .map_err(|_| NexusError::msg("файл не является корректным .jar архивом"))?;
    std::fs::create_dir_all(mods_dir)?;
    let dest = mods_dir.join(&safe);
    std::fs::copy(source, &dest)?;
    Ok(safe)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModConflict {
    pub kind: String,
    pub message: String,
    pub mods: Vec<String>,
}

/// Ищет дубликаты modId и моды без метаданных.
pub fn detect_conflicts(mods: &[InstalledMod]) -> Vec<ModConflict> {
    let mut conflicts = Vec::new();
    let mut by_id: HashMap<String, Vec<String>> = HashMap::new();
    for m in mods.iter().filter(|m| m.enabled) {
        if let Some(id) = &m.id {
            by_id.entry(id.clone()).or_default().push(m.file_name.clone());
        }
    }
    for (id, files) in by_id {
        if files.len() > 1 {
            conflicts.push(ModConflict {
                kind: "duplicate".into(),
                message: format!("Несколько модов с одинаковым id «{id}» — игра запустит только один"),
                mods: files,
            });
        }
    }
    let broken: Vec<String> = mods
        .iter()
        .filter(|m| m.enabled && m.id.is_none())
        .map(|m| m.file_name.clone())
        .collect();
    if !broken.is_empty() {
        conflicts.push(ModConflict {
            kind: "unknown".into(),
            message: "Не удалось прочитать метаданные — возможно, это не мод или он повреждён".into(),
            mods: broken,
        });
    }
    conflicts
}

// ---------------------------------------------------------------------------
// Modrinth (публичный API поиска)
// ---------------------------------------------------------------------------

/// Публичная модель результата поиска (camelCase для фронтенда).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub versions: Vec<String>,
}

/// Формат ответа Modrinth API (snake_case) — конвертируется в [`ModrinthHit`].
#[derive(Debug, Deserialize)]
struct ModrinthHitRaw {
    project_id: String,
    slug: String,
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    icon_url: Option<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    versions: Vec<String>,
}

impl From<ModrinthHitRaw> for ModrinthHit {
    fn from(r: ModrinthHitRaw) -> Self {
        Self {
            project_id: r.project_id,
            slug: r.slug,
            title: r.title,
            description: r.description,
            author: r.author,
            downloads: r.downloads,
            icon_url: r.icon_url,
            categories: r.categories,
            versions: r.versions,
        }
    }
}

#[derive(Debug, Deserialize)]
struct ModrinthSearchResponse {
    hits: Vec<ModrinthHitRaw>,
}

/// Поиск модов. `loader` — fabric/quilt/forge/neoforge, `game_version` — например `1.20.1`.
pub async fn search_modrinth(
    client: &reqwest::Client,
    query: &str,
    loader: Option<&str>,
    game_version: Option<&str>,
    limit: u32,
) -> Result<Vec<ModrinthHit>> {
    let mut facets: Vec<String> = vec![r#"["project_type:mod"]"#.to_string()];
    if let Some(l) = loader {
        facets.push(format!(r#"["categories:{l}"]"#));
    }
    if let Some(v) = game_version {
        facets.push(format!(r#"["versions:{v}"]"#));
    }
    let url = format!(
        "{}/search?query={}&limit={}&facets={}",
        crate::MODRINTH_API,
        urlencode(query),
        limit.clamp(1, 50),
        urlencode(&format!("[{}]", facets.join(",")))
    );
    let resp: ModrinthSearchResponse = crate::http::get_json(client, &url).await?;
    Ok(resp.hits.into_iter().map(ModrinthHit::from).collect())
}

fn urlencode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct ModrinthVersionFile {
    url: String,
    filename: String,
    #[serde(default)]
    hashes: HashMap<String, String>,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
struct ModrinthVersion {
    id: String,
    #[serde(default)]
    version_number: Option<String>,
    files: Vec<ModrinthVersionFile>,
}

/// Возвращает URL самого подходящего файла мода для скачивания.
pub async fn resolve_modrinth_download(
    client: &reqwest::Client,
    project_id: &str,
    loader: Option<&str>,
    game_version: Option<&str>,
) -> Result<(String, String, Option<String>)> {
    let mut url = format!("{}/project/{}/version?", crate::MODRINTH_API, project_id);
    if let Some(l) = loader {
        url.push_str(&format!("loaders={}&", urlencode(&format!("[\"{l}\"]"))));
    }
    if let Some(v) = game_version {
        url.push_str(&format!("game_versions={}&", urlencode(&format!("[\"{v}\"]"))));
    }
    let versions: Vec<ModrinthVersion> = crate::http::get_json(client, &url).await?;
    let v = versions
        .first()
        .ok_or_else(|| NexusError::NotFound(format!("нет файлов мода {project_id} для этой версии")))?;
    let file = v
        .files
        .first()
        .ok_or_else(|| NexusError::NotFound("у версии мода нет файлов".into()))?;
    let _ = &v.id;
    Ok((
        file.url.clone(),
        file.filename.clone(),
        file.hashes.get("sha1").cloned(),
    ))
}

/// Резервная копия каталога модов: копирует активные `.jar` и список в `backups/`.
pub fn backup_mods(mods_dir: &Path, backup_root: &Path) -> Result<PathBuf> {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let dir = backup_root.join(format!("mods-{stamp}"));
    std::fs::create_dir_all(&dir)?;
    let mut count = 0;
    if mods_dir.exists() {
        for entry in std::fs::read_dir(mods_dir)? {
            let entry = entry?;
            if !entry.file_type()?.is_file() {
                continue;
            }
            std::fs::copy(entry.path(), dir.join(entry.file_name()))?;
            count += 1;
        }
    }
    std::fs::write(
        dir.join("manifest.txt"),
        format!("Nexus Client backup\nfiles: {count}\n"),
    )?;
    Ok(dir)
}

/// Безопасное имя файла мода из скачанного источника.
pub fn sanitize_mod_filename(name: &str) -> Result<String> {
    // Не «исправляем» подозрительное имя, а отказываемся его принимать.
    if name.contains('/') || name.contains('\\') || name.trim() != name {
        return Err(NexusError::UnsafePath(name.to_string()));
    }
    safe_component(name)
}

/// Проверяет, что переданные байты — корректный zip/jar архив.
/// Используется перед записью скачанного мода на диск.
pub fn validate_jar_bytes(bytes: &[u8]) -> Result<()> {
    let cursor = std::io::Cursor::new(bytes);
    zip::ZipArchive::new(cursor)
        .map_err(|_| NexusError::msg("файл не является корректным .jar архивом"))?;
    Ok(())
}

/// Проверяет, что путь мода лежит внутри каталога модов.
pub fn ensure_inside_mods(mods_dir: &Path, candidate: &Path) -> Result<PathBuf> {
    let p = safe_join(mods_dir, &candidate.to_string_lossy())?;
    if !crate::paths::is_inside(mods_dir, &p) {
        return Err(NexusError::UnsafePath(candidate.display().to_string()));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_mod(dir: &Path, file: &str, id: &str, name: &str) -> PathBuf {
        let path = dir.join(file);
        let f = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(f);
        zip.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(
            format!(r#"{{"id":"{id}","name":"{name}","version":"1.0.0","depends":{{"minecraft":"1.20.1"}}}}"#)
                .as_bytes(),
        )
        .unwrap();
        zip.finish().unwrap();
        path
    }

    #[test]
    fn reads_fabric_metadata_and_toggles() {
        let dir = tempfile::tempdir().unwrap();
        make_mod(dir.path(), "sodium.jar", "sodium", "Sodium");
        let mods = list_mods(dir.path()).unwrap();
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].id.as_deref(), Some("sodium"));
        assert_eq!(mods[0].name.as_deref(), Some("Sodium"));
        assert!(mods[0].enabled);

        let renamed = toggle_mod(dir.path(), "sodium.jar", false).unwrap();
        assert_eq!(renamed, "sodium.jar.disabled");
        let mods = list_mods(dir.path()).unwrap();
        assert!(!mods[0].enabled);

        let renamed = toggle_mod(dir.path(), "sodium.jar.disabled", true).unwrap();
        assert_eq!(renamed, "sodium.jar");
    }

    #[test]
    fn detects_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        make_mod(dir.path(), "a.jar", "dupe", "A");
        make_mod(dir.path(), "b.jar", "dupe", "B");
        let mods = list_mods(dir.path()).unwrap();
        let conflicts = detect_conflicts(&mods);
        assert_eq!(conflicts.len(), 1);
        assert_eq!(conflicts[0].kind, "duplicate");
        assert_eq!(conflicts[0].mods.len(), 2);
    }

    #[test]
    fn blocks_path_traversal_in_mod_names() {
        assert!(sanitize_mod_filename("../../evil.jar").is_err());
        assert!(sanitize_mod_filename("/etc/passwd").is_err());
        assert_eq!(sanitize_mod_filename("sodium-0.5.jar").unwrap(), "sodium-0.5.jar");
        let dir = tempfile::tempdir().unwrap();
        assert!(ensure_inside_mods(dir.path(), Path::new("../x.jar")).is_err());
    }

    #[test]
    fn import_rejects_non_jar() {
        let dir = tempfile::tempdir().unwrap();
        let bad = dir.path().join("bad.jar");
        std::fs::write(&bad, b"not a zip").unwrap();
        let mods = dir.path().join("mods");
        assert!(import_mod(&mods, &bad).is_err());
    }

    #[test]
    fn backup_copies_files() {
        let dir = tempfile::tempdir().unwrap();
        make_mod(dir.path(), "x.jar", "x", "X");
        let backups = dir.path().join("backups");
        let out = backup_mods(dir.path(), &backups).unwrap();
        assert!(out.join("x.jar").exists());
        assert!(out.join("manifest.txt").exists());
    }

    #[test]
    fn parses_forge_toml() {
        let toml = r#"
modLoader="javafml"
[[mods]]
modId="jei"
displayName="Just Enough Items"
version="15.2.0"
description="Item recipe viewer"
"#;
        let (id, name, version, loader, _) = parse_toml_meta(toml);
        assert_eq!(id.as_deref(), Some("jei"));
        assert_eq!(name.as_deref(), Some("Just Enough Items"));
        assert_eq!(version.as_deref(), Some("15.2.0"));
        assert_eq!(loader.as_deref(), Some("forge"));
    }
}
