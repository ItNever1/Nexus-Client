//! Типизированные настройки приложения (единый JSON-объект в таблице `settings`).

use crate::error::Result;
use crate::storage::db::Db;
use serde::{Deserialize, Serialize};

const SETTINGS_KEY: &str = "app.settings";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    /// `dark` | `light` | `system`
    pub theme: String,
    /// `ru` | `en`
    pub language: String,
    /// Пользовательский Application (client) ID из Azure.
    pub microsoft_client_id: String,
    pub last_instance_id: Option<String>,
    pub close_launcher_on_launch: bool,
    pub check_updates: bool,
    pub download_concurrency: u32,
    pub keep_logs_days: u64,
    /// Масштаб интерфейса: 0.9 … 1.3
    pub ui_scale: f64,
    pub accent: String,
    pub show_snapshots: bool,
    /// Сколько последних бэкапов модов хранить.
    pub keep_backups: u64,
    /// Отправлять ли анонимную диагностику (по умолчанию выключено).
    pub telemetry: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            language: "ru".into(),
            microsoft_client_id: String::new(),
            last_instance_id: None,
            close_launcher_on_launch: false,
            check_updates: true,
            download_concurrency: 8,
            keep_logs_days: 7,
            ui_scale: 1.0,
            accent: "violet".into(),
            show_snapshots: false,
            keep_backups: 5,
            telemetry: false,
        }
    }
}

impl AppSettings {
    /// Приводит значения в допустимые границы (защита от некорректного JSON/ввода).
    pub fn sanitized(mut self) -> Self {
        if !["dark", "light", "system"].contains(&self.theme.as_str()) {
            self.theme = "dark".into();
        }
        if !["ru", "en"].contains(&self.language.as_str()) {
            self.language = "ru".into();
        }
        self.download_concurrency = self.download_concurrency.clamp(1, 32);
        self.keep_logs_days = self.keep_logs_days.clamp(1, 365);
        self.keep_backups = self.keep_backups.clamp(1, 50);
        self.ui_scale = if self.ui_scale.is_finite() {
            self.ui_scale.clamp(0.85, 1.35)
        } else {
            1.0
        };
        if self.accent.trim().is_empty() {
            self.accent = "violet".into();
        }
        self.microsoft_client_id = self.microsoft_client_id.trim().to_string();
        self
    }

    pub fn load(db: &Db) -> Result<Self> {
        match db.get_setting(SETTINGS_KEY)? {
            Some(json) => match serde_json::from_str::<AppSettings>(&json) {
                Ok(s) => Ok(s.sanitized()),
                Err(_) => Ok(Self::default()),
            },
            None => Ok(Self::default()),
        }
    }

    pub fn save(&self, db: &Db) -> Result<()> {
        let json = serde_json::to_string(&self.clone().sanitized())?;
        db.set_setting(SETTINGS_KEY, &json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_safe() {
        let s = AppSettings::default();
        assert_eq!(s.theme, "dark");
        assert!(!s.telemetry, "телеметрия по умолчанию выключена");
        assert!(s.microsoft_client_id.is_empty());
        assert_eq!(s.download_concurrency, 8);
    }

    #[test]
    fn sanitize_clamps_values() {
        let s = AppSettings {
            theme: "neon".into(),
            download_concurrency: 999,
            ui_scale: 42.0,
            keep_logs_days: 0,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(s.theme, "dark");
        assert_eq!(s.download_concurrency, 32);
        assert!((s.ui_scale - 1.35).abs() < 1e-9);
        assert_eq!(s.keep_logs_days, 1);
    }

    #[test]
    fn persist_and_reload() {
        let db = Db::open_in_memory().unwrap();
        let mut s = AppSettings::default();
        s.microsoft_client_id = "  abc-123  ".into();
        s.theme = "light".into();
        s.save(&db).unwrap();
        let loaded = AppSettings::load(&db).unwrap();
        assert_eq!(loaded.microsoft_client_id, "abc-123");
        assert_eq!(loaded.theme, "light");
    }

    #[test]
    fn corrupt_json_falls_back_to_defaults() {
        let db = Db::open_in_memory().unwrap();
        db.set_setting(SETTINGS_KEY, "{not json").unwrap();
        assert_eq!(AppSettings::load(&db).unwrap(), AppSettings::default());
    }
}
