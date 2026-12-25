use crate::error::{NexusError, Result};
use crate::http;
use crate::paths::GamePaths;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

/// Манифест версий Mojang (`version_manifest_v2.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub version_type: String,
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub release_time: Option<String>,
    #[serde(default)]
    pub compliance_level: Option<u32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Artifact {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub path: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Downloads {
    #[serde(default)]
    pub client: Option<Artifact>,
    #[serde(default)]
    pub server: Option<Artifact>,
    #[serde(default)]
    pub client_mappings: Option<Artifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub total_size: Option<u64>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    #[serde(default)]
    pub component: Option<String>,
    #[serde(default)]
    pub major_version: u32,
}

/// Индекс ассетов (`assets/indexes/<id>.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetIndex {
    #[serde(default)]
    pub objects: HashMap<String, AssetObject>,
    #[serde(default)]
    pub map_to_resources: Option<bool>,
    #[serde(default, rename = "virtual")]
    pub is_virtual_assets: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingFile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingClient {
    #[serde(default)]
    pub argument: Option<String>,
    #[serde(default)]
    pub file: Option<LoggingFile>,
    #[serde(default)]
    pub logging_type: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Logging {
    #[serde(default)]
    pub client: Option<LoggingClient>,
}

/// Загружает официальный манифест версий.
pub async fn fetch_manifest(client: &reqwest::Client) -> Result<VersionManifest> {
    let m: VersionManifest = http::get_json(client, crate::VERSION_MANIFEST_URL).await?;
    if m.versions.is_empty() {
        return Err(NexusError::msg("манифест Mojang пуст"));
    }
    Ok(m)
}

/// Ищет версию в манифесте.
pub fn find_version<'a>(manifest: &'a VersionManifest, id: &str) -> Option<&'a VersionSummary> {
    manifest.versions.iter().find(|v| v.id == id)
}

impl VersionManifest {
    /// Все релизы (без снапшотов), от новых к старым.
    pub fn releases(&self) -> Vec<&VersionSummary> {
        self.versions
            .iter()
            .filter(|v| v.version_type == "release")
            .collect()
    }
    pub fn snapshots(&self) -> Vec<&VersionSummary> {
        self.versions
            .iter()
            .filter(|v| v.version_type == "snapshot")
            .collect()
    }
}

/// Читает локальный JSON версии, если он уже установлен.
pub async fn read_local_version(paths: &GamePaths, version_id: &str) -> Result<Option<serde_json::Value>> {
    let p = paths.version_json(version_id)?;
    if !p.exists() {
        return Ok(None);
    }
    let text = tokio::fs::read_to_string(&p).await?;
    Ok(Some(serde_json::from_str(&text)?))
}

/// Скачивает и сохраняет JSON версии из манифеста.
pub async fn download_version_json(
    client: &reqwest::Client,
    paths: &GamePaths,
    summary: &VersionSummary,
) -> Result<serde_json::Value> {
    let raw = client.get(&summary.url).send().await?;
    if !raw.status().is_success() {
        return Err(NexusError::msg(format!(
            "не удалось получить JSON версии {}: HTTP {}",
            summary.id,
            raw.status()
        )));
    }
    let bytes = raw.bytes().await?;
    if let Some(expected) = &summary.sha1 {
        let actual = crate::util::sha1_hex(&bytes);
        if &actual != expected {
            return Err(NexusError::Integrity {
                path: summary.id.clone(),
                expected: expected.clone(),
                actual,
            });
        }
    }
    let value: serde_json::Value = serde_json::from_slice(&bytes)?;
    let dest = paths.version_json(&summary.id)?;
    crate::util::atomic_write(&dest, &bytes).await?;
    Ok(value)
}

/// Путь объекта ассета: `objects/<2 первых символа>/<hash>`.
pub fn asset_object_path(paths: &GamePaths, hash: &str) -> Result<PathBuf> {
    if !crate::util::is_sha1(hash) {
        return Err(NexusError::UnsafePath(format!("некорректный хэш ассета: {hash}")));
    }
    Ok(paths.assets_objects().join(&hash[..2]).join(hash))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_path_is_sharded() {
        let paths = GamePaths::new("/tmp/nx");
        let h = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678";
        let p = asset_object_path(&paths, h).unwrap();
        assert!(p.ends_with(format!("objects/a1/{h}")));
        assert!(asset_object_path(&paths, "../../etc").is_err());
    }

    #[test]
    fn parses_minimal_manifest() {
        let json = r#"{"latest":{"release":"1.21.4","snapshot":"25w03a"},
        "versions":[{"id":"1.21.4","type":"release","url":"https://x/v.json","sha1":"abc"}]}"#;
        let m: VersionManifest = serde_json::from_str(json).unwrap();
        assert_eq!(m.latest.release, "1.21.4");
        assert_eq!(m.releases().len(), 1);
        assert!(m.snapshots().is_empty());
        assert!(find_version(&m, "1.21.4").is_some());
    }
}
