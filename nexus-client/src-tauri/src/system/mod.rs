//! Платформенные интеграции macOS.
//!
//! Здесь собраны вещи, которые специфичны для системы: определение версии macOS,
//! Apple Silicon, доступ к системным утилитам. Всё — через публичные механизмы
//! (`sw_vers`, `open`, `osascript`), без приватных фреймворков.

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os: String,
    pub os_version: String,
    pub arch: String,
    pub apple_silicon: bool,
    pub family: String,
}

pub fn platform_info() -> PlatformInfo {
    PlatformInfo {
        os: std::env::consts::OS.to_string(),
        os_version: macos_version(),
        arch: std::env::consts::ARCH.to_string(),
        apple_silicon: cfg!(all(target_os = "macos", target_arch = "aarch64")),
        family: std::env::consts::FAMILY.to_string(),
    }
}

/// `sw_vers -productVersion` → например `14.4.1`. На не-macOS возвращает пустую строку.
pub fn macos_version() -> String {
    if !cfg!(target_os = "macos") {
        return String::new();
    }
    std::process::Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

/// Проверяет, что бинарник `java` действительно исполняемый файл (а не заглушка).
pub fn is_executable_file(path: &std::path::Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// Просит Finder показать файл/папку.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn reveal(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let mut cmd = std::process::Command::new("open");
        if path.is_file() {
            cmd.arg("-R");
        }
        cmd.arg(path);
        cmd.spawn().map(|_| ())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = path;
        Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "только macOS",
        ))
    }
}
