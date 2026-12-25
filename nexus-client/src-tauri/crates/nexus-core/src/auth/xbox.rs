//! Xbox Live → XSTS → Minecraft Services.
//!
//! Это официальная цепочка, которую использует и лаунчер Mojang:
//! MSA access token → XBL user token → XSTS token → Minecraft access token → профиль.
//! Наличие профиля/entitlements и есть проверка владения лицензией Java Edition.

use crate::auth::{Cape, MinecraftProfile, Session, Skin};
use crate::error::{NexusError, Result};
use serde::Deserialize;
use serde_json::json;

const XBL_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const MC_ENTITLEMENTS_URL: &str = "https://api.minecraftservices.com/entitlements/mcstore";

#[derive(Debug, Clone)]
pub struct XblToken {
    pub token: String,
    pub user_hash: String,
}

#[derive(Debug, Clone)]
pub struct XstsToken {
    pub token: String,
    pub user_hash: String,
    pub xuid: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XblResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: XblClaims,
}

#[derive(Debug, Deserialize)]
struct XblClaims {
    xui: Vec<XuiClaim>,
}

#[derive(Debug, Deserialize)]
struct XuiClaim {
    #[serde(default)]
    uhs: String,
    #[serde(default)]
    xid: Option<String>,
}

#[derive(Debug, Deserialize)]
struct McLoginResponse {
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct McProfileResponse {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<Skin>,
    #[serde(default)]
    capes: Vec<Cape>,
}

#[derive(Debug, Deserialize)]
struct XstsErrorBody {
    #[serde(default)]
    #[serde(rename = "XErr")]
    xerr: u64,
    #[serde(default)]
    #[serde(rename = "Message")]
    message: String,
}

/// Шаг 1: MSA token → Xbox Live user token.
pub async fn authenticate_xbl(client: &reqwest::Client, msa_token: &str) -> Result<XblToken> {
    let body = json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={msa_token}")
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });
    let (status, text) = crate::http::post_json_raw(client, XBL_URL, &body).await?;
    if !status.is_success() {
        return Err(NexusError::msg(format!(
            "Xbox Live отклонил MSA-токен (HTTP {status}): {}",
            crate::http::truncate(&text, 300)
        )));
    }
    let resp: XblResponse = serde_json::from_str(&text)?;
    let uhs = resp
        .display_claims
        .xui
        .first()
        .map(|c| c.uhs.clone())
        .unwrap_or_default();
    if resp.token.is_empty() || uhs.is_empty() {
        return Err(NexusError::msg("Xbox Live вернул неполный токен"));
    }
    Ok(XblToken {
        token: resp.token,
        user_hash: uhs,
    })
}

/// Человекочитаемое объяснение типовых ошибок XSTS.
pub fn xsts_error_hint(xerr: u64) -> String {
    match xerr {
        2148916227 => "аккаунт Microsoft заблокирован в Xbox Live".to_string(),
        2148916233 => {
            "у аккаунта Microsoft нет профиля Xbox. Создайте его на xbox.com, затем повторите вход"
                .to_string()
        }
        2148916235 => "Xbox Live недоступен в регионе аккаунта".to_string(),
        2148916236 | 2148916237 => {
            "требуется подтверждение совершеннолетия (взрослый аккаунт в семье)".to_string()
        }
        2148916238 => {
            "аккаунт несовершеннолетний и не добавлен в семью Microsoft — попросите организатора семьи добавить его"
                .to_string()
        }
        _ => format!("Xbox Live вернул ошибку {xerr}"),
    }
}

/// Шаг 2: XBL token → XSTS token для Minecraft Services.
pub async fn authorize_xsts(client: &reqwest::Client, xbl_token: &str) -> Result<XstsToken> {
    let body = json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl_token]
        },
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT"
    });
    let (status, text) = crate::http::post_json_raw(client, XSTS_URL, &body).await?;
    if !status.is_success() {
        if let Ok(err) = serde_json::from_str::<XstsErrorBody>(&text) {
            if err.xerr != 0 {
                return Err(NexusError::msg(format!(
                    "{}: {}",
                    xsts_error_hint(err.xerr),
                    err.message
                )));
            }
        }
        return Err(NexusError::msg(format!(
            "XSTS вернул HTTP {status}: {}",
            crate::http::truncate(&text, 300)
        )));
    }
    let resp: XblResponse = serde_json::from_str(&text)?;
    let claim = resp.display_claims.xui.first();
    let uhs = claim.map(|c| c.uhs.clone()).unwrap_or_default();
    let xuid = claim.and_then(|c| c.xid.clone());
    if resp.token.is_empty() || uhs.is_empty() {
        return Err(NexusError::msg("XSTS вернул неполный токен"));
    }
    Ok(XstsToken {
        token: resp.token,
        user_hash: uhs,
        xuid,
    })
}

/// Шаг 3: XSTS → Minecraft access token.
pub async fn login_with_xbox(
    client: &reqwest::Client,
    xsts: &XstsToken,
) -> Result<(String, u64)> {
    let identity = format!("XBL3.0 x={};{}", xsts.user_hash, xsts.token);
    let body = json!({ "identityToken": identity });
    let (status, text) = crate::http::post_json_raw(client, MC_LOGIN_URL, &body).await?;
    if !status.is_success() {
        return Err(NexusError::msg(format!(
            "Minecraft Services отклонил вход (HTTP {status}): {}",
            crate::http::truncate(&text, 300)
        )));
    }
    let resp: McLoginResponse = serde_json::from_str(&text)?;
    if resp.access_token.is_empty() {
        return Err(NexusError::msg("Minecraft Services вернул пустой токен"));
    }
    Ok((resp.access_token, resp.expires_in))
}

/// Шаг 4: получение профиля (здесь же проверяется наличие Java Edition).
pub async fn fetch_profile(client: &reqwest::Client, mc_token: &str) -> Result<MinecraftProfile> {
    let resp = client
        .get(MC_PROFILE_URL)
        .bearer_auth(mc_token)
        .send()
        .await?;
    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(NexusError::msg(
            "у аккаунта нет Minecraft Java Edition — профиль не найден. Убедитесь, что игра куплена на этот аккаунт Microsoft",
        ));
    }
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(NexusError::msg(
            "токен Minecraft отклонён (401) — выполните вход заново",
        ));
    }
    if !status.is_success() {
        let text = resp.text().await.unwrap_or_default();
        return Err(NexusError::msg(format!(
            "не удалось получить профиль Minecraft (HTTP {status}): {}",
            crate::http::truncate(&text, 300)
        )));
    }
    let p: McProfileResponse = resp.json().await?;
    Ok(MinecraftProfile {
        id: p.id,
        name: p.name,
        skins: p.skins,
        capes: p.capes,
    })
}

/// Проверка владения лицензией через entitlements (`product_minecraft`).
pub async fn check_entitlements(client: &reqwest::Client, mc_token: &str) -> Result<bool> {
    let resp = client
        .get(MC_ENTITLEMENTS_URL)
        .bearer_auth(mc_token)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Ok(false);
    }
    let value: serde_json::Value = resp.json().await?;
    let owned = value
        .get("items")
        .and_then(|i| i.as_array())
        .map(|items| {
            items.iter().any(|it| {
                it.get("name")
                    .and_then(|n| n.as_str())
                    .map(|n| n == "product_minecraft" || n == "game_minecraft")
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false);
    Ok(owned)
}

/// Полный вход: MSA-токен (+ refresh) → готовая сессия.
pub async fn full_login(
    client: &reqwest::Client,
    client_id: &str,
    msa_access_token: &str,
    refresh_token: &str,
    _msa_expires_in: u64,
) -> Result<Session> {
    let xbl = authenticate_xbl(client, msa_access_token).await?;
    let xsts = authorize_xsts(client, &xbl.token).await?;
    let (mc_token, mc_expires_in) = login_with_xbox(client, &xsts).await?;

    // Проверяем лицензию до запроса профиля, чтобы дать понятную ошибку.
    let owns = check_entitlements(client, &mc_token).await?;
    if !owns {
        // Не фатально: некоторые аккаунты отдают entitlements позже, профиль — источник истины.
        tracing::warn!("entitlements не подтвердили Java Edition, проверяем профиль");
    }
    let profile = fetch_profile(client, &mc_token).await?;

    Ok(Session {
        profile,
        access_token: mc_token,
        refresh_token: refresh_token.to_string(),
        expires_at: crate::util::now_ms() + (mc_expires_in as i64) * 1000,
        xuid: xsts.xuid,
        user_hash: Some(xsts.user_hash),
        client_id: Some(client_id.to_string()),
        obtained_at: crate::util::now_ms(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xsts_hints_are_human_readable() {
        assert!(xsts_error_hint(2148916233).contains("Xbox"));
        assert!(xsts_error_hint(2148916238).contains("семью"));
        assert!(xsts_error_hint(999).contains("999"));
    }

    #[test]
    fn rejects_empty_msa_token() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let client = crate::http::client().unwrap();
        // пустой токен не должен давать паники, только понятную ошибку
        let res = rt.block_on(authenticate_xbl(&client, ""));
        assert!(res.is_err());
    }
}
