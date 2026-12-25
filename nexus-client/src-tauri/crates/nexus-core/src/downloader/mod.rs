//! Параллельный загрузчик: пул задач, потоковый прогресс, проверка SHA-1, отмена.
//!
//! Ключевые свойства:
//! * **Ограниченная конкурентность** — не забиваем канал и файловые дескрипторы.
//! * **Целостность** — файл пишется в `*.part` и переименовывается только после
//!   успешной проверки SHA-1 (если хэш известен из манифеста).
//! * **Отмена** — `CancellationToken` прерывает загрузку в любой момент,
//!   недокачанные `.part` удаляются.
//! * **Идемпотентность** — уже существующие корректные файлы пропускаются,
//!   поэтому повторная установка и «починка» — одна и та же операция.

use crate::error::{NexusError, Result};
use futures::StreamExt;
use sha1::Digest;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

/// Одна задача загрузки.
#[derive(Debug, Clone)]
pub struct Task {
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub executable: bool,
    /// Человекочитаемая метка для UI (имя библиотеки, ассета и т.п.).
    pub label: String,
}

impl Task {
    pub fn new(url: impl Into<String>, dest: impl Into<PathBuf>) -> Self {
        let dest = dest.into();
        let label = dest
            .file_name()
            .and_then(|f| f.to_str())
            .unwrap_or("file")
            .to_string();
        Self {
            url: url.into(),
            dest,
            sha1: None,
            size: None,
            executable: false,
            label,
        }
    }
    pub fn with_sha1(mut self, sha1: Option<String>) -> Self {
        self.sha1 = sha1;
        self
    }
    pub fn with_size(mut self, size: Option<u64>) -> Self {
        self.size = size;
        self
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PoolOptions {
    pub concurrency: usize,
    pub retries: u32,
    /// Проверять SHA-1 существующих файлов (медленнее, но надёжнее).
    pub verify_existing: bool,
}

impl Default for PoolOptions {
    fn default() -> Self {
        Self {
            concurrency: 8,
            retries: 2,
            verify_existing: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PoolProgress {
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub done_files: usize,
    pub total_files: usize,
    pub current: String,
    pub speed_bps: f64,
}

impl PoolProgress {
    pub fn percent(&self) -> f64 {
        if self.total_bytes == 0 {
            if self.total_files == 0 {
                100.0
            } else {
                self.done_files as f64 / self.total_files as f64 * 100.0
            }
        } else {
            (self.done_bytes as f64 / self.total_bytes as f64 * 100.0).min(100.0)
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct PoolStats {
    pub downloaded_files: usize,
    pub verified_files: usize,
    pub skipped_files: usize,
    pub downloaded_bytes: u64,
    pub duration_ms: i64,
    pub failures: Vec<(String, String)>,
}

pub type ProgressSink = Arc<dyn Fn(PoolProgress) + Send + Sync>;

struct Shared {
    done_bytes: AtomicU64,
    total_bytes: AtomicU64,
    done_files: AtomicUsize,
    total_files: AtomicUsize,
    net_bytes: AtomicU64,
    downloaded_files: AtomicUsize,
    verified_files: AtomicUsize,
    skipped_files: AtomicUsize,
    last_emit: Mutex<Instant>,
    started: Instant,
}

impl Shared {
    fn new(total_bytes: u64, total_files: usize) -> Self {
        Self {
            done_bytes: AtomicU64::new(0),
            total_bytes: AtomicU64::new(total_bytes),
            done_files: AtomicUsize::new(0),
            total_files: AtomicUsize::new(total_files),
            net_bytes: AtomicU64::new(0),
            downloaded_files: AtomicUsize::new(0),
            verified_files: AtomicUsize::new(0),
            skipped_files: AtomicUsize::new(0),
            last_emit: Mutex::new(Instant::now() - Duration::from_secs(1)),
            started: Instant::now(),
        }
    }

    fn snapshot(&self, current: String) -> PoolProgress {
        let elapsed = self.started.elapsed().as_secs_f64().max(0.001);
        PoolProgress {
            done_bytes: self.done_bytes.load(Ordering::Relaxed),
            total_bytes: self.total_bytes.load(Ordering::Relaxed),
            done_files: self.done_files.load(Ordering::Relaxed),
            total_files: self.total_files.load(Ordering::Relaxed),
            current,
            speed_bps: self.net_bytes.load(Ordering::Relaxed) as f64 / elapsed,
        }
    }

    /// Троттлинг прогресса: не чаще 10 раз в секунду.
    fn emit(&self, sink: &ProgressSink, current: &str, force: bool) {
        let mut last = match self.last_emit.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        if !force && last.elapsed() < Duration::from_millis(100) {
            return;
        }
        *last = Instant::now();
        drop(last);
        sink(self.snapshot(current.to_string()));
    }
}

/// Запускает пул загрузок. Ошибки отдельных файлов собираются в [`PoolStats::failures`],
/// фатальной считается только отмена.
pub async fn run_pool(
    http: &reqwest::Client,
    tasks: Vec<Task>,
    opts: PoolOptions,
    sink: ProgressSink,
    cancel: &CancellationToken,
) -> Result<PoolStats> {
    let started = Instant::now();
    let total_bytes: u64 = tasks.iter().filter_map(|t| t.size).sum();
    let total_files = tasks.len();
    let shared = Arc::new(Shared::new(total_bytes, total_files));

    let mut failures: Vec<(String, String)> = Vec::new();

    let mut stream = futures::stream::iter(tasks.into_iter().map(|task| {
        let http = http.clone();
        let shared = shared.clone();
        let sink = sink.clone();
        let cancel = cancel.clone();
        async move {
            let res = handle_task(&http, &task, opts, &shared, &sink, &cancel).await;
            (task, res)
        }
    }))
    .buffer_unordered(opts.concurrency.clamp(1, 64));

    while let Some((task, res)) = stream.next().await {
        match res {
            Ok(_) => {
                shared.done_files.fetch_add(1, Ordering::Relaxed);
                shared.emit(&sink, &task.label, false);
            }
            Err(NexusError::Cancelled) => {
                return Err(NexusError::Cancelled);
            }
            Err(e) => {
                shared.done_files.fetch_add(1, Ordering::Relaxed);
                failures.push((task.label.clone(), e.to_string()));
            }
        }
    }

    let final_progress = shared.snapshot("готово".to_string());
    sink(final_progress);

    Ok(PoolStats {
        downloaded_files: shared.downloaded_files.load(Ordering::Relaxed),
        verified_files: shared.verified_files.load(Ordering::Relaxed),
        skipped_files: shared.skipped_files.load(Ordering::Relaxed),
        downloaded_bytes: shared.net_bytes.load(Ordering::Relaxed),
        duration_ms: started.elapsed().as_millis() as i64,
        failures,
    })
}

async fn handle_task(
    http: &reqwest::Client,
    task: &Task,
    opts: PoolOptions,
    shared: &Arc<Shared>,
    sink: &ProgressSink,
    cancel: &CancellationToken,
) -> Result<()> {
    if cancel.is_cancelled() {
        return Err(NexusError::Cancelled);
    }

    // Уже установлено?
    if task.dest.exists() {
        let meta = tokio::fs::metadata(&task.dest).await?;
        let size_ok = match task.size {
            Some(expected) => meta.len() == expected,
            None => true,
        };
        if size_ok {
            if !opts.verify_existing {
                shared.skipped_files.fetch_add(1, Ordering::Relaxed);
                if let Some(size) = task.size {
                    shared.done_bytes.fetch_add(size, Ordering::Relaxed);
                }
                return Ok(());
            }
            if let Some(expected) = &task.sha1 {
                let dest = task.dest.clone();
                let actual = tokio::task::spawn_blocking(move || crate::util::sha1_file(&dest))
                    .await
                    .map_err(|e| NexusError::msg(format!("сбой проверки файла: {e}")))??;
                if &actual == expected {
                    shared.skipped_files.fetch_add(1, Ordering::Relaxed);
                    shared.verified_files.fetch_add(1, Ordering::Relaxed);
                    if let Some(size) = task.size {
                        shared.done_bytes.fetch_add(size, Ordering::Relaxed);
                    }
                    return Ok(());
                }
            } else {
                shared.skipped_files.fetch_add(1, Ordering::Relaxed);
                return Ok(());
            }
        }
    }

    let mut attempt = 0;
    loop {
        attempt += 1;
        match download_once(http, task, shared, sink, cancel).await {
            Ok(()) => {
                shared.downloaded_files.fetch_add(1, Ordering::Relaxed);
                return Ok(());
            }
            Err(NexusError::Cancelled) => return Err(NexusError::Cancelled),
            Err(e) => {
                if attempt > opts.retries {
                    return Err(e);
                }
                // экспоненциальная пауза перед повтором
                tokio::time::sleep(Duration::from_millis(400 * attempt as u64)).await;
                if cancel.is_cancelled() {
                    return Err(NexusError::Cancelled);
                }
            }
        }
    }
}

async fn download_once(
    http: &reqwest::Client,
    task: &Task,
    shared: &Arc<Shared>,
    sink: &ProgressSink,
    cancel: &CancellationToken,
) -> Result<()> {
    let resp = http.get(&task.url).send().await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(NexusError::msg(format!(
            "HTTP {status} для {}",
            task.url
        )));
    }
    if let Some(parent) = task.dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let part = part_path(&task.dest);
    let _ = tokio::fs::remove_file(&part).await;

    let mut file = tokio::fs::File::create(&part).await?;
    let mut hasher = sha1::Sha1::new();
    let mut response = resp;

    while let Some(chunk) = response.chunk().await? {
        if cancel.is_cancelled() {
            drop(file);
            let _ = tokio::fs::remove_file(&part).await;
            return Err(NexusError::Cancelled);
        }
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        shared.net_bytes.fetch_add(chunk.len() as u64, Ordering::Relaxed);
        shared.done_bytes.fetch_add(chunk.len() as u64, Ordering::Relaxed);
        shared.emit(sink, &task.label, false);
    }

    file.flush().await?;
    drop(file);

    if let Some(expected) = &task.sha1 {
        let actual = hex::encode(hasher.finalize());
        if &actual != expected {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(NexusError::Integrity {
                path: task.dest.display().to_string(),
                expected: expected.clone(),
                actual,
            });
        }
    }

    tokio::fs::rename(&part, &task.dest).await?;

    if task.executable {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = tokio::fs::metadata(&task.dest).await?.permissions();
            perms.set_mode(0o755);
            tokio::fs::set_permissions(&task.dest, perms).await?;
        }
    }
    Ok(())
}

fn part_path(dest: &Path) -> PathBuf {
    let name = dest
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or("download");
    dest.with_file_name(format!("{name}.part"))
}

/// Скачивает один файл целиком в память с ограничением размера.
pub async fn fetch_bytes(
    http: &reqwest::Client,
    url: &str,
    max_bytes: usize,
) -> Result<Vec<u8>> {
    let resp = http.get(url).send().await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(NexusError::msg(format!("HTTP {status} для {url}")));
    }
    let bytes = resp.bytes().await?;
    if bytes.len() > max_bytes {
        return Err(NexusError::msg(format!(
            "ответ {url} превышает лимит {} байт",
            max_bytes
        )));
    }
    Ok(bytes.to_vec())
}

/// Считает SHA-1 файла асинхронно (в блокирующем пуле).
pub async fn sha1_of_file(path: PathBuf) -> Result<String> {
    tokio::task::spawn_blocking(move || crate::util::sha1_file(&path))
        .await
        .map_err(|e| NexusError::msg(format!("сбой проверки файла: {e}")))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_from_bytes() {
        let p = PoolProgress {
            done_bytes: 50,
            total_bytes: 200,
            ..Default::default()
        };
        assert!((p.percent() - 25.0).abs() < 1e-6);
    }

    #[test]
    fn percent_from_files_when_size_unknown() {
        let p = PoolProgress {
            done_files: 3,
            total_files: 4,
            ..Default::default()
        };
        assert!((p.percent() - 75.0).abs() < 1e-6);
        assert_eq!(PoolProgress::default().percent(), 100.0);
    }

    #[test]
    fn part_path_is_sibling() {
        let p = part_path(Path::new("/a/b/file.jar"));
        assert_eq!(p, PathBuf::from("/a/b/file.jar.part"));
    }

    #[tokio::test]
    async fn cancelled_pool_returns_cancelled() {
        let http = crate::http::client().unwrap();
        let cancel = CancellationToken::new();
        cancel.cancel();
        let task = Task::new("https://example.com/x", "/tmp/nx-test/x");
        let sink: ProgressSink = Arc::new(|_| {});
        let res = run_pool(
            &http,
            vec![task],
            PoolOptions {
                concurrency: 1,
                retries: 0,
                verify_existing: false,
            },
            sink,
            &cancel,
        )
        .await;
        assert!(matches!(res, Err(NexusError::Cancelled)));
    }
}
