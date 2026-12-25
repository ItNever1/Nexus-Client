//! Установка модлоадеров.
//!
//! * **Fabric / Quilt** — официальные meta-API отдают готовый `version.json`
//!   с `inheritsFrom`, поэтому установка = скачать профиль + vanilla-родителя.
//! * **Forge / NeoForge** — официальный installer-jar запускается через Java
//!   (`--installClient`), как это делает официальный лаунчер. Это единственный
//!   поддерживаемый апстримом способ, поэтому мы не подделываем структуру руками.
//! * **OptiFine** — не распространяется по открытой лицензии; поддерживается
//!   импорт уже скачанного пользователем `.jar` (см. [`crate::minecraft::mods`]).

use crate::error::{NexusError, Result};
use crate::http;
use crate::minecraft::version::VersionJson;
use crate::paths::GamePaths;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    Vanilla,
    Fabric,
    Quilt,
    Forge,
    NeoForge,
}

impl LoaderKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
        }
    }
    pub fn title(&self) -> &'static str {
        match self {
            Self::Vanilla => "Vanilla",
            Self::Fabric => "Fabric",
            Self::Quilt => "Quilt",
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
        }
    }
    /// Требуется ли Java для установки (Forge/NeoForge запускают installer).
    pub fn needs_java_installer(&self) -> bool {
        matches!(self, Self::Forge | Self::NeoForge)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderBuild {
    pub version: String,
    pub stable: bool,
    pub game_version: String,
}

// ---------------------------------------------------------------------------
// Fabric
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct FabricLoaderEntry {
    version: String,
    #[serde(default)]
    stable: bool,
}

pub async fn fabric_builds(
    client: &reqwest::Client,
    game_version: &str,
) -> Result<Vec<LoaderBuild>> {
    let url = format!("{}/versions/loader/{}", crate::FABRIC_META, game_version);
    let list: Vec<FabricLoaderEntry> = http::get_json(client, &url).await?;
    Ok(list
        .into_iter()
        .map(|e| LoaderBuild {
            version: e.version,
            stable: e.stable,
            game_version: game_version.to_string(),
        })
        .collect())
}

/// Скачивает профиль Fabric и сохраняет его как локальную версию.
pub async fn install_fabric(
    client: &reqwest::Client,
    paths: &GamePaths,
    game_version: &str,
    loader_version: &str,
) -> Result<VersionJson> {
    let url = format!(
        "{}/versions/loader/{}/{}/profile/json",
        crate::FABRIC_META, game_version, loader_version
    );
    install_profile(client, paths, &url, game_version).await
}

// ---------------------------------------------------------------------------
// Quilt
// ---------------------------------------------------------------------------

pub async fn quilt_builds(
    client: &reqwest::Client,
    game_version: &str,
) -> Result<Vec<LoaderBuild>> {
    let url = format!("{}/versions/loader/{}", crate::QUILT_META, game_version);
    let list: Vec<FabricLoaderEntry> = http::get_json(client, &url).await?;
    Ok(list
        .into_iter()
        .map(|e| LoaderBuild {
            version: e.version,
            stable: e.stable,
            game_version: game_version.to_string(),
        })
        .collect())
}

pub async fn install_quilt(
    client: &reqwest::Client,
    paths: &GamePaths,
    game_version: &str,
    loader_version: &str,
) -> Result<VersionJson> {
    let url = format!(
        "{}/versions/loader/{}/{}/profile/json",
        crate::QUILT_META, game_version, loader_version
    );
    install_profile(client, paths, &url, game_version).await
}

/// Общая часть для провайдеров, отдающих `version.json` с `inheritsFrom`.
async fn install_profile(
    client: &reqwest::Client,
    paths: &GamePaths,
    url: &str,
    game_version: &str,
) -> Result<VersionJson> {
    let bytes = downloader_bytes(client, url, 8 * 1024 * 1024).await?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    let mut value: serde_json::Value = serde_json::from_str(&text)?;
    if value.get("inheritsFrom").is_none() {
        value["inheritsFrom"] = serde_json::Value::String(game_version.to_string());
    }
    let version = VersionJson::from_value(&value)?;
    let id = crate::paths::safe_component(&version.id)?;
    let dest = paths.version_json(&id)?;
    crate::util::atomic_write(&dest, serde_json::to_vec_pretty(&version)?.as_slice()).await?;
    Ok(version)
}

async fn downloader_bytes(
    client: &reqwest::Client,
    url: &str,
    max: usize,
) -> Result<Vec<u8>> {
    crate::downloader::fetch_bytes(client, url, max).await
}

// ---------------------------------------------------------------------------
// Forge / NeoForge
// ---------------------------------------------------------------------------

/// Парсит `<version>` из maven-metadata.xml (без внешних XML-зависимостей).
pub fn parse_maven_versions(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];
        if let Some(end) = after.find("</version>") {
            let v = after[..end].trim();
            if !v.is_empty() {
                out.push(v.to_string());
            }
            rest = &after[end + "</version>".len()..];
        } else {
            break;
        }
    }
    out
}

/// Все версии Forge (например `1.20.1-47.2.0`).
pub async fn forge_versions(client: &reqwest::Client) -> Result<Vec<String>> {
    let url = format!(
        "{}/net/minecraftforge/forge/maven-metadata.xml",
        crate::FORGE_MAVEN
    );
    let bytes = downloader_bytes(client, &url, 16 * 1024 * 1024).await?;
    Ok(parse_maven_versions(&String::from_utf8_lossy(&bytes)))
}

/// Версии Forge для конкретной версии игры.
pub async fn forge_versions_for(
    client: &reqwest::Client,
    game_version: &str,
) -> Result<Vec<LoaderBuild>> {
    let all = forge_versions(client).await?;
    Ok(all
        .into_iter()
        .filter(|v| v.starts_with(&format!("{game_version}-")))
        .map(|v| LoaderBuild {
            version: v,
            stable: true,
            game_version: game_version.to_string(),
        })
        .collect())
}

/// Все версии NeoForge (например `21.1.80`).
pub async fn neoforge_versions(client: &reqwest::Client) -> Result<Vec<String>> {
    let url = format!(
        "{}/net/neoforged/neoforge/maven-metadata.xml",
        crate::NEOFORGE_MAVEN
    );
    let bytes = downloader_bytes(client, &url, 16 * 1024 * 1024).await?;
    Ok(parse_maven_versions(&String::from_utf8_lossy(&bytes)))
}

/// NeoForge: сопоставление версии игры и версий лоадера (`1.21.1` → `21.1.x`).
pub async fn neoforge_versions_for(
    client: &reqwest::Client,
    game_version: &str,
) -> Result<Vec<LoaderBuild>> {
    let prefix = neo_prefix(game_version)?;
    let all = neoforge_versions(client).await?;
    Ok(all
        .into_iter()
        .filter(|v| v.starts_with(&prefix))
        .map(|v| LoaderBuild {
            version: v,
            stable: true,
            game_version: game_version.to_string(),
        })
        .collect())
}

fn neo_prefix(game_version: &str) -> Result<String> {
    let mut parts = game_version.split('.');
    let major: u32 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| NexusError::msg("некорректная версия игры"))?;
    let minor: u32 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| NexusError::msg("некорректная версия игры"))?;
    let patch: u32 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    Ok(if patch == 0 {
        format!("{minor}.0.")
    } else {
        format!("{}.{}.", minor, patch)
    }
    .trim_start_matches(major.to_string().as_str())
    .to_string())
}

/// Запускает официальный installer Forge/NeoForge.
///
/// `installer_jar` уже скачан; Java обязательна — без неё установка невозможна.
pub async fn run_installer(
    java_path: &Path,
    installer_jar: &Path,
    game_root: &Path,
) -> Result<String> {
    if !java_path.exists() {
        return Err(NexusError::NotConfigured(
            "для установки Forge/NeoForge требуется Java".into(),
        ));
    }
    if !installer_jar.exists() {
        return Err(NexusError::NotFound(
            installer_jar.display().to_string(),
        ));
    }
    let output = tokio::process::Command::new(java_path)
        .arg("-jar")
        .arg(installer_jar)
        .arg("--installClient")
        .arg(game_root)
        .current_dir(game_root)
        .output()
        .await?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    if !output.status.success() {
        return Err(NexusError::msg(format!(
            "installer завершился с ошибкой: {}",
            http::truncate(&format!("{stdout}\n{stderr}"), 1200)
        )));
    }
    Ok(stdout)
}

/// Скачивает installer Forge и запускает его. Возвращает id установленной версии.
pub async fn install_forge(
    client: &reqwest::Client,
    paths: &GamePaths,
    forge_version: &str,
    java_path: &Path,
) -> Result<String> {
    let url = format!(
        "{}/net/minecraftforge/forge/{v}/forge-{v}-installer.jar",
        crate::FORGE_MAVEN,
        v = forge_version
    );
    let jar = paths.temp().join(format!("forge-{forge_version}-installer.jar"));
    let bytes = downloader_bytes(client, &url, 128 * 1024 * 1024).await?;
    crate::util::atomic_write(&jar, &bytes).await?;
    run_installer(java_path, &jar, paths.root()).await?;
    let _ = tokio::fs::remove_file(&jar).await;
    let id = format!("{forge_version}");
    verify_installed(paths, &id)?;
    Ok(id)
}

/// Скачивает installer NeoForge и запускает его.
pub async fn install_neoforge(
    client: &reqwest::Client,
    paths: &GamePaths,
    neoforge_version: &str,
    java_path: &Path,
) -> Result<String> {
    let url = format!(
        "{}/net/neoforged/neoforge/{v}/neoforge-{v}-installer.jar",
        crate::NEOFORGE_MAVEN,
        v = neoforge_version
    );
    let jar = paths
        .temp()
        .join(format!("neoforge-{neoforge_version}-installer.jar"));
    let bytes = downloader_bytes(client, &url, 128 * 1024 * 1024).await?;
    crate::util::atomic_write(&jar, &bytes).await?;
    run_installer(java_path, &jar, paths.root()).await?;
    let _ = tokio::fs::remove_file(&jar).await;
    let id = format!("neoforge-{neoforge_version}");
    verify_installed(paths, &id)?;
    Ok(id)
}

/// Проверяет, что installer действительно создал каталог версии.
fn verify_installed(paths: &GamePaths, version_id: &str) -> Result<()> {
    let dir = paths.versions().join(version_id);
    let json = dir.join(format!("{version_id}.json"));
    if !json.exists() {
        return Err(NexusError::NotFound(format!(
            "installer не создал версию {version_id} в {}",
            dir.display()
        )));
    }
    Ok(())
}

/// Определяет тип лоадера по id версии.
pub fn detect_loader(version_id: &str) -> LoaderKind {
    let v = version_id.to_ascii_lowercase();
    if v.starts_with("fabric-loader") {
        LoaderKind::Fabric
    } else if v.starts_with("quilt-loader") {
        LoaderKind::Quilt
    } else if v.starts_with("neoforge") {
        LoaderKind::NeoForge
    } else if v.contains("forge") {
        LoaderKind::Forge
    } else {
        LoaderKind::Vanilla
    }
}

/// Каталог установки конкретного лоадера (для импорта/экспорта сборок).
pub fn loader_install_dir(paths: &GamePaths, version_id: &str) -> Result<PathBuf> {
    paths.version_dir(version_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_maven_metadata() {
        let xml = r#"<metadata><versioning><versions>
            <version>1.20.1-47.2.0</version>
            <version>1.20.1-47.1.3</version>
            </versions></versioning></metadata>"#;
        let v = parse_maven_versions(xml);
        assert_eq!(v, vec!["1.20.1-47.2.0", "1.20.1-47.1.3"]);
        assert!(parse_maven_versions("<metadata></metadata>").is_empty());
    }

    #[test]
    fn neo_prefix_mapping() {
        assert_eq!(neo_prefix("1.21.1").unwrap(), "21.1.");
        assert_eq!(neo_prefix("1.20.4").unwrap(), "20.4.");
        assert_eq!(neo_prefix("1.21").unwrap(), "21.0.");
        assert!(neo_prefix("bad").is_err());
    }

    #[test]
    fn loader_detection() {
        assert_eq!(detect_loader("fabric-loader-0.15.11-1.20.1"), LoaderKind::Fabric);
        assert_eq!(detect_loader("quilt-loader-0.24.0-1.20.1"), LoaderKind::Quilt);
        assert_eq!(detect_loader("1.20.1-forge-47.2.0"), LoaderKind::Forge);
        assert_eq!(detect_loader("neoforge-21.1.80"), LoaderKind::NeoForge);
        assert_eq!(detect_loader("1.21.4"), LoaderKind::Vanilla);
        assert_eq!(detect_loader("1.8.9-OptiFine_HD_U_M5"), LoaderKind::Vanilla);
    }

    #[test]
    fn java_installer_requirement() {
        assert!(LoaderKind::Forge.needs_java_installer());
        assert!(LoaderKind::NeoForge.needs_java_installer());
        assert!(!LoaderKind::Fabric.needs_java_installer());
    }
}
