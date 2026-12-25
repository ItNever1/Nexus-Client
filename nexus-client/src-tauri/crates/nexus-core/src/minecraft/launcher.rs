//! Сборка командной строки Java и запуск процесса Minecraft.
//!
//! Все подстановки (`${auth_access_token}`, `${classpath}`, …) выполняются здесь,
//! по правилам официального лаунчера. Процесс запускается напрямую, без shell,
//! поэтому пользовательские параметры не могут внедрить команды.

use crate::error::{NexusError, Result};
use crate::minecraft::version::{self, LaunchEnv, VersionJson};
use crate::paths::GamePaths;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use tokio::io::{AsyncBufReadExt, BufReader};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchSettings {
    pub java_path: PathBuf,
    pub game_dir: PathBuf,
    pub ram_mb: u32,
    #[serde(default)]
    pub jvm_args: String,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    #[serde(default)]
    pub demo: bool,
    #[serde(default)]
    pub server: Option<String>,
    #[serde(default)]
    pub port: Option<u16>,
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    #[serde(default = "default_user_type")]
    pub user_type: String,
    #[serde(default)]
    pub xuid: Option<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub extra_game_args: Vec<String>,
}

fn default_user_type() -> String {
    "msa".to_string()
}

impl LaunchSettings {
    /// Проверяет настройки перед запуском.
    pub fn validate(&self) -> Result<()> {
        if !self.java_path.exists() {
            return Err(NexusError::msg(format!(
                "исполняемый файл Java не найден: {}",
                self.java_path.display()
            )));
        }
        if self.ram_mb < 512 {
            return Err(NexusError::msg("минимум 512 МБ RAM для запуска"));
        }
        if self.ram_mb > 65536 {
            return Err(NexusError::msg("запрошено нереалистичное количество RAM"));
        }
        if self.width < 320 || self.height < 240 {
            return Err(NexusError::msg("слишком маленькое разрешение окна"));
        }
        if self.access_token.is_empty() || self.uuid.is_empty() {
            return Err(NexusError::NotConfigured(
                "не выполнен вход в аккаунт Microsoft".into(),
            ));
        }
        crate::util::validate_jvm_args(&self.jvm_args)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPlan {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// Безопасное превью команды: токен доступа замаскирован.
    pub preview: String,
    pub main_class: String,
    pub version_id: String,
}

/// Строит план запуска: программа, аргументы, рабочий каталог.
pub fn build_plan(
    version: &VersionJson,
    paths: &GamePaths,
    settings: &LaunchSettings,
) -> Result<LaunchPlan> {
    settings.validate()?;

    let env = LaunchEnv::macos().with_features(HashMap::from([
        ("has_custom_resolution".to_string(), true),
        ("is_demo_user".to_string(), settings.demo),
        ("has_quick_plays_support".to_string(), false),
        ("is_quick_play_singleplayer".to_string(), false),
        ("is_quick_play_multiplayer".to_string(), false),
        ("is_quick_play_realms".to_string(), false),
    ]));

    let libs = version.resolve_libraries(paths, &env)?;
    let classpath = version.classpath(paths, &libs)?;
    let natives = paths.version_dir(&version.id)?.join("natives");
    let assets_root = paths.assets();
    let asset_index = version.asset_index_id();

    let mut vars: HashMap<String, String> = HashMap::new();
    vars.insert("auth_player_name".into(), settings.username.clone());
    vars.insert("version_name".into(), version.id.clone());
    vars.insert("game_directory".into(), settings.game_dir.display().to_string());
    vars.insert("assets_root".into(), assets_root.display().to_string());
    vars.insert("game_assets".into(), assets_root.display().to_string());
    vars.insert("assets_index_name".into(), asset_index.clone());
    vars.insert("auth_uuid".into(), settings.uuid.replace('-', ""));
    vars.insert("auth_access_token".into(), settings.access_token.clone());
    vars.insert("auth_session".into(), settings.access_token.clone());
    vars.insert(
        "clientid".into(),
        settings.client_id.clone().unwrap_or_default(),
    );
    vars.insert("auth_xuid".into(), settings.xuid.clone().unwrap_or_default());
    vars.insert("user_type".into(), settings.user_type.clone());
    vars.insert("version_type".into(), version.version_type.clone());
    vars.insert("user_properties".into(), "{}".into());
    vars.insert("natives_directory".into(), natives.display().to_string());
    vars.insert("launcher_name".into(), crate::LAUNCHER_NAME.into());
    vars.insert("launcher_version".into(), crate::LAUNCHER_VERSION.into());
    vars.insert("classpath".into(), classpath);
    vars.insert("classpath_separator".into(), ":".into());
    vars.insert("library_directory".into(), paths.libraries().display().to_string());
    vars.insert("resolution_width".into(), settings.width.to_string());
    vars.insert("resolution_height".into(), settings.height.to_string());

    let mut args: Vec<String> = Vec::new();

    // --- JVM ---
    args.push(format!("-Xmx{}M", settings.ram_mb));
    args.push(format!("-Xms{}M", (settings.ram_mb / 2).max(256)));
    // Безопасные и полезные для стабильности флаги (никакой «магии» и автоагрессивных
    // GC-настроек — только то, что рекомендует сам Mojang/Apple).
    args.push("-Dfile.encoding=UTF-8".to_string());
    args.push("-Djava.awt.headless=false".to_string());
    args.push(format!("-Dorg.lwjgl.librarypath={}", natives.display()));

    if !settings.jvm_args.trim().is_empty() {
        let validated = crate::util::validate_jvm_args(&settings.jvm_args)?;
        for token in validated.split_whitespace() {
            args.push(token.to_string());
        }
    }

    if let Some(arguments) = &version.arguments {
        args.extend(version::expand_arguments(&arguments.jvm, &env, &vars));
    }

    // Конфигурация логирования (официальный аргумент из манифеста)
    if let Some(logging) = &version.logging {
        if let Some(client) = &logging.client {
            if let Some(tpl) = &client.argument {
                let file_id = client
                    .file
                    .as_ref()
                    .map(|f| f.id.clone())
                    .unwrap_or_default();
                if !file_id.is_empty() {
                    let log_path = paths
                        .assets()
                        .join("log_configs")
                        .join(format!("{file_id}.xml"));
                    let mut v = vars.clone();
                    v.insert("path".into(), log_path.display().to_string());
                    args.push(version::substitute(tpl, &v));
                }
            }
        }
    }

    // Legacy-версии без блока arguments
    if version.arguments.is_none() {
        args.push("-Djava.library.path=${natives_directory}".to_string());
        args.push("-cp".to_string());
        args.push("${classpath}".to_string());
        args = args
            .iter()
            .map(|a| version::substitute(a, &vars))
            .collect();
    }

    if version.main_class.is_empty() {
        return Err(NexusError::msg(
            "в манифесте версии отсутствует mainClass",
        ));
    }
    args.push(version.main_class.clone());

    // --- Аргументы игры ---
    if let Some(arguments) = &version.arguments {
        args.extend(version::expand_arguments(&arguments.game, &env, &vars));
    } else if let Some(legacy) = &version.minecraft_arguments {
        for token in legacy.split_whitespace() {
            args.push(version::substitute(token, &vars));
        }
    }

    // Дополнительные флаги, которых нет в манифесте
    if settings.fullscreen {
        args.push("--fullscreen".to_string());
    }
    if let Some(server) = &settings.server {
        let addr = crate::util::validate_server_address(server)?;
        let (host, port) = match addr.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), p.parse::<u16>().ok()),
            None => (addr.clone(), None),
        };
        args.push("--server".to_string());
        args.push(host);
        if let Some(p) = port.or(settings.port) {
            args.push("--port".to_string());
            args.push(p.to_string());
        }
    }
    for extra in &settings.extra_game_args {
        args.push(extra.clone());
    }

    let preview = format!(
        "{} {}",
        settings.java_path.display(),
        args.iter()
            .map(|a| {
                if a == &settings.access_token {
                    "<токен скрыт>".to_string()
                } else if a.len() > 120 {
                    format!("{}…", &a[..120])
                } else {
                    a.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    );

    Ok(LaunchPlan {
        program: settings.java_path.display().to_string(),
        args,
        cwd: settings.game_dir.clone(),
        preview,
        main_class: version.main_class.clone(),
        version_id: version.id.clone(),
    })
}

#[derive(Debug)]
pub struct SpawnedGame {
    pub pid: u32,
    pub child: tokio::process::Child,
    pub log_path: PathBuf,
}

/// Запускает игру. stdout/stderr перенаправляются в лог-файл и в колбэк `on_line`.
pub fn spawn(
    plan: &LaunchPlan,
    log_path: PathBuf,
    on_line: impl Fn(String) + Send + Sync + 'static,
) -> Result<SpawnedGame> {
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::create_dir_all(&plan.cwd)?;

    let mut child = tokio::process::Command::new(&plan.program)
        .args(&plan.args)
        .current_dir(&plan.cwd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| {
            NexusError::msg(format!(
                "не удалось запустить Java ({}): {e}",
                plan.program
            ))
        })?;

    let pid = child.id().unwrap_or(0);
    let callback = std::sync::Arc::new(on_line);

    if let Some(stdout) = child.stdout.take() {
        spawn_log_pump(stdout, log_path.clone(), callback.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_log_pump(stderr, log_path.clone(), callback);
    }

    Ok(SpawnedGame {
        pid,
        child,
        log_path,
    })
}

fn spawn_log_pump<R>(reader: R, log_path: PathBuf, on_line: std::sync::Arc<dyn Fn(String) + Send + Sync>)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        use tokio::io::AsyncWriteExt;
        let mut lines = BufReader::new(reader).lines();
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .await
            .ok();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(f) = file.as_mut() {
                let _ = f.write_all(format!("{line}\n").as_bytes()).await;
            }
            on_line(line);
        }
        if let Some(mut f) = file {
            let _ = f.flush().await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_version() -> VersionJson {
        serde_json::from_str(
            r#"{
              "id":"1.20.1",
              "type":"release",
              "mainClass":"net.minecraft.client.main.Main",
              "assetIndex":{"id":"5"},
              "libraries":[],
              "arguments":{
                "jvm":["-Djava.library.path=${natives_directory}","-cp","${classpath}"],
                "game":["--username","${auth_player_name}","--version","${version_name}",
                        "--accessToken","${auth_access_token}","--uuid","${auth_uuid}",
                        "--assetsIndex","${assets_index_name}"]
              }
            }"#,
        )
        .unwrap()
    }

    fn settings(java: PathBuf) -> LaunchSettings {
        LaunchSettings {
            java_path: java,
            game_dir: PathBuf::from("/tmp/nx/instances/main"),
            ram_mb: 4096,
            jvm_args: "-XX:+UseG1GC".into(),
            width: 1280,
            height: 720,
            fullscreen: false,
            demo: false,
            server: None,
            port: None,
            username: "Steve".into(),
            uuid: "069a79f444e94726a5befca90e38aaf5".into(),
            access_token: "secret-token-value".into(),
            user_type: "msa".into(),
            xuid: Some("123".into()),
            client_id: None,
            extra_game_args: vec![],
        }
    }

    fn fake_java(dir: &std::path::Path) -> PathBuf {
        let p = dir.join("java");
        std::fs::write(&p, b"#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        p
    }

    #[test]
    fn plan_contains_memory_and_auth_args() {
        let dir = tempfile::tempdir().unwrap();
        let java = fake_java(dir.path());
        let paths = GamePaths::new(dir.path());
        // создаём фиктивный jar, иначе classpath пуст
        std::fs::create_dir_all(paths.version_dir("1.20.1").unwrap()).unwrap();
        std::fs::write(paths.version_jar("1.20.1").unwrap(), b"jar").unwrap();

        let plan = build_plan(&sample_version(), &paths, &settings(java)).unwrap();
        assert!(plan.args.iter().any(|a| a == "-Xmx4096M"));
        assert!(plan.args.iter().any(|a| a == "-XX:+UseG1GC"));
        assert!(plan.args.iter().any(|a| a == "Steve"));
        assert!(plan.args.iter().any(|a| a == "1.20.1"));
        assert!(plan.args.iter().any(|a| a == "5"));
        assert_eq!(plan.main_class, "net.minecraft.client.main.Main");
        assert!(!plan.preview.contains("secret-token-value"));
        assert!(plan.preview.contains("<токен скрыт>"));
    }

    #[test]
    fn rejects_dangerous_jvm_args() {
        let dir = tempfile::tempdir().unwrap();
        let java = fake_java(dir.path());
        let paths = GamePaths::new(dir.path());
        std::fs::create_dir_all(paths.version_dir("1.20.1").unwrap()).unwrap();
        std::fs::write(paths.version_jar("1.20.1").unwrap(), b"jar").unwrap();
        let mut s = settings(java);
        s.jvm_args = "-javaagent:/tmp/evil.jar".into();
        assert!(build_plan(&sample_version(), &paths, &s).is_err());
    }

    #[test]
    fn missing_java_is_reported() {
        let paths = GamePaths::new("/tmp/nx-nonexistent");
        let s = settings(PathBuf::from("/definitely/not/java"));
        let err = build_plan(&sample_version(), &paths, &s).unwrap_err();
        assert!(err.to_string().contains("Java"));
    }

    #[tokio::test]
    async fn spawns_process_and_captures_log() {
        let dir = tempfile::tempdir().unwrap();
        let script = dir.path().join("fake-java.sh");
        std::fs::write(&script, "#!/bin/sh\necho 'LWJGL: initialized'\necho 'done'\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let plan = LaunchPlan {
            program: script.display().to_string(),
            args: vec![],
            cwd: dir.path().to_path_buf(),
            preview: "x".into(),
            main_class: "Main".into(),
            version_id: "test".into(),
        };
        let log = dir.path().join("logs/game.log");
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let s2 = seen.clone();
        let mut spawned = spawn(&plan, log.clone(), move |line| {
            s2.lock().unwrap().push(line);
        })
        .unwrap();
        let status = spawned.child.wait().await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        assert!(status.success());
        assert!(spawned.pid > 0);
        let text = std::fs::read_to_string(&log).unwrap();
        assert!(text.contains("LWJGL: initialized"));
        assert!(seen.lock().unwrap().iter().any(|l| l.contains("done")));
    }
}
