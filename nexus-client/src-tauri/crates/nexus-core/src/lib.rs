//! # nexus-core
//!
//! Движок Nexus Client. Здесь живёт вся логика, которая не зависит от Tauri:
//!
//! * [`minecraft`] — манифесты Mojang, установка версий, сборка classpath, запуск игры
//! * [`auth`] — Microsoft OAuth 2.0 (device code), Xbox Live, Minecraft Services, macOS Keychain
//! * [`downloader`] — параллельная загрузка с проверкой SHA-1 и отменой
//! * [`performance`] — мониторинг ресурсов, рекомендации, очистка временных файлов
//! * [`storage`] — SQLite: профили, история запусков, серверы, настройки
//!
//! Crate сознательно не зависит от GUI — поэтому он собирается и тестируется
//! на любой платформе, включая CI и Linux-песочницу.

pub mod auth;
pub mod downloader;
pub mod error;
pub mod http;
pub mod minecraft;
pub mod paths;
pub mod performance;
pub mod storage;
pub mod util;

pub use error::{NexusError, Result};

/// Имя лаунчера, подставляется в `${launcher_name}`.
pub const LAUNCHER_NAME: &str = "NexusClient";
/// Версия лаунчера, подставляется в `${launcher_version}`.
pub const LAUNCHER_VERSION: &str = env!("CARGO_PKG_VERSION");

/// User-Agent для всех исходящих запросов.
pub const USER_AGENT: &str = concat!(
    "NexusClient/",
    env!("CARGO_PKG_VERSION"),
    " (macOS; Minecraft Java Edition launcher)"
);

/// Официальный манифест версий Mojang.
pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

/// Манифест JRE, которые распространяет Mojang.
pub const JAVA_RUNTIME_MANIFEST_URL: &str =
    "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

/// Meta API Fabric.
pub const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
/// Meta API Quilt.
pub const QUILT_META: &str = "https://meta.quiltmc.org/v3";
/// Maven Forge.
pub const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
/// Maven NeoForge.
pub const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases";
/// Публичный API Modrinth (для поиска модов).
pub const MODRINTH_API: &str = "https://api.modrinth.com/v2";
