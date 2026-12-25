//! Работа с Java: поиск установленных JDK/JRE, выбор подходящего рантайма,
//! загрузка официального рантайма Mojang (тот же, что использует официальный лаунчер).

use crate::downloader::{self, PoolOptions, ProgressSink, Task};
use crate::error::{NexusError, Result};
use crate::paths::{safe_join, GamePaths};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JavaRuntime {
    pub path: PathBuf,
    pub major: u32,
    pub full_version: String,
    pub vendor: String,
    pub arch: String,
    /// `true`, если рантайм скачан и управляется лаунчером.
    pub managed: bool,
}

impl JavaRuntime {
    pub fn label(&self) -> String {
        format!(
            "Java {} ({}{}){}",
            self.major,
            if self.vendor.is_empty() { "Unknown" } else { &self.vendor },
            if self.arch.is_empty() {
                String::new()
            } else {
                format!(", {}", self.arch)
            },
            if self.managed { ", Nexus" } else { "" }
        )
    }
}

/// Запускает `java -version` и разбирает вывод.
pub fn probe_java(path: &Path) -> Option<JavaRuntime> {
    if !path.exists() {
        return None;
    }
    let output = std::process::Command::new(path)
        .arg("-version")
        .output()
        .ok()?;
    // `java -version` пишет в stderr
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    parse_java_version(&text).map(|(major, full, vendor)| JavaRuntime {
        path: path.to_path_buf(),
        major,
        full_version: full,
        vendor,
        arch: std::env::consts::ARCH.to_string(),
        managed: false,
    })
}

/// Разбор вывода `java -version` / `java --version`.
pub fn parse_java_version(text: &str) -> Option<(u32, String, String)> {
    if text.trim().is_empty() {
        return None;
    }
    // Вендор ищем по всему выводу: Temurin/Corretto/Zulu указывают себя не в первой строке.
    let low = text.to_lowercase();
    let vendor = if low.contains("temurin") {
        "Temurin"
    } else if low.contains("corretto") {
        "Corretto"
    } else if low.contains("zulu") {
        "Zulu"
    } else if low.contains("graal") {
        "GraalVM"
    } else if low.contains("microsoft") && low.contains("openjdk") {
        "Microsoft"
    } else if low.contains("java(tm)") {
        "Oracle"
    } else if low.contains("openjdk") {
        "OpenJDK"
    } else {
        ""
    };

    // ищем первую строку с версией в кавычках
    let mut version = None;
    for line in text.lines() {
        if let Some(start) = line.find('"') {
            if let Some(end) = line[start + 1..].find('"') {
                version = Some(line[start + 1..start + 1 + end].to_string());
                break;
            }
        }
    }
    let version = version?;
    let major = if version.starts_with("1.") {
        version
            .split('.')
            .nth(1)
            .and_then(|s| s.parse::<u32>().ok())?
    } else {
        version
            .split(['.', '+', '-'])
            .next()
            .and_then(|s| s.parse::<u32>().ok())?
    };
    Some((major, version, vendor.to_string()))
}

/// Каталоги, где macOS хранит JDK.
fn candidate_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    out.push(PathBuf::from("/Library/Java/JavaVirtualMachines"));
    if let Some(home) = dirs::home_dir() {
        out.push(home.join("Library/Java/JavaVirtualMachines"));
    }
    out
}

/// Все обнаруженные рантаймы: системные JDK + управляемые лаунчером.
pub fn detect_runtimes(paths: Option<&GamePaths>) -> Vec<JavaRuntime> {
    let mut found: Vec<JavaRuntime> = Vec::new();

    let mut push = |rt: JavaRuntime| {
        if !found.iter().any(|f| f.path == rt.path) {
            found.push(rt);
        }
    };

    // 1) Управляемые рантаймы внутри каталога лаунчера
    if let Some(p) = paths {
        let java_dir = p.java_dir();
        if let Ok(entries) = std::fs::read_dir(&java_dir) {
            for e in entries.flatten() {
                let base = e.path();
                for rel in [
                    "jre.bundle/Contents/Home/bin/java",
                    "Contents/Home/bin/java",
                    "bin/java",
                ] {
                    let candidate = base.join(rel);
                    if let Some(mut rt) = probe_java(&candidate) {
                        rt.managed = true;
                        push(rt);
                    }
                }
            }
        }
    }

    // 2) Системные JDK
    for dir in candidate_dirs() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for e in entries.flatten() {
                let candidate = e.path().join("Contents/Home/bin/java");
                if let Some(rt) = probe_java(&candidate) {
                    push(rt);
                }
            }
        }
    }

    // 3) java из PATH
    if let Ok(out) = std::process::Command::new("/usr/bin/which").arg("java").output() {
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !p.is_empty() && p != "/usr/bin/java" {
            if let Some(rt) = probe_java(Path::new(&p)) {
                push(rt);
            }
        }
    }

    found.sort_by(|a, b| b.major.cmp(&a.major).then(a.path.cmp(&b.path)));
    found
}

/// Выбирает рантайм, подходящий для требуемой мажорной версии Java.
///
/// Логика: сначала точное совпадение мажорной версии, затем ближайший старший,
/// и в последнюю очередь — младший (Minecraft часто работает и на более старых).
pub fn select_runtime(runtimes: &[JavaRuntime], required_major: u32) -> Option<JavaRuntime> {
    if runtimes.is_empty() {
        return None;
    }
    let mut sorted = runtimes.to_vec();
    sorted.sort_by_key(|r| r.major);
    if let Some(exact) = sorted.iter().find(|r| r.major == required_major) {
        return Some(exact.clone());
    }
    if let Some(newer) = sorted.iter().find(|r| r.major > required_major) {
        return Some(newer.clone());
    }
    sorted.last().cloned()
}

// ---------------------------------------------------------------------------
// Официальный рантайм Mojang
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct MojangRuntimeCandidate {
    pub component: String,
    pub platform: String,
    pub version_name: String,
    pub major: u32,
    pub manifest_url: String,
}

fn platform_key() -> &'static str {
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "mac-os-arm64"
    } else {
        "mac-os"
    }
}

fn major_from_name(name: &str) -> u32 {
    if name.starts_with("1.") {
        name.split('.').nth(1).and_then(|s| s.parse().ok()).unwrap_or(8)
    } else {
        name.split(['.', '_', '-']).next().and_then(|s| s.parse().ok()).unwrap_or(0)
    }
}

/// Список доступных рантаймов Mojang для текущей платформы.
pub async fn mojang_runtime_candidates(
    http: &reqwest::Client,
) -> Result<Vec<MojangRuntimeCandidate>> {
    let value: serde_json::Value =
        crate::http::get_json(http, crate::JAVA_RUNTIME_MANIFEST_URL).await?;
    let platform = platform_key();
    let mut out = Vec::new();
    let Some(platform_obj) = value.get(platform).and_then(|v| v.as_object()) else {
        return Ok(out);
    };
    for (component, entries) in platform_obj {
        let Some(arr) = entries.as_array() else { continue };
        for entry in arr {
            let version_name = entry
                .get("version")
                .and_then(|v| v.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let manifest_url = entry
                .get("manifest")
                .and_then(|m| m.get("url"))
                .and_then(|u| u.as_str())
                .unwrap_or("");
            if manifest_url.is_empty() || version_name.is_empty() {
                continue;
            }
            out.push(MojangRuntimeCandidate {
                component: component.clone(),
                platform: platform.to_string(),
                major: major_from_name(&version_name),
                version_name,
                manifest_url: manifest_url.to_string(),
            });
        }
    }
    out.sort_by_key(|c| c.major);
    Ok(out)
}

/// Скачивает и устанавливает официальный рантайм Mojang под нужную версию Java.
/// Возвращает путь к исполняемому файлу `java`.
pub async fn install_mojang_runtime(
    http: &reqwest::Client,
    paths: &GamePaths,
    required_major: u32,
    sink: ProgressSink,
    cancel: &CancellationToken,
) -> Result<PathBuf> {
    let candidates = mojang_runtime_candidates(http).await?;
    let chosen = candidates
        .iter()
        .filter(|c| c.major == required_major)
        .max_by_key(|c| c.version_name.clone())
        .or_else(|| candidates.iter().filter(|c| c.major > required_major).min_by_key(|c| c.major))
        .ok_or_else(|| {
            NexusError::NotFound(format!(
                "Mojang не публикует рантайм для Java {required_major} на этой платформе"
            ))
        })?;

    let target = paths
        .java_dir()
        .join(format!("{}-{}", chosen.component, chosen.version_name));
    std::fs::create_dir_all(&target)?;

    let manifest_bytes = downloader::fetch_bytes(http, &chosen.manifest_url, 32 * 1024 * 1024).await?;
    let manifest: serde_json::Value = serde_json::from_slice(&manifest_bytes)?;
    let files = manifest
        .get("files")
        .and_then(|f| f.as_object())
        .ok_or_else(|| NexusError::msg("манифест рантайма Mojang повреждён"))?;

    let mut tasks: Vec<Task> = Vec::new();
    let mut links: Vec<(PathBuf, String)> = Vec::new();

    for (rel, entry) in files {
        let kind = entry.get("type").and_then(|t| t.as_str()).unwrap_or("file");
        // защита от path traversal в манифесте
        let dest = safe_join(&target, rel)?;
        match kind {
            "directory" => {
                std::fs::create_dir_all(&dest)?;
            }
            "link" => {
                if let Some(t) = entry.get("target").and_then(|t| t.as_str()) {
                    links.push((dest, t.to_string()));
                }
            }
            _ => {
                let raw = entry.get("downloads").and_then(|d| d.get("raw"));
                let (url, sha1, size, exec) = match raw {
                    Some(r) => (
                        r.get("url").and_then(|u| u.as_str()).unwrap_or("").to_string(),
                        r.get("sha1").and_then(|s| s.as_str()).map(|s| s.to_string()),
                        r.get("size").and_then(|s| s.as_u64()),
                        r.get("executable").and_then(|e| e.as_bool()).unwrap_or(false),
                    ),
                    None => (String::new(), None, None, false),
                };
                if url.is_empty() {
                    continue;
                }
                let mut t = Task::new(url, dest).with_sha1(sha1).with_size(size);
                t.executable = exec;
                t.label = rel.clone();
                tasks.push(t);
            }
        }
    }

    let stats = downloader::run_pool(
        http,
        tasks,
        PoolOptions {
            concurrency: 8,
            retries: 2,
            verify_existing: false,
        },
        sink,
        cancel,
    )
    .await?;
    if !stats.failures.is_empty() {
        return Err(NexusError::msg(format!(
            "не удалось скачать рантайм Java: {}",
            stats
                .failures
                .iter()
                .map(|(f, e)| format!("{f} ({e})"))
                .collect::<Vec<_>>()
                .join("; ")
        )));
    }

    #[cfg(unix)]
    for (path, target_rel) in links {
        use std::os::unix::fs::symlink;
        if path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let _ = symlink(target_rel, path);
    }
    #[cfg(not(unix))]
    let _ = links;

    for rel in [
        "jre.bundle/Contents/Home/bin/java",
        "Contents/Home/bin/java",
        "bin/java",
    ] {
        let candidate = target.join(rel);
        if candidate.exists() {
            return Ok(candidate);
        }
    }
    Err(NexusError::NotFound(format!(
        "в установленном рантайме Mojang не найден исполняемый файл java ({})",
        target.display()
    )))
}

/// Публичная обёртка для проверки конкретного пути из настроек.
pub fn validate_java_path(path: &Path) -> Result<JavaRuntime> {
    probe_java(path).ok_or_else(|| {
        NexusError::msg(format!(
            "по пути {} не найден рабочий java (проверьте, что это исполняемый файл JDK/JRE)",
            path.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_version_output() {
        let out = "openjdk version \"17.0.9\" 2023-10-17\nOpenJDK Runtime Environment Temurin-17.0.9+9 (build 17.0.9+9)\n";
        let (major, full, vendor) = parse_java_version(out).unwrap();
        assert_eq!(major, 17);
        assert_eq!(full, "17.0.9");
        assert_eq!(vendor, "Temurin");
    }

    #[test]
    fn parses_legacy_java8_output() {
        let out = "java version \"1.8.0_392\"\nJava(TM) SE Runtime Environment (build 1.8.0_392-b08)\n";
        let (major, _, vendor) = parse_java_version(out).unwrap();
        assert_eq!(major, 8);
        assert_eq!(vendor, "Oracle");
    }

    #[test]
    fn parses_java21() {
        let out = "openjdk version \"21.0.2\" 2024-01-16\nOpenJDK Runtime Environment (build 21.0.2+13)\n";
        assert_eq!(parse_java_version(out).unwrap().0, 21);
    }

    #[test]
    fn selection_prefers_exact_then_newer() {
        let rt = |major: u32| JavaRuntime {
            path: PathBuf::from(format!("/jdk{major}/bin/java")),
            major,
            full_version: format!("{major}.0.1"),
            vendor: "OpenJDK".into(),
            arch: "arm64".into(),
            managed: false,
        };
        let list = vec![rt(8), rt(17), rt(21)];
        assert_eq!(select_runtime(&list, 17).unwrap().major, 17);
        assert_eq!(select_runtime(&list, 11).unwrap().major, 17);
        assert_eq!(select_runtime(&list, 25).unwrap().major, 21);
        assert!(select_runtime(&[], 17).is_none());
    }

    #[test]
    fn major_from_runtime_names() {
        assert_eq!(major_from_name("17.0.8"), 17);
        assert_eq!(major_from_name("1.8.0_74"), 8);
        assert_eq!(major_from_name("21.0.1"), 21);
    }
}
