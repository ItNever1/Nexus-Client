use crate::error::{CmdResult, CommandError};
use crate::state::AppState;
use nexus_core::auth::keychain::keys;
use nexus_core::auth::{msa, xbox, MinecraftProfile, Session};
use nexus_core::storage::{Account, AppSettings};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub account_id: String,
    pub name: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    pub expires_at: i64,
    pub expired: bool,
    pub keychain_backend: String,
}

impl SessionView {
    pub fn from_session(s: &Session, backend: String) -> Self {
        Self {
            account_id: s.profile.id.clone(),
            name: s.profile.name.clone(),
            uuid: s.profile.uuid_dashed(),
            skin_url: s.profile.skin_url(),
            expires_at: s.expires_at,
            expired: s.is_expired(),
            keychain_backend: backend,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeView {
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
    pub expires_in: u64,
}

fn client_id_of(settings: &AppSettings) -> CmdResult<String> {
    let id = settings.microsoft_client_id.trim().to_string();
    if id.is_empty() {
        return Err(CommandError::new(
            "not_configured",
            "Не задан Microsoft Client ID. Откройте Настройки → Аккаунт и укажите Client ID вашего Azure-приложения (инструкция: docs/MICROSOFT_OAUTH_SETUP.md)",
        ));
    }
    Ok(id)
}

#[tauri::command]
pub fn set_client_id(state: State<'_, AppState>, client_id: String) -> CmdResult<AppSettings> {
    let trimmed = client_id.trim();
    // Client ID — GUID; принимаем только это, чтобы не сохранить мусор.
    if !trimmed.is_empty() {
        let ok = trimmed.len() == 36
            && trimmed.chars().filter(|c| *c == '-').count() == 4
            && trimmed
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == '-');
        if !ok {
            return Err(CommandError::new(
                "invalid",
                "Client ID должен быть GUID в формате xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx",
            ));
        }
    }
    let mut settings = state.settings_snapshot();
    settings.microsoft_client_id = trimmed.to_string();
    settings.save(&state.db)?;
    if let Ok(mut guard) = state.settings.lock() {
        *guard = settings.clone();
    }
    Ok(settings)
}

/// Шаг 1: получаем код устройства и запускаем ожидание подтверждения.
#[tauri::command]
pub async fn begin_login(
    app: AppHandle,
    state: State<'_, AppState>,
) -> CmdResult<DeviceCodeView> {
    let client_id = client_id_of(&state.settings_snapshot())?;
    let device = msa::request_device_code(&state.http, &client_id).await?;

    if let Ok(mut guard) = state.pending_device_code.lock() {
        *guard = Some(device.device_code.clone());
    }
    let view = DeviceCodeView {
        user_code: device.user_code.clone(),
        verification_uri: device.verification_uri.clone(),
        message: device.message.clone(),
        expires_in: device.expires_in,
    };
    let _ = app.emit("auth:device", &view);

    let token = state.begin_operation("login");
    let app_handle = app.clone();
    let device_code = device.device_code.clone();
    let interval = device.interval;
    let expires_in = device.expires_in;

    tauri::async_runtime::spawn(async move {
        let state = app_handle.state::<AppState>();
        let result = async {
            let tokens = tokio::select! {
                r = msa::poll_for_token(&state.http, &client_id, &device_code, interval, expires_in) => r?,
                _ = token.cancelled() => return Err(nexus_core::NexusError::Cancelled),
            };
            let session = xbox::full_login(
                &state.http,
                &client_id,
                &tokens.access_token,
                &tokens.refresh_token,
                tokens.expires_in,
            )
            .await?;
            persist_session(&state, &session, &client_id)
        }
        .await;

        state.finish_operation("login");
        if let Ok(mut guard) = state.pending_device_code.lock() {
            *guard = None;
        }
        match result {
            Ok(view) => {
                let _ = app_handle.emit("auth:success", view);
            }
            Err(nexus_core::NexusError::Cancelled) => {
                let _ = app_handle.emit("auth:cancelled", ());
            }
            Err(e) => {
                let _ = app_handle.emit(
                    "auth:error",
                    serde_json::json!({ "code": e.code(), "message": e.to_string() }),
                );
            }
        }
    });

    Ok(view)
}

/// Сохраняет сессию: профиль в SQLite, refresh-токен — в Keychain.
fn persist_session(
    state: &AppState,
    session: &Session,
    _client_id: &str,
) -> Result<SessionView, nexus_core::NexusError> {
    state.store_session(session.clone());
    state
        .persist_refresh_token(&session.profile.id, &session.refresh_token)
        .map_err(|e| nexus_core::NexusError::msg(e.message))?;

    let account = Account {
        id: session.profile.id.clone(),
        username: session.profile.name.clone(),
        uuid: session.profile.uuid_dashed(),
        skin_url: session.profile.skin_url(),
        added_at: session.obtained_at,
        last_used_at: Some(nexus_core::util::now_ms()),
        active: true,
    };
    state
        .db
        .upsert_account(&account)
        .map_err(|e| nexus_core::NexusError::msg(e.to_string()))?;
    state
        .db
        .set_active_account(&session.profile.id)
        .map_err(|e| nexus_core::NexusError::msg(e.to_string()))?;

    Ok(SessionView::from_session(
        session,
        format!("{:?}", state.keychain.backend()).to_lowercase(),
    ))
}

#[tauri::command]
pub fn cancel_login(state: State<'_, AppState>) -> CmdResult<bool> {
    Ok(state.cancel_operation("login"))
}

/// Обновление сессии по refresh-токену из Keychain.
pub async fn refresh_session_internal(state: &AppState) -> CmdResult<Session> {
    let account = state
        .db
        .active_account()?
        .ok_or_else(|| CommandError::new("not_configured", "Аккаунт не выбран — выполните вход"))?;

    if let Some(session) = state.session_for(&account.id) {
        if !session.is_expired() {
            return Ok(session);
        }
    }

    let settings = state.settings_snapshot();
    let client_id = client_id_of(&settings)?;
    let refresh = state.load_refresh_token(&account.id).ok_or_else(|| {
        CommandError::new(
            "not_configured",
            "Нет сохранённого токена для этого аккаунта — выполните вход заново",
        )
    })?;

    let tokens = msa::refresh_tokens(&state.http, &client_id, &refresh).await?;
    let session = xbox::full_login(
        &state.http,
        &client_id,
        &tokens.access_token,
        &tokens.refresh_token,
        tokens.expires_in,
    )
    .await?;
    state.persist_refresh_token(&account.id, &session.refresh_token)?;
    state.store_session(session.clone());
    Ok(session)
}

#[tauri::command]
pub async fn refresh_session(
    state: State<'_, AppState>,
) -> CmdResult<Option<SessionView>> {
    let session = refresh_session_internal(&state).await?;
    Ok(Some(SessionView::from_session(
        &session,
        format!("{:?}", state.keychain.backend()).to_lowercase(),
    )))
}

/// Текущая сессия: из памяти, при необходимости — через Keychain.
#[tauri::command]
pub async fn current_session(state: State<'_, AppState>) -> CmdResult<Option<SessionView>> {
    let Some(account) = state.db.active_account()? else {
        return Ok(None);
    };
    if let Some(session) = state.session_for(&account.id) {
        return Ok(Some(SessionView::from_session(
            &session,
            format!("{:?}", state.keychain.backend()).to_lowercase(),
        )));
    }
    // Пробуем поднять сессию из Keychain без участия пользователя.
    match refresh_session_internal(&state).await {
        Ok(session) => Ok(Some(SessionView::from_session(
            &session,
            format!("{:?}", state.keychain.backend()).to_lowercase(),
        ))),
        Err(e) if e.code == "not_configured" => Ok(None),
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub fn logout(state: State<'_, AppState>) -> CmdResult<()> {
    if let Some(account) = state.db.active_account()? {
        state.forget_refresh_token(&account.id);
        state.drop_session(&account.id);
        state.db.remove_account(&account.id)?;
    }
    Ok(())
}

#[tauri::command]
pub fn list_accounts(state: State<'_, AppState>) -> CmdResult<Vec<Account>> {
    Ok(state.db.accounts()?)
}

#[tauri::command]
pub fn set_active_account(state: State<'_, AppState>, account_id: String) -> CmdResult<()> {
    state.db.set_active_account(&account_id)?;
    Ok(())
}

#[tauri::command]
pub fn remove_account(state: State<'_, AppState>, account_id: String) -> CmdResult<()> {
    state.forget_refresh_token(&account_id);
    state.drop_session(&account_id);
    state.db.remove_account(&account_id)?;
    Ok(())
}

/// Профиль текущего пользователя Minecraft (для дашборда).
#[tauri::command]
pub async fn minecraft_profile(
    state: State<'_, AppState>,
) -> CmdResult<Option<MinecraftProfile>> {
    Ok(state
        .db
        .active_account()?
        .and_then(|a| state.session_for(&a.id))
        .map(|s| s.profile))
}

/// Сохранён ли уже refresh-токен для аккаунта (проверка Keychain).
#[tauri::command]
pub fn has_stored_token(state: State<'_, AppState>, account_id: String) -> CmdResult<bool> {
    Ok(state
        .keychain
        .get(&keys::refresh_token(&account_id))?
        .is_some())
}
