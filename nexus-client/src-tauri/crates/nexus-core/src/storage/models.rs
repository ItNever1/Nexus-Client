use serde::{Deserialize, Serialize};

/// Аккаунт Microsoft / Minecraft (токены сюда **не** пишутся — они в Keychain).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    pub added_at: i64,
    pub last_used_at: Option<i64>,
    pub active: bool,
}

/// Профиль запуска: версия + настройки + отдельная папка игры.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub version_id: String,
    pub loader: String,
    pub loader_version: Option<String>,
    pub game_dir: String,
    pub java_path: Option<String>,
    pub ram_mb: u32,
    pub jvm_args: String,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub vsync: bool,
    pub fps_limit: u32,
    pub created_at: i64,
    pub last_played_at: Option<i64>,
    pub total_play_ms: i64,
}

impl Instance {
    /// Дефолтный профиль для новой установки.
    pub fn new(name: &str, version_id: &str, game_dir: &str, ram_mb: u32) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.to_string(),
            version_id: version_id.to_string(),
            loader: crate::minecraft::loaders::detect_loader(version_id)
                .as_str()
                .to_string(),
            loader_version: None,
            game_dir: game_dir.to_string(),
            java_path: None,
            ram_mb,
            jvm_args: String::new(),
            width: 1280,
            height: 720,
            fullscreen: false,
            vsync: true,
            fps_limit: 0,
            created_at: crate::util::now_ms(),
            last_played_at: None,
            total_play_ms: 0,
        }
    }
}

/// Запись истории запусков.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRecord {
    pub id: i64,
    pub instance_id: String,
    pub version_id: String,
    pub started_at: i64,
    pub ended_at: Option<i64>,
    pub duration_ms: i64,
    pub exit_code: Option<i32>,
    pub crashed: bool,
}

/// Избранный / недавний сервер.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerEntry {
    pub id: i64,
    pub name: String,
    pub address: String,
    pub instance_id: Option<String>,
    pub favorite: bool,
    pub last_played_at: Option<i64>,
    pub play_count: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_defaults_detect_loader() {
        let i = Instance::new("Main", "fabric-loader-0.15.11-1.20.1", "/tmp/g", 4096);
        assert_eq!(i.loader, "fabric");
        assert_eq!(i.ram_mb, 4096);
        assert!(!i.id.is_empty());
        assert!(i.created_at > 0);
    }
}
