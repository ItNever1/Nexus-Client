//! Мониторинг ресурсов.
//!
//! Реализовано на **публичных** API ОС:
//! * `ps` — список процессов, их CPU/RSS (работает и на macOS, и на Linux);
//! * `sysctl hw.memsize` / `vm_stat` — физическая память на macOS;
//! * `sysctl -n machdep.cpu.brand_string` — модель процессора.
//!
//! Температура **не читается**: на macOS она доступна только через приватный SMC/IOKit
//! (нужны entitlements и приватные фреймворки). Мы сознательно не используем приватные
//! API — поэтому поле `temperature_c` всегда `None` с пояснением в `notes`.

use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    pub ppid: u32,
    pub cpu_percent: f32,
    pub rss_bytes: u64,
    pub elapsed_secs: u64,
    pub command: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub total_ram_bytes: u64,
    pub used_ram_bytes: u64,
    pub free_ram_bytes: u64,
    pub cpu_model: String,
    pub cpu_cores: usize,
    pub load_average_1m: f64,
    /// Всегда `None` на macOS без приватных API — см. `notes`.
    pub temperature_c: Option<f32>,
    pub notes: Vec<String>,
    pub timestamp_ms: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameProcessStats {
    pub running: bool,
    pub pid: Option<u32>,
    pub cpu_percent: f32,
    pub rss_bytes: u64,
    pub elapsed_secs: u64,
    /// Дочерние процессы (например, потоки/хелперы Java).
    pub children: usize,
}

fn run(cmd: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(cmd).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Снимок состояния системы.
pub fn snapshot() -> SystemSnapshot {
    let total_ram_bytes = total_memory_bytes();
    let used_ram_bytes = used_memory_bytes(total_ram_bytes);
    let (cpu_model, cpu_cores) = cpu_info();
    let mut notes = Vec::new();

    if cfg!(target_os = "macos") {
        notes.push(
            "Температура CPU не читается: на macOS для этого нужен приватный SMC/IOKit API, который лаунчер не использует."
                .to_string(),
        );
    }

    SystemSnapshot {
        total_ram_bytes,
        used_ram_bytes,
        free_ram_bytes: total_ram_bytes.saturating_sub(used_ram_bytes),
        cpu_model,
        cpu_cores,
        load_average_1m: load_average(),
        temperature_c: None,
        notes,
        timestamp_ms: crate::util::now_ms(),
    }
}

fn total_memory_bytes() -> u64 {
    if let Some(out) = run("sysctl", &["-n", "hw.memsize"]) {
        if let Ok(v) = out.trim().parse::<u64>() {
            return v;
        }
    }
    // Linux fallback (для тестов/CI)
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                let kb: u64 = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                return kb * 1024;
            }
        }
    }
    0
}

fn used_memory_bytes(total: u64) -> u64 {
    // macOS: vm_stat даёт страницы; page size узнаём из первой строки.
    if let Some(out) = run("vm_stat", &[]) {
        let mut page_size: u64 = 4096;
        let mut active = 0u64;
        let mut wired = 0u64;
        let mut compressed = 0u64;
        for (i, line) in out.lines().enumerate() {
            if i == 0 {
                if let Some(p) = line.split("page size of").nth(1) {
                    if let Some(num) = p.split_whitespace().next() {
                        page_size = num.parse().unwrap_or(4096);
                    }
                }
                continue;
            }
            let Some((key, value)) = line.split_once(':') else {
                continue;
            };
            let v: u64 = value
                .trim()
                .trim_end_matches('.')
                .parse()
                .unwrap_or(0);
            match key.trim() {
                "Pages active" => active = v,
                "Pages wired down" => wired = v,
                "Pages occupied by compressor" => compressed = v,
                _ => {}
            }
        }
        let used = (active + wired + compressed) * page_size;
        if used > 0 {
            return used.min(total.max(used));
        }
    }
    // Linux fallback
    if let Ok(meminfo) = std::fs::read_to_string("/proc/meminfo") {
        let mut avail = 0u64;
        for line in meminfo.lines() {
            if let Some(rest) = line.strip_prefix("MemAvailable:") {
                avail = rest
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0)
                    * 1024;
            }
        }
        if avail > 0 && total > 0 {
            return total.saturating_sub(avail);
        }
    }
    0
}

fn cpu_info() -> (String, usize) {
    let model = run("sysctl", &["-n", "machdep.cpu.brand_string"])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            run("sysctl", &["-n", "hw.model"])
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| std::env::consts::ARCH.to_string());
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    (model, cores)
}

fn load_average() -> f64 {
    let mut avg = [0f64; 3];
    // libc::getloadavg без зависимости: читаем через `uptime`-подобный sysctl
    if let Some(out) = run("sysctl", &["-n", "vm.loadavg"]) {
        let cleaned = out
            .replace(['{', '}'], "")
            .split_whitespace()
            .filter_map(|t| t.parse::<f64>().ok())
            .collect::<Vec<_>>();
        if let Some(v) = cleaned.first() {
            avg[0] = *v;
        }
    }
    avg[0]
}

/// Парсит вывод `ps -axo pid=,ppid=,%cpu=,rss=,etime=,command=`.
pub fn parse_ps_output(text: &str) -> Vec<ProcessInfo> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(pid), Some(ppid), Some(cpu), Some(rss), Some(etime)) = (
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
            parts.next(),
        ) else {
            continue;
        };
        let command = parts.collect::<Vec<_>>().join(" ");
        out.push(ProcessInfo {
            pid: pid.parse().unwrap_or(0),
            ppid: ppid.parse().unwrap_or(0),
            cpu_percent: cpu.parse().unwrap_or(0.0),
            rss_bytes: rss.parse::<u64>().unwrap_or(0) * 1024,
            elapsed_secs: parse_etime(etime),
            command,
        });
    }
    out
}

/// `[[dd-]hh:]mm:ss` → секунды.
pub fn parse_etime(s: &str) -> u64 {
    let mut days = 0u64;
    let mut rest = s;
    if let Some((d, r)) = s.split_once('-') {
        days = d.parse().unwrap_or(0);
        rest = r;
    }
    let nums: Vec<u64> = rest
        .split(':')
        .filter_map(|p| p.parse::<u64>().ok())
        .collect();
    let secs = match nums.len() {
        3 => nums[0] * 3600 + nums[1] * 60 + nums[2],
        2 => nums[0] * 60 + nums[1],
        1 => nums[0],
        _ => 0,
    };
    days * 86400 + secs
}

/// Все процессы системы (только там, где это разрешено ОС).
pub fn list_processes() -> Vec<ProcessInfo> {
    match run("ps", &["-axo", "pid=,ppid=,%cpu=,rss=,etime=,command="]) {
        Some(text) => parse_ps_output(&text),
        None => Vec::new(),
    }
}

/// Статистика конкретного игрового процесса по PID.
pub fn game_process_stats(pid: u32) -> GameProcessStats {
    let procs = list_processes();
    let Some(main) = procs.iter().find(|p| p.pid == pid) else {
        return GameProcessStats {
            running: false,
            pid: Some(pid),
            ..Default::default()
        };
    };
    let children = procs.iter().filter(|p| p.ppid == pid).count();
    GameProcessStats {
        running: true,
        pid: Some(pid),
        cpu_percent: main.cpu_percent,
        rss_bytes: main.rss_bytes,
        elapsed_secs: main.elapsed_secs,
        children,
    }
}

/// Проверяет, что процесс жив.
pub fn is_process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(unix)]
    {
        // kill -0 не требует прав и не влияет на процесс
        Command::new("kill")
            .args(["-0", &pid.to_string()])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        false
    }
}

/// Суммарная нагрузка CPU в процентах (по всем процессам).
pub fn total_cpu_percent() -> f32 {
    let procs = list_processes();
    let sum: f32 = procs.iter().map(|p| p.cpu_percent).sum();
    sum.min(100.0 * std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ps_lines() {
        let text = "  123   1  2.5 51200 01:23:45 /usr/bin/java -Xmx4G -jar client.jar\n  124 123  0.0  1024 00:05 /usr/bin/helper\n";
        let procs = parse_ps_output(text);
        assert_eq!(procs.len(), 2);
        assert_eq!(procs[0].pid, 123);
        assert_eq!(procs[0].ppid, 1);
        assert!((procs[0].cpu_percent - 2.5).abs() < 1e-6);
        assert_eq!(procs[0].rss_bytes, 51200 * 1024);
        assert_eq!(procs[0].elapsed_secs, 3600 + 23 * 60 + 45);
        assert!(procs[0].command.contains("-Xmx4G"));
        assert_eq!(procs[1].elapsed_secs, 5);
    }

    #[test]
    fn parses_etime_variants() {
        assert_eq!(parse_etime("05:00"), 300);
        assert_eq!(parse_etime("01:00:00"), 3600);
        assert_eq!(parse_etime("2-01:00:00"), 2 * 86400 + 3600);
        assert_eq!(parse_etime("garbage"), 0);
    }

    #[test]
    fn snapshot_has_sane_values() {
        let s = snapshot();
        assert!(s.cpu_cores >= 1);
        assert!(s.timestamp_ms > 0);
        assert_eq!(s.temperature_c, None);
        if cfg!(target_os = "linux") || cfg!(target_os = "macos") {
            assert!(s.total_ram_bytes > 0, "должны уметь читать объём памяти");
        }
    }

    #[test]
    fn current_process_is_listed() {
        let pid = std::process::id();
        let procs = list_processes();
        if procs.is_empty() {
            return; // среда без ps
        }
        assert!(procs.iter().any(|p| p.pid == pid));
        assert!(is_process_alive(pid));
    }
}
