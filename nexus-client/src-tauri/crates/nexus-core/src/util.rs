use crate::error::{NexusError, Result};
use sha1::{Digest, Sha1};
use std::path::Path;

/// SHA-1 файла в hex-нижнем регистре. Считается в блокирующем потоке — вызывать
/// через `tokio::task::spawn_blocking` при работе с большими файлами.
pub fn sha1_file(path: &Path) -> Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// SHA-1 строки/байтов.
pub fn sha1_hex(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

/// Человекочитаемый размер.
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["Б", "КБ", "МБ", "ГБ", "ТБ"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{:.1} {}", v, UNITS[i])
    }
}

/// Человекочитаемая скорость.
pub fn human_speed(bytes_per_sec: f64) -> String {
    format!("{}/с", human_bytes(bytes_per_sec.max(0.0) as u64))
}

/// Текущее время в миллисекундах UTC.
pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Проверяет, что строка похожа на корректный SHA-1 (40 hex-символов).
pub fn is_sha1(s: &str) -> bool {
    s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// Безопасная перезапись файла: пишем во временный `.part` и переименовываем.
pub async fn atomic_write(path: &Path, contents: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let tmp = path.with_extension(format!(
        "{}.part",
        path.extension().and_then(|e| e.to_str()).unwrap_or("tmp")
    ));
    tokio::fs::write(&tmp, contents).await?;
    tokio::fs::rename(&tmp, path).await?;
    Ok(())
}

/// Валидация адреса сервера Minecraft: `host`, `host:port`, IPv4/IPv6.
/// Ничего не резолвит — только структурная проверка.
pub fn validate_server_address(addr: &str) -> Result<String> {
    let a = addr.trim();
    if a.is_empty() || a.len() > 253 {
        return Err(NexusError::msg("пустой или слишком длинный адрес сервера"));
    }
    if a.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(NexusError::msg("адрес сервера содержит пробелы или управляющие символы"));
    }
    let (host, port) = match a.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h, Some(p)),
        _ => (a, None),
    };
    if let Some(p) = port {
        let n: u32 = p.parse().map_err(|_| NexusError::msg("некорректный порт"))?;
        if n == 0 || n > 65535 {
            return Err(NexusError::msg("порт вне диапазона 1..65535"));
        }
    }
    let valid_host = host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '[' | ']'));
    if !valid_host {
        return Err(NexusError::msg("некорректное имя хоста"));
    }
    Ok(a.to_string())
}

/// Валидация пользовательских JVM-аргументов.
///
/// Разрешены только «безопасные» флаги: нельзя передавать `-javaagent`,
/// `-agentlib`, `-Xbootclasspath`, `-cp/-classpath` и прочие, которые позволяют
/// подгрузить произвольный код в JVM до запуска игры.
pub fn validate_jvm_args(args: &str) -> Result<String> {
    const FORBIDDEN: [&str; 12] = [
        "-javaagent",
        "-agentlib",
        "-agentpath",
        "-xbootclasspath",
        "-cp",
        "-classpath",
        "-djava.security.manager",
        "-djava.system.class.loader",
        "-xrun",
        "--add-exports",
        "-djava.library.path",
        "-djava.endorsed.dirs",
    ];
    let trimmed = args.trim();
    if trimmed.len() > 4096 {
        return Err(NexusError::msg("слишком длинная строка JVM-аргументов"));
    }
    for token in trimmed.split_whitespace() {
        let low = token.to_ascii_lowercase();
        if low.contains('\n') || low.contains('\0') {
            return Err(NexusError::msg("JVM-аргументы содержат недопустимые символы"));
        }
        for bad in FORBIDDEN {
            if low.starts_with(bad) {
                return Err(NexusError::msg(format!(
                    "аргумент «{}» запрещён по соображениям безопасности",
                    token
                )));
            }
        }
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jvm_args_reject_dangerous() {
        assert!(validate_jvm_args("-Xmx4G -XX:+UseG1GC").is_ok());
        assert!(validate_jvm_args("-javaagent:/tmp/evil.jar").is_err());
        assert!(validate_jvm_args("-Xbootclasspath/p:/tmp/evil.jar").is_err());
        assert!(validate_jvm_args("-cp /tmp/x").is_err());
    }

    #[test]
    fn server_address_validation() {
        assert!(validate_server_address("play.hypixel.net").is_ok());
        assert!(validate_server_address("mc.example.com:25565").is_ok());
        assert!(validate_server_address("mc.example.com:99999").is_err());
        assert!(validate_server_address("bad host").is_err());
        assert!(validate_server_address("http://evil.com").is_err());
    }

    #[test]
    fn bytes_formatting() {
        assert_eq!(human_bytes(512), "512 Б");
        assert_eq!(human_bytes(1536), "1.5 КБ");
        assert_eq!(human_bytes(5 * 1024 * 1024), "5.0 МБ");
    }

    #[test]
    fn sha1_of_known_string() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}
