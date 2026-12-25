//! Общее состояние приложения: пути, БД, HTTP-клиент, кэш сессий, операции.
//!
//! Один экземпляр `AppState` живёт всё время работы приложения и передаётся
//! в каждую IPC-команду через `tauri::State`.

use crate::error::{CmdResult, CommandError};
use nexus_core::auth::keychain::{keys, KeychainStore};
use nexus_core::auth::Session;
use nexus_core::minecraft::Installer;
use nexus_core::paths::GamePaths;
use nexus_core::storage::{AppSettings, Db};
use std::collections::HashMap;
use std::sync::Mutex;
use tokio_util::sync::CancellationToken;

/// Запущенный игровой процесс.
pub struct RunningGame {
    pub pid: u32,
    pub instance_id: String,
    pub version_id: String,
    pub started_at: i64,
    pub history_id: i64,
    /// Канал «остановить игру»: слушает фоновый watcher процесса.
    pub kill_tx: tokio::sync::mpsc::Sender<()>,
}

/// Долгоживущее состояние приложения.
pub struct AppState {
    pub paths: GamePaths,
    pub db: Db,
    pub http: reqwest::Client,
    pub installer: Installer,
    pub keychain: KeychainStore,
    /// Текущие настройки (последняя сохранённая версия в памяти).
    pub settings: Mutex<AppSettings>,
    /// Запущенная игра, если есть.
    pub running: Mutex<Option<RunningGame>>,
    /// Сессии в памяти: id аккаунта → сессия. Refresh-токены — только в Keychain.
    pub sessions: Mutex<HashMap<String, Session>>,
    /// Идущие длительные операции: ключ → токен отмены.
    pub operations: Mutex<HashMap<String, CancellationToken>>,
    /// Последний выданный device code (нужен для отмены входа).
    pub pending_device_code: Mutex<Option<String>>,
}

impl AppState {
    /// Создаёт состояние: готовит каталоги, открывает БД, читает настройки,
    /// поднимает HTTP-клиент.
    pub fn new() -> CmdResult<Self> {
        let paths = GamePaths::default_paths();
        for dir in [
            paths.root().to_path_buf(),
            paths.versions(),
            paths.libraries(),
            paths.assets(),
            paths.instances(),
            paths.java_dir(),
            paths.logs(),
            paths.temp(),
            paths.cache(),
        ] {
            std::fs::create_dir_all(&dir).map_err(|e| {
                CommandError::new(
                    "io",
                    format!("Не удалось создать {}: {e}", dir.display()),
                )
            })?;
        }

        let db = Db::open(&paths.db_path())?;
        let settings = AppSettings::load(&db).unwrap_or_default();

        let http = reqwest::Client::builder()
            .user_agent(concat!("NexusClient/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(120))
            .connect_timeout(std::time::Duration::from_secs(20))
            .pool_max_idle_per_host(16)
            .build()
            .map_err(|e| CommandError::new("http", format!("HTTP-клиент: {e}")))?;

        let installer = Installer::new(paths.clone())?;
        let keychain = KeychainStore::new(nexus_core::auth::keychain::DEFAULT_SERVICE);

        Ok(Self {
            paths,
            db,
            http,
            installer,
            keychain,
            settings: Mutex::new(settings),
            running: Mutex::new(None),
            sessions: Mutex::new(HashMap::new()),
            operations: Mutex::new(HashMap::new()),
            pending_device_code: Mutex::new(None),
        })
    }

    /// Копия текущих настроек — чтобы не держать мьютекс во время работы.
    pub fn settings_snapshot(&self) -> AppSettings {
        self.settings
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default()
    }

    // -----------------------------------------------------------------------
    // Сессии в памяти
    // -----------------------------------------------------------------------

    pub fn store_session(&self, session: Session) {
        if let Ok(mut map) = self.sessions.lock() {
            map.insert(session.profile.id.clone(), session);
        }
    }

    pub fn session_for(&self, account_id: &str) -> Option<Session> {
        self.sessions
            .lock()
            .ok()
            .and_then(|m| m.get(account_id).cloned())
    }

    pub fn drop_session(&self, account_id: &str) {
        if let Ok(mut map) = self.sessions.lock() {
            map.remove(account_id);
        }
    }

    // -----------------------------------------------------------------------
    // Токены: только macOS Keychain
    // -----------------------------------------------------------------------

    pub fn persist_refresh_token(&self, account_id: &str, token: &str) -> CmdResult<()> {
        if token.trim().is_empty() {
            return Err(CommandError::new("integrity", "Пустой refresh-токен"));
        }
        self.keychain
            .set(&keys::refresh_token(account_id), token)
            .map_err(|e| CommandError::new("keychain", e.to_string()))
    }

    pub fn load_refresh_token(&self, account_id: &str) -> Option<String> {
        self.keychain
            .get(&keys::refresh_token(account_id))
            .ok()
            .flatten()
            .filter(|t| !t.trim().is_empty())
    }

    pub fn forget_refresh_token(&self, account_id: &str) {
        let _ = self.keychain.delete(&keys::refresh_token(account_id));
        let _ = self.keychain.delete(&keys::access_token(account_id));
        let _ = self.keychain.delete(&keys::session(account_id));
    }

    // -----------------------------------------------------------------------
    // Длительные операции и их отмена
    // -----------------------------------------------------------------------

    /// Регистрирует операцию и возвращает токен отмены.
    /// Если операция с таким ключом уже идёт — старая отменяется.
    pub fn begin_operation(&self, key: &str) -> CancellationToken {
        let token = CancellationToken::new();
        if let Ok(mut map) = self.operations.lock() {
            if let Some(old) = map.insert(key.to_string(), token.clone()) {
                old.cancel();
            }
        }
        token
    }

    /// Снимает регистрацию операции.
    pub fn finish_operation(&self, key: &str) {
        if let Ok(mut map) = self.operations.lock() {
            map.remove(key);
        }
    }

    pub fn is_installing(&self, key: &str) -> bool {
        self.operations
            .lock()
            .map(|m| m.contains_key(key))
            .unwrap_or(false)
    }

    /// Отменяет операцию по ключу. `false` — такой операции нет.
    pub fn cancel_operation(&self, key: &str) -> bool {
        match self.operations.lock() {
            Ok(mut map) => match map.remove(key) {
                Some(token) => {
                    token.cancel();
                    true
                }
                None => false,
            },
            Err(_) => false,
        }
    }

    pub fn cancel_all(&self) -> usize {
        match self.operations.lock() {
            Ok(mut map) => {
                let n = map.len();
                for (_, token) in map.drain() {
                    token.cancel();
                }
                n
            }
            Err(_) => 0,
        }
    }
}
