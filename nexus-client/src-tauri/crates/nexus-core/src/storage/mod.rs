//! Локальное хранилище: SQLite для профилей, истории и серверов,
//! типизированные настройки приложения.

pub mod db;
pub mod models;
pub mod settings;

pub use db::Db;
pub use models::{Account, Instance, LaunchRecord, ServerEntry};
pub use settings::AppSettings;
