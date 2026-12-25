use crate::error::{CmdResult, CommandError};
use crate::state::AppState;
use nexus_core::storage::{AppSettings, LaunchRecord, ServerEntry};
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

// ---------------------------------------------------------------------------
// Настройки
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> CmdResult<AppSettings> {
    Ok(state.settings_snapshot())
}

#[tauri::command]
pub fn save_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
) -> CmdResult<AppSettings> {
    let sanitized = settings.sanitized();
    sanitized.save(&state.db)?;
    if let Ok(mut guard) = state.settings.lock() {
        *guard = sanitized.clone();
    }
    Ok(sanitized)
}

// ---------------------------------------------------------------------------
// Серверы
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn list_servers(state: State<'_, AppState>) -> CmdResult<Vec<ServerEntry>> {
    Ok(state.db.servers()?)
}

#[tauri::command]
pub fn save_server(
    state: State<'_, AppState>,
    name: String,
    address: String,
    instance_id: Option<String>,
) -> CmdResult<i64> {
    Ok(state
        .db
        .upsert_server(&name, &address, instance_id.as_deref())?)
}

#[tauri::command]
pub fn toggle_server_favorite(state: State<'_, AppState>, id: i64) -> CmdResult<bool> {
    Ok(state.db.toggle_server_favorite(id)?)
}

#[tauri::command]
pub fn delete_server(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    Ok(state.db.delete_server(id)?)
}

#[tauri::command]
pub fn touch_server(state: State<'_, AppState>, id: i64) -> CmdResult<()> {
    Ok(state.db.touch_server(id)?)
}

// ---------------------------------------------------------------------------
// История и статистика
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub total_play_ms: i64,
    pub launch_count: i64,
    pub last_7_days_ms: i64,
    pub favorite_version: Option<String>,
    pub per_day: Vec<DayStat>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayStat {
    pub day: String,
    pub play_ms: i64,
    pub launches: i64,
}

#[tauri::command]
pub fn history(state: State<'_, AppState>, limit: Option<usize>) -> CmdResult<Vec<LaunchRecord>> {
    Ok(state.db.history(limit.unwrap_or(50).min(500))?)
}

#[tauri::command]
pub fn stats(state: State<'_, AppState>) -> CmdResult<Stats> {
    let history = state.db.history(500)?;
    let now = chrono::Local::now();
    let mut per_day: Vec<DayStat> = Vec::new();
    for offset in (0..7).rev() {
        let day = (now - chrono::Duration::days(offset)).format("%Y-%m-%d").to_string();
        let records: Vec<&LaunchRecord> = history
            .iter()
            .filter(|h| {
                chrono::DateTime::from_timestamp_millis(h.started_at)
                    .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string() == day)
                    .unwrap_or(false)
            })
            .collect();
        per_day.push(DayStat {
            day,
            play_ms: records.iter().map(|r| r.duration_ms).sum(),
            launches: records.len() as i64,
        });
    }

    let mut counts: std::collections::HashMap<&str, i64> = std::collections::HashMap::new();
    for h in &history {
        *counts.entry(h.version_id.as_str()).or_default() += 1;
    }
    let favorite_version = counts
        .into_iter()
        .max_by_key(|(_, c)| *c)
        .map(|(v, _)| v.to_string());

    Ok(Stats {
        total_play_ms: state.db.total_playtime_ms()?,
        launch_count: state.db.launch_count()?,
        last_7_days_ms: per_day.iter().map(|d| d.play_ms).sum(),
        favorite_version,
        per_day,
    })
}

// ---------------------------------------------------------------------------
// Скриншоты
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screenshot {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified_ms: i64,
}

#[tauri::command]
pub fn list_screenshots(
    state: State<'_, AppState>,
    instance_id: Option<String>,
) -> CmdResult<Vec<Screenshot>> {
    let dirs: Vec<PathBuf> = match instance_id {
        Some(id) => {
            let instance = state
                .db
                .instance(&id)?
                .ok_or_else(|| CommandError::new("not_found", "Профиль не найден"))?;
            vec![PathBuf::from(instance.game_dir).join("screenshots")]
        }
        None => state
            .db
            .instances()
            .unwrap_or_default()
            .into_iter()
            .map(|i| PathBuf::from(i.game_dir).join("screenshots"))
            .collect(),
    };

    let mut out: Vec<Screenshot> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg") {
                continue;
            }
            let meta = entry.metadata().ok();
            out.push(Screenshot {
                path: path.display().to_string(),
                name: entry.file_name().to_string_lossy().to_string(),
                size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                modified_ms: meta
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0),
            });
        }
    }
    out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms));
    Ok(out)
}

// ---------------------------------------------------------------------------
// Логи
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFile {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub modified_ms: i64,
}

#[tauri::command]
pub fn list_logs(state: State<'_, AppState>) -> CmdResult<Vec<LogFile>> {
    let dir = state.paths.logs();
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() || path.extension().and_then(|e| e.to_str()) != Some("log") {
                continue;
            }
            let meta = entry.metadata().ok();
            out.push(LogFile {
                path: path.display().to_string(),
                name: entry.file_name().to_string_lossy().to_string(),
                size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                modified_ms: meta
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as i64)
                    .unwrap_or(0),
            });
        }
    }
    out.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms));
    Ok(out)
}

/// Читает хвост лога (последние N строк) — для встроенного просмотрщика.
#[tauri::command]
pub fn read_log(path: String, lines: Option<usize>) -> CmdResult<String> {
    let p = PathBuf::from(&path);
    let logs_dir = nexus_core::paths::GamePaths::default_paths().logs();
    // Читаем только файлы внутри каталога логов — защита от чтения чужих файлов.
    if !nexus_core::paths::is_inside(&logs_dir, &p) {
        return Err(CommandError::new(
            "unsafe_path",
            "Можно открывать только логи лаунчера",
        ));
    }
    let content = std::fs::read_to_string(&p)?;
    let take = lines.unwrap_or(400).min(5000);
    let tail: Vec<&str> = content.lines().rev().take(take).collect();
    Ok(tail.into_iter().rev().collect::<Vec<_>>().join("\n"))
}

// ---------------------------------------------------------------------------
// Новости (официальный RSS Mojang)
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    pub title: String,
    pub link: String,
    pub date: Option<String>,
    pub summary: String,
    pub category: String,
}

#[tauri::command]
pub async fn fetch_news(state: State<'_, AppState>) -> CmdResult<Vec<NewsItem>> {
    let url = "https://www.minecraft.net/en-us/feeds/community-content/rss";
    let xml = match nexus_core::downloader::fetch_bytes(&state.http, url, 2 * 1024 * 1024).await {
        Ok(bytes) => String::from_utf8_lossy(&bytes).to_string(),
        Err(_) => return Ok(Vec::new()),
    };
    Ok(parse_rss(&xml, 8))
}

/// Простейший RSS-парсер (без XML-зависимостей) — только нужные поля.
pub fn parse_rss(xml: &str, limit: usize) -> Vec<NewsItem> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<item>") {
        let after = &rest[start + "<item>".len()..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let item = &after[..end];
        let title = extract_tag(item, "title");
        let link = extract_tag(item, "link");
        let date = extract_tag(item, "pubDate");
        let summary = extract_tag(item, "description");
        let category = extract_tag(item, "category");
        if !title.is_empty() {
            out.push(NewsItem {
                title: decode_entities(&title),
                link,
                date: Some(date).filter(|d| !d.is_empty()),
                summary: strip_html(&decode_entities(&summary)),
                category: if category.is_empty() {
                    "Minecraft".to_string()
                } else {
                    decode_entities(&category)
                },
            });
        }
        if out.len() >= limit {
            break;
        }
        rest = &after[end + "</item>".len()..];
    }
    out
}

fn extract_tag(xml: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    if let Some(s) = xml.find(&open) {
        let after = &xml[s + open.len()..];
        if let Some(e) = after.find(&close) {
            return after[..e].trim().to_string();
        }
    }
    // вариант с CDATA
    let open_c = format!("<{tag}><![CDATA[");
    if let Some(s) = xml.find(&open_c) {
        let after = &xml[s + open_c.len()..];
        if let Some(e) = after.find("]]>") {
            return after[..e].trim().to_string();
        }
    }
    String::new()
}

fn strip_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rss_items() {
        let xml = r#"<rss><channel>
            <item><title>Snapshot 25w03a &amp; more</title><link>https://mc.net/a</link>
            <pubDate>Tue, 21 Jan 2025</pubDate><description>&lt;p&gt;Hello &lt;b&gt;world&lt;/b&gt;&lt;/p&gt;</description>
            <category>News</category></item>
            <item><title>Second</title><link>https://mc.net/b</link></item>
        </channel></rss>"#;
        let items = parse_rss(xml, 8);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Snapshot 25w03a & more");
        assert_eq!(items[0].link, "https://mc.net/a");
        assert_eq!(items[0].summary, "Hello world");
        assert_eq!(items[0].category, "News");
        assert_eq!(items[1].title, "Second");
    }

    #[test]
    fn empty_rss_is_safe() {
        assert!(parse_rss("", 5).is_empty());
        assert!(parse_rss("<rss></rss>", 5).is_empty());
    }
}
