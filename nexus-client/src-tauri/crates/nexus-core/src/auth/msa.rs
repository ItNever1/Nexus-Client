//! Microsoft OAuth 2.0 — device code flow для публичного клиента.
//!
//! Почему device code:
//! * не требует `client_secret` (публичный клиент, как и требует Microsoft для desktop);
//! * не требует поднимать локальный HTTP-сервер и слушать порт;
//! * пользователь подтверждает вход в браузере, лаунчер только опрашивает токен.
//!
//! Требуется **свой Azure app registration** (тип «Mobile and desktop applications»,
//! включён «Allow public client flows»). Client ID задаётся в настройках лаунчера —
//! см. `docs/MICROSOFT_OAUTH_SETUP.md`.

use crate::error::{NexusError, Result};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const DEVICE_CODE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
pub const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
/// `offline_access` нужен для refresh-токена, `XboxLive.signin` — для Xbox Live.
pub const SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default)]
    pub expires_in: u64,
    #[serde(default)]
    pub interval: u64,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MsaTokens {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: String,
    #[serde(default)]
    pub expires_in: u64,
    #[serde(default)]
    pub scope: String,
}

impl MsaTokens {
    pub fn expires_at(&self) -> i64 {
        crate::util::now_ms() + (self.expires_in as i64) * 1000
    }
}

#[derive(Debug, Deserialize)]
struct TokenErrorBody {
    #[serde(default)]
    error: String,
    #[serde(default)]
    error_description: String,
}

/// Запрашивает код устройства. Пользователю нужно открыть `verification_uri`
/// и ввести `user_code`.
pub async fn request_device_code(
    client: &reqwest::Client,
    client_id: &str,
) -> Result<DeviceCodeResponse> {
    if client_id.trim().is_empty() {
        return Err(NexusError::NotConfigured(
            "не задан Microsoft Client ID (Настройки → Аккаунт)".into(),
        ));
    }
    let body = serde_json::json!({
        "client_id": client_id,
        "scope": SCOPE,
    });
    let (status, text) = crate::http::post_json_raw(client, DEVICE_CODE_URL, &body).await?;
    if !status.is_success() {
        return Err(NexusError::msg(format!(
            "Microsoft отклонил запрос кода устройства (HTTP {status}): {}",
            crate::http::truncate(&text, 400)
        )));
    }
    let resp: DeviceCodeResponse = serde_json::from_str(&text)?;
    if resp.device_code.is_empty() || resp.user_code.is_empty() {
        return Err(NexusError::msg("Microsoft вернул неполный ответ device code"));
    }
    Ok(resp)
}

/// Опрашивает токен-эндпоинт до подтверждения пользователем, ошибки или истечения срока.
pub async fn poll_for_token(
    client: &reqwest::Client,
    client_id: &str,
    device_code: &str,
    interval_secs: u64,
    expires_in: u64,
) -> Result<MsaTokens> {
    let deadline = Instant::now() + Duration::from_secs(expires_in.max(60));
    let mut interval = Duration::from_secs(interval_secs.max(1));

    loop {
        if Instant::now() >= deadline {
            return Err(NexusError::msg(
                "время ожидания входа истекло — начните заново",
            ));
        }
        tokio::time::sleep(interval).await;

        let body = serde_json::json!({
            "client_id": client_id,
            "grant_type": "urn:ietf:params:oauth:grant-type:device_code",
            "device_code": device_code,
        });
        let (status, text) = crate::http::post_json_raw(client, TOKEN_URL, &body).await?;

        if status.is_success() {
            let tokens: MsaTokens = serde_json::from_str(&text)?;
            if tokens.access_token.is_empty() {
                return Err(NexusError::msg("Microsoft вернул пустой access token"));
            }
            return Ok(tokens);
        }

        let err: TokenErrorBody = serde_json::from_str(&text).unwrap_or(TokenErrorBody {
            error: String::new(),
            error_description: text.clone(),
        });
        match err.error.as_str() {
            "authorization_pending" => continue,
            "slow_down" => {
                interval += Duration::from_secs(5);
                continue;
            }
            "expired_token" => {
                return Err(NexusError::msg("код устройства истёк, начните вход заново"))
            }
            "authorization_declined" => {
                return Err(NexusError::msg("вход отклонён пользователем"))
            }
            "bad_verification_code" => {
                return Err(NexusError::msg("некорректный код устройства"))
            }
            _ => {
                return Err(NexusError::msg(format!(
                    "ошибка входа Microsoft: {} {}",
                    err.error,
                    crate::http::truncate(&err.error_description, 300)
                )))
            }
        }
    }
}

/// Обновляет MSA-токены по refresh-токену.
pub async fn refresh_tokens(
    client: &reqwest::Client,
    client_id: &str,
    refresh_token: &str,
) -> Result<MsaTokens> {
    let body = serde_json::json!({
        "client_id": client_id,
        "grant_type": "refresh_token",
        "refresh_token": refresh_token,
        "scope": SCOPE,
    });
    let (status, text) = crate::http::post_json_raw(client, TOKEN_URL, &body).await?;
    if !status.is_success() {
        return Err(NexusError::msg(format!(
            "не удалось обновить токен Microsoft (HTTP {status}): {}",
            crate::http::truncate(&text, 300)
        )));
    }
    let mut tokens: MsaTokens = serde_json::from_str(&text)?;
    // Microsoft иногда не возвращает новый refresh_token — сохраняем старый.
    if tokens.refresh_token.is_empty() {
        tokens.refresh_token = refresh_token.to_string();
    }
    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_client_id_is_not_configured() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let client = crate::http::client().unwrap();
        let err = rt
            .block_on(request_device_code(&client, "  "))
            .unwrap_err();
        assert_eq!(err.code(), "not_configured");
    }

    #[test]
    fn expires_at_in_future() {
        let t = MsaTokens {
            access_token: "a".into(),
            refresh_token: "r".into(),
            expires_in: 3600,
            scope: SCOPE.into(),
        };
        assert!(t.expires_at() > crate::util::now_ms());
    }

    #[test]
    fn scope_contains_required_values() {
        assert!(SCOPE.contains("XboxLive.signin"));
        assert!(SCOPE.contains("offline_access"));
    }
}
