//! Всё, что связано с Minecraft Java Edition: манифесты, установка, лоадеры,
//! Java-рантаймы, сборка аргументов запуска и управление модами.

pub mod installer;
pub mod java;
pub mod launcher;
pub mod loaders;
pub mod manifest;
pub mod mods;
pub mod version;

pub use installer::{InstallOptions, InstallReport, Installer, IntegrityReport, Stage};
pub use launcher::{LaunchPlan, LaunchSettings, SpawnedGame};
pub use loaders::{LoaderBuild, LoaderKind};
pub use version::{LaunchEnv, VersionJson};
