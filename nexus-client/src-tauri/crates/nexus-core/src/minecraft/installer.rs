//! Установка версии Minecraft: разрешение манифеста, загрузка клиента, библиотек,
//! нативных библиотек и ассетов, распаковка нативов, проверка целостности и починка.
//!
//! Один и тот же код отвечает и за первую установку, и за «проверить целостность»:
//! корректные файлы пропускаются, повреждённые и отсутствующие скачиваются заново.

use crate::downloader::{self, PoolOptions, PoolProgress, ProgressSink, Task};
use crate::error::{NexusError, Result};
use crate::minecraft::manifest::{self, AssetIndex, VersionManifest};
use crate::minecraft::version::{self, LaunchEnv, ResolvedLibrary, VersionJson};
use crate::paths::{safe_join, GamePaths};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

/// Этапы установки — отображаются в UI как «текущий этап запуска».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Resolve,
    Java,
    Libraries,
    Client,
    Assets,
    Logging,
    Natives,
    Done,
}

impl Stage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Resolve => "Проверка версии",
            Self::Java => "Java Runtime",
            Self::Libraries => "Библиотеки",
            Self::Client => "Клиент Minecraft",
            Self::Assets => "Ресурсы игры",
            Self::Logging => "Конфигурация логирования",
            Self::Natives => "Нативные библиотеки",
            Self::Done => "Готово",
        }
    }

    /// Диапазон прогресса (начало, длина) в процентах.
    fn range(self) -> (f64, f64) {
        match self {
            Self::Java => (0.0, 100.0),
            Self::Resolve => (0.0, 2.0),
            Self::Libraries => (2.0, 52.0),
            Self::Client => (54.0, 12.0),
            Self::Assets => (66.0, 31.0),
            Self::Logging => (97.0, 1.0),
            Self::Natives => (98.0, 2.0),
            Self::Done => (100.0, 0.0),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub stage: Stage,
    pub stage_label: String,
    pub percent: f64,
    pub done_bytes: u64,
    pub total_bytes: u64,
    pub speed_bps: f64,
    pub done_files: usize,
    pub total_files: usize,
    pub current: String,
    pub message: String,
}

pub type InstallSink = Arc<dyn Fn(InstallProgress) + Send + Sync>;

/// Маппер прогресса пула в прогресс этапа.
fn stage_sink(sink: &InstallSink, stage: Stage, message: &'static str) -> ProgressSink {
    let sink = sink.clone();
    let (base, span) = stage.range();
    Arc::new(move |p: PoolProgress| {
        sink(InstallProgress {
            stage,
            stage_label: stage.label().to_string(),
            percent: (base + span * p.percent() / 100.0).min(100.0),
            done_bytes: p.done_bytes,
            total_bytes: p.total_bytes,
            speed_bps: p.speed_bps,
            done_files: p.done_files,
            total_files: p.total_files,
            current: p.current,
            message: message.to_string(),
        })
    })
}

fn emit_stage(sink: &InstallSink, stage: Stage, percent: f64, message: impl Into<String>) {
    let (base, span) = stage.range();
    sink(InstallProgress {
        stage,
        stage_label: stage.label().to_string(),
        percent: (base + span * percent / 100.0).min(100.0),
        done_bytes: 0,
        total_bytes: 0,
        speed_bps: 0.0,
        done_files: 0,
        total_files: 0,
        current: String::new(),
        message: message.into(),
    });
}

#[derive(Debug, Clone, Copy)]
pub struct InstallOptions {
    pub concurrency: usize,
    /// Проверять SHA-1 у уже существующих файлов (режим «проверить целостность»).
    pub verify_existing: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            concurrency: 8,
            verify_existing: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallReport {
    pub version_id: String,
    pub downloaded_files: usize,
    pub skipped_files: usize,
    pub downloaded_bytes: u64,
    pub duration_ms: i64,
    pub required_java: u32,
    pub failures: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityReport {
    pub version_id: String,
    pub checked_files: usize,
    pub missing: Vec<String>,
    pub corrupt: Vec<String>,
    pub healthy: bool,
}

pub struct Installer {
    http: reqwest::Client,
    paths: GamePaths,
}

impl Installer {
    pub fn new(paths: GamePaths) -> Result<Self> {
        Ok(Self {
            http: crate::http::client()?,
            paths,
        })
    }

    pub fn with_client(paths: GamePaths, http: reqwest::Client) -> Self {
        Self { http, paths }
    }

    pub fn paths(&self) -> &GamePaths {
        &self.paths
    }

    pub async fn fetch_manifest(&self) -> Result<VersionManifest> {
        manifest::fetch_manifest(&self.http).await
    }

    /// Разрешает версию: локальный JSON → манифест → цепочка `inheritsFrom`.
    /// Возвращает уже слитую (готовую к запуску) версию и сохраняет её на диск.
    pub async fn resolve_version(
        &self,
        version_id: &str,
        manifest: Option<&VersionManifest>,
    ) -> Result<VersionJson> {
        let mut owned_manifest: Option<VersionManifest> = None;
        let version = if let Some(local) = manifest::read_local_version(&self.paths, version_id).await? {
            VersionJson::from_value(&local)?
        } else {
            let m = match manifest {
                Some(m) => m.clone(),
                None => {
                    let fetched = self.fetch_manifest().await?;
                    owned_manifest = Some(fetched.clone());
                    fetched
                }
            };
            let summary = manifest::find_version(&m, version_id).ok_or_else(|| {
                NexusError::NotFound(format!("версия {version_id} отсутствует в манифесте Mojang"))
            })?;
            let raw = manifest::download_version_json(&self.http, &self.paths, summary).await?;
            VersionJson::from_value(&raw)?
        };

        // Достраиваем цепочку наследования (Fabric/Quilt/Forge поверх vanilla).
        let mut current = version;
        let mut depth = 0;
        while let Some(parent_id) = current.inherits_from.clone() {
            depth += 1;
            if depth > 4 {
                return Err(NexusError::msg("слишком глубокая цепочка inheritsFrom"));
            }
            let parent = if let Some(local) =
                manifest::read_local_version(&self.paths, &parent_id).await?
            {
                VersionJson::from_value(&local)?
            } else {
                let m = match (&owned_manifest, manifest) {
                    (Some(m), _) => m.clone(),
                    (None, Some(m)) => m.clone(),
                    (None, None) => self.fetch_manifest().await?,
                };
                let summary = manifest::find_version(&m, &parent_id).ok_or_else(|| {
                    NexusError::NotFound(format!("родительская версия {parent_id} не найдена"))
                })?;
                let raw = manifest::download_version_json(&self.http, &self.paths, summary).await?;
                VersionJson::from_value(&raw)?
            };
            current = version::merge_inherited(&current, &parent);
        }

        let dest = self.paths.version_json(version_id)?;
        crate::util::atomic_write(&dest, serde_json::to_vec_pretty(&current)?.as_slice()).await?;
        Ok(current)
    }

    /// Полный цикл установки/починки версии.
    pub async fn install(
        &self,
        version_id: &str,
        opts: InstallOptions,
        sink: InstallSink,
        cancel: &CancellationToken,
    ) -> Result<InstallReport> {
        let started = std::time::Instant::now();
        self.paths.ensure_layout().await?;

        emit_stage(&sink, Stage::Resolve, 0.0, "Чтение манифеста Mojang");
        let version = self.resolve_version(version_id, None).await?;
        emit_stage(
            &sink,
            Stage::Resolve,
            100.0,
            format!("Версия {} разрешена", version.id),
        );

        let env = LaunchEnv::macos();
        let libraries = version.resolve_libraries(&self.paths, &env)?;
        let pool_opts = PoolOptions {
            concurrency: opts.concurrency,
            retries: 2,
            verify_existing: opts.verify_existing,
        };

        let mut total_downloaded = 0u64;
        let mut total_files = 0usize;
        let mut total_skipped = 0usize;
        let mut failures: Vec<String> = Vec::new();

        // 1) Библиотеки
        let lib_tasks: Vec<Task> = libraries
            .iter()
            .filter(|l| !l.is_native)
            .filter_map(library_task)
            .collect();
        let lib_stats = downloader::run_pool(
            &self.http,
            lib_tasks,
            pool_opts,
            stage_sink(&sink, Stage::Libraries, "Загрузка библиотек"),
            cancel,
        )
        .await?;
        total_downloaded += lib_stats.downloaded_bytes;
        total_files += lib_stats.downloaded_files;
        total_skipped += lib_stats.skipped_files;
        failures.extend(lib_stats.failures.iter().map(|(f, e)| format!("{f}: {e}")));

        // 2) Клиентский jar
        let client_tasks: Vec<Task> = match &version.downloads.client {
            Some(a) if !a.url.is_empty() => {
                let dest = self.paths.version_jar(&version.id)?;
                let mut t = Task::new(a.url.clone(), dest).with_sha1(a.sha1.clone()).with_size(a.size);
                t.label = format!("{}.jar", version.id);
                vec![t]
            }
            _ => {
                // У некоторых модифицированных профилей (Fabric/Quilt) клиент берётся
                // из родительской версии — он уже скачан на предыдущем шаге.
                Vec::new()
            }
        };
        if !client_tasks.is_empty() {
            let stats = downloader::run_pool(
                &self.http,
                client_tasks,
                pool_opts,
                stage_sink(&sink, Stage::Client, "Загрузка клиента Minecraft"),
                cancel,
            )
            .await?;
            total_downloaded += stats.downloaded_bytes;
            total_files += stats.downloaded_files;
            total_skipped += stats.skipped_files;
            failures.extend(stats.failures.iter().map(|(f, e)| format!("{f}: {e}")));
        }

        // 3) Ассеты
        emit_stage(&sink, Stage::Assets, 0.0, "Индекс ресурсов");
        let index = self.ensure_asset_index(&version).await?;
        let mut asset_tasks: Vec<Task> = Vec::with_capacity(index.objects.len());
        for (name, obj) in &index.objects {
            let dest = manifest::asset_object_path(&self.paths, &obj.hash)?;
            if let Ok(meta) = std::fs::metadata(&dest) {
                if meta.len() == obj.size {
                    continue;
                }
            }
            let url = format!(
                "https://resources.download.minecraft.net/{}/{}",
                &obj.hash[..2],
                obj.hash
            );
            let mut t = Task::new(url, dest).with_sha1(Some(obj.hash.clone())).with_size(Some(obj.size));
            t.label = name.clone();
            asset_tasks.push(t);
        }
        if !asset_tasks.is_empty() {
            let stats = downloader::run_pool(
                &self.http,
                asset_tasks,
                PoolOptions {
                    concurrency: opts.concurrency.clamp(4, 32),
                    ..pool_opts
                },
                stage_sink(&sink, Stage::Assets, "Загрузка ресурсов игры"),
                cancel,
            )
            .await?;
            total_downloaded += stats.downloaded_bytes;
            total_files += stats.downloaded_files;
            total_skipped += stats.skipped_files;
            failures.extend(stats.failures.iter().map(|(f, e)| format!("{f}: {e}")));
        }

        // 4) Конфигурация логирования
        let mut log_tasks: Vec<Task> = Vec::new();
        if let Some(logging) = &version.logging {
            if let Some(file) = &logging.client.as_ref().and_then(|c| c.file.clone()) {
                if let Some(url) = &file.url {
                    let dest = self
                        .paths
                        .assets()
                        .join("log_configs")
                        .join(format!("{}.xml", file.id));
                    let mut t = Task::new(url.clone(), dest)
                        .with_sha1(file.sha1.clone())
                        .with_size(file.size);
                    t.label = format!("log_configs/{}.xml", file.id);
                    log_tasks.push(t);
                }
            }
        }
        if !log_tasks.is_empty() {
            let stats = downloader::run_pool(
                &self.http,
                log_tasks,
                pool_opts,
                stage_sink(&sink, Stage::Logging, "Конфигурация логирования"),
                cancel,
            )
            .await?;
            total_downloaded += stats.downloaded_bytes;
            total_files += stats.downloaded_files;
            failures.extend(stats.failures.iter().map(|(f, e)| format!("{f}: {e}")));
        }

        // 5) Нативные библиотеки: скачать + распаковать
        emit_stage(&sink, Stage::Natives, 0.0, "Распаковка нативных библиотек");
        let native_libs: Vec<ResolvedLibrary> =
            libraries.iter().filter(|l| l.is_native).cloned().collect();
        if !native_libs.is_empty() {
            let native_tasks: Vec<Task> = native_libs.iter().filter_map(library_task).collect();
            let stats = downloader::run_pool(
                &self.http,
                native_tasks,
                pool_opts,
                stage_sink(&sink, Stage::Natives, "Нативные библиотеки"),
                cancel,
            )
            .await?;
            total_downloaded += stats.downloaded_bytes;
            total_files += stats.downloaded_files;
            total_skipped += stats.skipped_files;
            failures.extend(stats.failures.iter().map(|(f, e)| format!("{f}: {e}")));
            let natives_dir = self.natives_dir(&version.id)?;
            extract_natives(&native_libs, &natives_dir)?;
        }
        emit_stage(&sink, Stage::Natives, 100.0, "Нативные библиотеки готовы");

        emit_stage(&sink, Stage::Done, 100.0, "Установка завершена");

        Ok(InstallReport {
            version_id: version.id.clone(),
            downloaded_files: total_files,
            skipped_files: total_skipped,
            downloaded_bytes: total_downloaded,
            duration_ms: started.elapsed().as_millis() as i64,
            required_java: version.required_java(),
            failures,
        })
    }

    /// Проверка целостности без скачивания: чего не хватает и что повреждено.
    pub async fn verify(&self, version_id: &str) -> Result<IntegrityReport> {
        let version = self.resolve_version(version_id, None).await?;
        let env = LaunchEnv::macos();
        let libraries = version.resolve_libraries(&self.paths, &env)?;
        let mut checked = 0usize;
        let mut missing = Vec::new();
        let mut corrupt = Vec::new();

        for lib in &libraries {
            checked += 1;
            if !lib.path.exists() {
                missing.push(lib.name.clone());
                continue;
            }
            if let Some(expected) = &lib.sha1 {
                let p = lib.path.clone();
                if let Ok(actual) = downloader::sha1_of_file(p).await {
                    if &actual != expected {
                        corrupt.push(lib.name.clone());
                    }
                }
            }
        }

        let jar = self.paths.version_jar(&version.id)?;
        checked += 1;
        if !jar.exists() {
            missing.push(format!("{}.jar", version.id));
        } else if let Some(a) = &version.downloads.client {
            if let Some(expected) = &a.sha1 {
                if let Ok(actual) = downloader::sha1_of_file(jar).await {
                    if &actual != expected {
                        corrupt.push(format!("{}.jar", version.id));
                    }
                }
            }
        }

        Ok(IntegrityReport {
            version_id: version.id,
            checked_files: checked,
            healthy: missing.is_empty() && corrupt.is_empty(),
            missing,
            corrupt,
        })
    }

    /// Каталог нативов версии.
    pub fn natives_dir(&self, version_id: &str) -> Result<PathBuf> {
        Ok(self.paths.version_dir(version_id)?.join("natives"))
    }

    /// Гарантирует наличие и корректность индекса ассетов, возвращает его.
    pub async fn ensure_asset_index(&self, version: &VersionJson) -> Result<AssetIndex> {
        let id = version.asset_index_id();
        let safe_id = crate::paths::safe_component(&id)
            .map_err(|_| NexusError::UnsafePath(format!("некорректный id индекса ассетов: {id}")))?;
        let dest = self.paths.assets_indexes().join(format!("{safe_id}.json"));

        if dest.exists() {
            if let Ok(text) = tokio::fs::read_to_string(&dest).await {
                if let Ok(idx) = serde_json::from_str::<AssetIndex>(&text) {
                    if !idx.objects.is_empty() {
                        return Ok(idx);
                    }
                }
            }
        }

        let index_ref = version.asset_index.as_ref().ok_or_else(|| {
            NexusError::NotFound("в манифесте версии отсутствует assetIndex".into())
        })?;
        let url = index_ref
            .url
            .clone()
            .ok_or_else(|| NexusError::NotFound("нет URL индекса ассетов".into()))?;
        let bytes = downloader::fetch_bytes(&self.http, &url, 64 * 1024 * 1024).await?;
        if let Some(expected) = &index_ref.sha1 {
            let actual = crate::util::sha1_hex(&bytes);
            if &actual != expected {
                return Err(NexusError::Integrity {
                    path: format!("assets/indexes/{safe_id}.json"),
                    expected: expected.clone(),
                    actual,
                });
            }
        }
        let index: AssetIndex = serde_json::from_slice(&bytes)?;
        crate::util::atomic_write(&dest, &bytes).await?;
        Ok(index)
    }

    /// Список установленных версий (по каталогу `versions/`).
    pub async fn installed_versions(&self) -> Result<Vec<String>> {
        let dir = self.paths.versions();
        let mut out = Vec::new();
        if !dir.exists() {
            return Ok(out);
        }
        let mut rd = tokio::fs::read_dir(&dir).await?;
        while let Some(entry) = rd.next_entry().await? {
            if !entry.file_type().await?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if entry.path().join(format!("{name}.json")).exists() {
                out.push(name);
            }
        }
        out.sort();
        Ok(out)
    }

    /// Удаляет версию с диска (JSON, jar, нативы).
    pub async fn remove_version(&self, version_id: &str) -> Result<()> {
        let dir = self.paths.version_dir(version_id)?;
        if !crate::paths::is_inside(&self.paths.versions(), &dir) {
            return Err(NexusError::UnsafePath(version_id.into()));
        }
        if dir.exists() {
            tokio::fs::remove_dir_all(&dir).await?;
        }
        Ok(())
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }
}

fn library_task(lib: &ResolvedLibrary) -> Option<Task> {
    let url = lib.url.clone()?;
    let mut t = Task::new(url, lib.path.clone())
        .with_sha1(lib.sha1.clone())
        .with_size(lib.size);
    t.label = lib.name.clone();
    Some(t)
}

/// Распаковка нативных библиотек с защитой от zip-slip.
fn extract_natives(libs: &[ResolvedLibrary], natives_dir: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(natives_dir)?;
    for lib in libs {
        if !lib.path.exists() {
            continue;
        }
        let file = std::fs::File::open(&lib.path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            let Some(raw_name) = entry.enclosed_name() else {
                continue;
            };
            let name = raw_name.to_string_lossy().replace('\\', "/");
            if name.starts_with("META-INF/") {
                continue;
            }
            if lib.exclude.iter().any(|ex| name.starts_with(ex)) {
                continue;
            }
            if entry.is_dir() {
                continue;
            }
            // Дополнительная защита: путь обязан остаться внутри natives_dir.
            let out_path = safe_join(natives_dir, &name)?;
            if !crate::paths::is_inside(natives_dir, &out_path) {
                return Err(NexusError::UnsafePath(name));
            }
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = std::fs::File::create(&out_path)?;
            std::io::copy(&mut entry, &mut out)?;
        }
    }
    Ok(())
}

/// Строит список задач для версии — используется в тестах и в UI-превью размера.
pub fn plan_tasks(version: &VersionJson, paths: &GamePaths) -> Result<(Vec<Task>, usize)> {
    let env = LaunchEnv::macos();
    let libs = version.resolve_libraries(paths, &env)?;
    let tasks: Vec<Task> = libs.iter().filter_map(library_task).collect();
    let natives = libs.iter().filter(|l| l.is_native).count();
    Ok((tasks, natives))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_percent_ranges_are_ordered() {
        let stages = [
            Stage::Resolve,
            Stage::Libraries,
            Stage::Client,
            Stage::Assets,
            Stage::Logging,
            Stage::Natives,
            Stage::Done,
        ];
        let mut prev = -1.0f64;
        for s in stages {
            let (base, span) = s.range();
            assert!(base >= prev, "{:?} перекрывает предыдущий этап", s);
            assert!(base + span <= 100.0);
            prev = base + span;
        }
    }

    #[test]
    fn stage_sink_maps_progress_into_range() {
        use std::sync::Mutex;
        let captured: Arc<Mutex<Vec<f64>>> = Arc::new(Mutex::new(Vec::new()));
        let c = captured.clone();
        let sink: InstallSink = Arc::new(move |p: InstallProgress| {
            c.lock().unwrap().push(p.percent);
        });
        let pool = stage_sink(&sink, Stage::Libraries, "test");
        pool(PoolProgress {
            done_bytes: 100,
            total_bytes: 100,
            ..Default::default()
        });
        let v = captured.lock().unwrap();
        let (base, span) = Stage::Libraries.range();
        assert!((v[0] - (base + span)).abs() < 1e-6);
    }

    #[test]
    fn native_extraction_blocks_zip_slip() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let jar_path = dir.path().join("natives.jar");
        {
            let f = std::fs::File::create(&jar_path).unwrap();
            let mut zip = zip::ZipWriter::new(f);
            zip.start_file("../../evil.dylib", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"payload").unwrap();
            zip.start_file("libgood.dylib", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"ok").unwrap();
            zip.finish().unwrap();
        }
        let natives = dir.path().join("natives");
        let lib = ResolvedLibrary {
            name: "test:natives".into(),
            path: jar_path,
            relative: PathBuf::from("test.jar"),
            url: None,
            sha1: None,
            size: None,
            is_native: true,
            exclude: vec![],
        };
        let res = extract_natives(&[lib], &natives);
        // zip-slip запись отбрасывается `enclosed_name`, поэтому внешний файл не создан
        assert!(!dir.path().join("evil.dylib").exists());
        assert!(!dir.path().parent().unwrap().join("evil.dylib").exists());
        assert!(res.is_ok(), "распаковка должна продолжаться: {res:?}");
        assert!(natives.join("libgood.dylib").exists());
    }
}
