use crate::error::Result;
use serde::de::DeserializeOwned;
use std::time::Duration;

/// Общий HTTP-клиент: пул соединений, HTTP/2, ограничение редиректов, таймауты.
pub fn client() -> Result<reqwest::Client> {
    let c = reqwest::Client::builder()
        .user_agent(crate::USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(120))
        .pool_max_idle_per_host(32)
        .pool_idle_timeout(Duration::from_secs(90))
        .tcp_keepalive(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::limited(8))
        .build()?;
    Ok(c)
}

/// GET + десериализация JSON с проверкой статуса.
pub async fn get_json<T: DeserializeOwned>(client: &reqwest::Client, url: &str) -> Result<T> {
    let resp = client.get(url).send().await?;
    let status = resp.status();
    if !status.is_success() {
        return Err(crate::NexusError::msg(format!(
            "HTTP {status} при запросе {url}"
        )));
    }
    Ok(resp.json::<T>().await?)
}

/// POST JSON + десериализация JSON.
pub async fn post_json<B: serde::Serialize, T: DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    body: &B,
) -> Result<(reqwest::StatusCode, Option<T>)> {
    let resp = client.post(url).json(body).send().await?;
    let status = resp.status();
    let text = resp.text().await?;
    if text.trim().is_empty() {
        return Ok((status, None));
    }
    match serde_json::from_str::<T>(&text) {
        Ok(v) => Ok((status, Some(v))),
        Err(e) => {
            if status.is_success() {
                Err(crate::NexusError::msg(format!(
                    "не удалось разобрать ответ {url}: {e}; тело: {}",
                    truncate(&text, 400)
                )))
            } else {
                Ok((status, None))
            }
        }
    }
}

/// Сырой POST с JSON-телом, возвращает статус и текст.
pub async fn post_json_raw<B: serde::Serialize>(
    client: &reqwest::Client,
    url: &str,
    body: &B,
) -> Result<(reqwest::StatusCode, String)> {
    let resp = client.post(url).json(body).send().await?;
    let status = resp.status();
    let text = resp.text().await?;
    Ok((status, text))
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max).collect();
        format!("{head}…")
    }
}
