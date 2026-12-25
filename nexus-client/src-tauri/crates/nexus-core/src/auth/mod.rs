//! Авторизация Microsoft → Xbox Live → Minecraft Services.
//!
//! Используется **только официальный** OAuth 2.0 (device code flow, публичный клиент,
//! без client secret) и официальные эндпоинты Microsoft/Xbox/Mojang. Никакой
//! офлайн-авторизации, пиратских серверов или чужих токенов.
//!
//! Токены хранятся в macOS Keychain (см. [`keychain`]), access-токен Minecraft
//! живёт ~24 часа и обновляется через refresh-токен.

pub mod keychain;
pub mod msa;
pub mod xbox;

use serde::{Deserialize, Serialize};

/// Профиль Minecraft Java Edition.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MinecraftProfile {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub skins: Vec<Skin>,
    #[serde(default)]
    pub capes: Vec<Cape>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Skin {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub variant: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cape {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub alias: String,
}

impl MinecraftProfile {
    /// URL скина для отображения (без внешних зависимостей, напрямую из Mojang).
    pub fn skin_url(&self) -> Option<String> {
        self.skins
            .iter()
            .find(|s| s.state == "ACTIVE")
            .or_else(|| self.skins.first())
            .map(|s| s.url.clone())
            .filter(|u| !u.is_empty())
    }

    /// UUID с дефисами (формат, который ждёт игра).
    pub fn uuid_dashed(&self) -> String {
        let raw: String = self.id.chars().filter(|c| *c != '-').collect();
        if raw.len() != 32 {
            return self.id.clone();
        }
        format!(
            "{}-{}-{}-{}-{}",
            &raw[0..8],
            &raw[8..12],
            &raw[12..16],
            &raw[16..20],
            &raw[20..32]
        )
    }
}

/// Полная сессия: то, что нужно для запуска игры и для отображения в UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub profile: MinecraftProfile,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: i64,
    #[serde(default)]
    pub xuid: Option<String>,
    #[serde(default)]
    pub user_hash: Option<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub obtained_at: i64,
}

impl Session {
    /// Истёк ли access-токен (с запасом 60 секунд).
    pub fn is_expired(&self) -> bool {
        crate::util::now_ms() >= self.expires_at - 60_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str) -> MinecraftProfile {
        MinecraftProfile {
            id: id.to_string(),
            name: "Steve".into(),
            skins: vec![],
            capes: vec![],
        }
    }

    #[test]
    fn uuid_dashed_formatting() {
        let p = profile("069a79f444e94726a5befca90e38aaf5");
        assert_eq!(p.uuid_dashed(), "069a79f4-44e9-4726-a5be-fca90e38aaf5");
        let already = profile("069a79f4-44e9-4726-a5be-fca90e38aaf5");
        assert_eq!(already.uuid_dashed(), "069a79f4-44e9-4726-a5be-fca90e38aaf5");
        assert_eq!(profile("short").uuid_dashed(), "short");
    }

    #[test]
    fn active_skin_preferred() {
        let mut p = profile("x");
        p.skins = vec![
            Skin {
                id: "1".into(),
                state: "INACTIVE".into(),
                url: "http://old".into(),
                variant: "CLASSIC".into(),
            },
            Skin {
                id: "2".into(),
                state: "ACTIVE".into(),
                url: "http://new".into(),
                variant: "SLIM".into(),
            },
        ];
        assert_eq!(p.skin_url().as_deref(), Some("http://new"));
        p.skins.clear();
        assert!(p.skin_url().is_none());
    }

    #[test]
    fn session_expiry() {
        let mut s = Session {
            profile: profile("x"),
            access_token: "a".into(),
            refresh_token: "r".into(),
            expires_at: crate::util::now_ms() + 3600_000,
            xuid: None,
            user_hash: None,
            client_id: None,
            obtained_at: 0,
        };
        assert!(!s.is_expired());
        s.expires_at = crate::util::now_ms() - 1000;
        assert!(s.is_expired());
    }
}
