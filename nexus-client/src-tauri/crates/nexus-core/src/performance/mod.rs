//! Performance Engine: мониторинг, рекомендации, обслуживание диска.
//!
//! Уточнение по смыслу: этот модуль оптимизирует **лаунчер** (загрузки, проверки,
//! работу с диском, запуск/контроль процесса игры). Он не «ускоряет Minecraft» —
//! FPS зависит от самой игры, настроек графики и модов.

pub mod cleanup;
pub mod monitor;
pub mod recommend;

pub use cleanup::{clean_temporary, prune_backups, CleanupReport};
pub use monitor::{game_process_stats, is_process_alive, snapshot, GameProcessStats, SystemSnapshot};
pub use recommend::{recommend, Recommendation};
