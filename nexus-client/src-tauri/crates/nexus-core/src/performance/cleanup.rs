//! Обслуживание диска: удаление временных файлов, старых логов и лишних бэкапов.

use crate::error::Result;
use crate::paths::GamePaths;
use serde::Serialize;
use std::path::Path;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupReport {
    pub removed_files: usize,
    pub freed_bytes: u64,
    pub details: Vec<String>,
}

/// Удаляет недокачанные `.part`, содержимое `temp/` и старые `.log` в `logs/`.
pub fn clean_temporary(paths: &GamePaths, keep_logs_days: u64) -> Result<CleanupReport> {
    let mut report = CleanupReport::default();

    // 1) temp/
    let temp = paths.temp();
    if temp.exists() {
        for entry in walk(&temp) {
            if let Some((size, name)) = remove_file(&entry) {
                report.removed_files += 1;
                report.freed_bytes += size;
                report.details.push(format!("temp/{name}"));
            }
        }
    }

    // 2) *.part в каталоге данных (недокачанные файлы)
    let root = paths.root().to_path_buf();
    for entry in walk(&root) {
        if entry.extension().and_then(|e| e.to_str()) == Some("part") {
            if let Some((size, name)) = remove_file(&entry) {
                report.removed_files += 1;
                report.freed_bytes += size;
                report.details.push(format!("{name} (недокачанный файл)"));
            }
        }
    }

    // 3) старые логи
    let logs = paths.logs();
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(keep_logs_days.max(1) * 86400))
        .unwrap_or(SystemTime::UNIX_EPOCH);
    if logs.exists() {
        for entry in walk(&logs) {
            let is_log = matches!(
                entry.extension().and_then(|e| e.to_str()),
                Some("log") | Some("txt") | Some("gz")
            );
            if !is_log {
                continue;
            }
            let old = std::fs::metadata(&entry)
                .and_then(|m| m.modified())
                .map(|m| m < cutoff)
                .unwrap_or(false);
            if old {
                if let Some((size, name)) = remove_file(&entry) {
                    report.removed_files += 1;
                    report.freed_bytes += size;
                    report.details.push(format!("logs/{name} (старше {keep_logs_days} дн.)"));
                }
            }
        }
    }

    Ok(report)
}

/// Оставляет только `keep` последних резервных копий модов.
pub fn prune_backups(backups_dir: &Path, keep: usize) -> Result<CleanupReport> {
    let mut report = CleanupReport::default();
    if !backups_dir.exists() {
        return Ok(report);
    }
    let mut dirs: Vec<_> = std::fs::read_dir(backups_dir)?
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .collect();
    dirs.sort_by_key(|e| e.file_name());
    let excess = dirs.len().saturating_sub(keep.max(1));
    for d in dirs.into_iter().take(excess) {
        let size = dir_size(&d.path());
        if std::fs::remove_dir_all(d.path()).is_ok() {
            report.removed_files += 1;
            report.freed_bytes += size;
            report.details.push(format!(
                "backups/{}",
                d.file_name().to_string_lossy()
            ));
        }
    }
    Ok(report)
}

/// Размер каталога на диске (рекурсивно).
pub fn dir_size(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    walk(path)
        .iter()
        .filter_map(|p| std::fs::metadata(p).ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

/// Рекурсивный обход файлов (без симлинков, с ограничением глубины).
fn walk(root: &Path) -> Vec<std::path::PathBuf> {
    fn inner(dir: &Path, depth: usize, out: &mut Vec<std::path::PathBuf>) {
        if depth > 8 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => inner(&path, depth + 1, out),
                Ok(t) if t.is_file() => out.push(path),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    inner(root, 0, &mut out);
    out
}

fn remove_file(path: &Path) -> Option<(u64, String)> {
    let meta = std::fs::metadata(path).ok()?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    if std::fs::remove_file(path).is_ok() {
        Some((meta.len(), name))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_part_files_and_temp() {
        let dir = tempfile::tempdir().unwrap();
        let paths = GamePaths::new(dir.path());
        std::fs::create_dir_all(paths.temp()).unwrap();
        std::fs::create_dir_all(paths.logs()).unwrap();
        std::fs::create_dir_all(paths.libraries()).unwrap();
        std::fs::write(paths.temp().join("junk.bin"), b"12345").unwrap();
        std::fs::write(paths.libraries().join("x.jar.part"), b"abc").unwrap();
        std::fs::write(paths.logs().join("game.log"), b"log").unwrap();

        let report = clean_temporary(&paths, 7).unwrap();
        assert_eq!(report.removed_files, 2);
        assert_eq!(report.freed_bytes, 8);
        assert!(!paths.temp().join("junk.bin").exists());
        // свежий лог остаётся
        assert!(paths.logs().join("game.log").exists());
    }

    #[test]
    fn prunes_old_backups() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..5 {
            let d = dir.path().join(format!("mods-2024010{i}-000000"));
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("a.jar"), b"x").unwrap();
        }
        let report = prune_backups(dir.path(), 2).unwrap();
        assert_eq!(report.removed_files, 3);
        let left = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(left, 2);
    }
}
