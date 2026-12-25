//! Рекомендации по настройкам игры.
//!
//! Важно: это рекомендации **для лаунчера** (сколько RAM выделить, какое разрешение
//! и какие безопасные JVM-флаги использовать). Мы не обещаем «ускорение Minecraft» —
//! Rust ускоряет сам лаунчер: загрузку, установку, проверку файлов и запуск.

use crate::performance::monitor::SystemSnapshot;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub ram_mb: u32,
    pub width: u32,
    pub height: u32,
    pub fps_limit: u32,
    pub vsync: bool,
    pub jvm_args: String,
    pub reason: Vec<String>,
}

/// Сколько RAM отдать игре: 50% системы, но не меньше 2 ГБ и не больше 8 ГБ
/// (больше 8 ГБ vanilla-игре не нужно и вредит GC-паузам).
pub fn recommend_memory_mb(total_ram_bytes: u64) -> u32 {
    let total_mb = (total_ram_bytes / (1024 * 1024)) as u32;
    if total_mb == 0 {
        return 4096;
    }
    let half = (total_mb / 2).max(2048);
    half.clamp(2048, 8192).min(total_mb.saturating_sub(2048).max(2048))
}

/// Выбор разрешения окна по «железу» (без обращения к дисплею — это делает UI).
pub fn recommend_resolution(total_ram_bytes: u64, cores: usize) -> (u32, u32) {
    let ram_gb = total_ram_bytes / (1024 * 1024 * 1024);
    if ram_gb >= 16 && cores >= 8 {
        (1920, 1080)
    } else if ram_gb >= 8 {
        (1600, 900)
    } else {
        (1280, 720)
    }
}

/// Безопасные JVM-флаги: только G1GC (по умолчанию в Java 9+) и разумные лимиты.
/// Никаких агрессивных `-XX:+AggressiveOpts`, `-Xss`-хаков и прочего «тюнинга с форумов».
pub fn recommend_jvm_args(ram_mb: u32) -> String {
    let mut args = vec!["-XX:+UseG1GC".to_string()];
    if ram_mb >= 4096 {
        args.push("-XX:G1NewSizePercent=20".to_string());
        args.push("-XX:G1ReservePercent=20".to_string());
        args.push("-XX:MaxGCPauseMillis=50".to_string());
    }
    args.push("-XX:+UnlockExperimentalVMOptions".to_string());
    args.push("-XX:+DisableExplicitGC".to_string());
    args.join(" ")
}

/// Полная рекомендация для текущей системы.
pub fn recommend(snapshot: &SystemSnapshot) -> Recommendation {
    let ram_mb = recommend_memory_mb(snapshot.total_ram_bytes);
    let (width, height) = recommend_resolution(snapshot.total_ram_bytes, snapshot.cpu_cores);
    let total_gb = snapshot.total_ram_bytes / (1024 * 1024 * 1024);
    let mut reason = vec![format!(
        "Система: {total_gb} ГБ RAM, {} ядер CPU",
        snapshot.cpu_cores
    )];
    reason.push(format!(
        "Выделено {ram_mb} МБ: половина физической памяти, но не более 8 ГБ — этого достаточно даже с модами"
    ));
    if ram_mb <= 2048 {
        reason.push(
            "Памяти мало: закройте лишние приложения, иначе игра будет подвисать".to_string(),
        );
    }
    if snapshot.cpu_cores >= 8 {
        reason.push("Много ядер — можно смело включать шейдеры через Iris/OptiFine".to_string());
    }
    Recommendation {
        ram_mb,
        width,
        height,
        fps_limit: 0,
        vsync: true,
        jvm_args: recommend_jvm_args(ram_mb),
        reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn memory_scales_with_system() {
        assert_eq!(recommend_memory_mb(4 * GB), 2048);
        assert_eq!(recommend_memory_mb(8 * GB), 4096);
        assert_eq!(recommend_memory_mb(16 * GB), 8192);
        // очень много RAM — всё равно не больше 8 ГБ
        assert_eq!(recommend_memory_mb(64 * GB), 8192);
        // неизвестный объём — безопасный дефолт
        assert_eq!(recommend_memory_mb(0), 4096);
    }

    #[test]
    fn resolution_tiers() {
        assert_eq!(recommend_resolution(16 * GB, 10), (1920, 1080));
        assert_eq!(recommend_resolution(8 * GB, 4), (1600, 900));
        assert_eq!(recommend_resolution(4 * GB, 2), (1280, 720));
    }

    #[test]
    fn jvm_args_are_safe() {
        let args = recommend_jvm_args(4096);
        assert!(args.contains("-XX:+UseG1GC"));
        // рекомендации обязаны проходить валидатор безопасности
        assert!(crate::util::validate_jvm_args(&args).is_ok());
        assert!(!args.contains("-javaagent"));
    }

    #[test]
    fn full_recommendation_is_consistent() {
        let snap = SystemSnapshot {
            total_ram_bytes: 16 * GB,
            cpu_cores: 10,
            ..Default::default()
        };
        let r = recommend(&snap);
        assert_eq!(r.ram_mb, 8192);
        assert_eq!(r.width, 1920);
        assert!(r.vsync);
        assert!(!r.reason.is_empty());
    }
}
