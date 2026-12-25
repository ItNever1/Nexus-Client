//! Безопасное хранение секретов.
//!
//! На macOS используется **системный Keychain** через `keyring` с нативным
//! Apple Security.framework backend — пароли и токены никогда не пишутся на диск
//! в открытом виде и не попадают в argv процессов.
//!
//! На других платформах (нужно только для разработки/тестов) действует
//! процесс-локальный fallback в памяти, который явно помечается в [`KeychainStore::backend`].

use crate::error::{NexusError, Result};
use serde::{Deserialize, Serialize};

/// Сервис по умолчанию — так записи видно в Keychain Access.
pub const DEFAULT_SERVICE: &str = "NexusClient";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum KeychainBackend {
    /// Нативный macOS Keychain.
    Keychain,
    /// Только для разработки: память процесса (не переживает перезапуск).
    Memory,
}

#[derive(Debug, Clone)]
pub struct KeychainStore {
    service: String,
}

impl Default for KeychainStore {
    fn default() -> Self {
        Self::new(DEFAULT_SERVICE)
    }
}

impl KeychainStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    pub fn backend(&self) -> KeychainBackend {
        imp::backend()
    }

    pub fn service(&self) -> &str {
        &self.service
    }

    /// Сохраняет секрет (перезаписывает существующий).
    pub fn set(&self, account: &str, secret: &str) -> Result<()> {
        validate_account(account)?;
        imp::set(&self.service, account, secret)
    }

    /// Читает секрет. `Ok(None)` — записи нет.
    pub fn get(&self, account: &str) -> Result<Option<String>> {
        validate_account(account)?;
        imp::get(&self.service, account)
    }

    /// Удаляет секрет (не ошибка, если записи не было).
    pub fn delete(&self, account: &str) -> Result<()> {
        validate_account(account)?;
        imp::delete(&self.service, account)
    }

    pub fn exists(&self, account: &str) -> bool {
        matches!(self.get(account), Ok(Some(_)))
    }
}

fn validate_account(account: &str) -> Result<()> {
    if account.trim().is_empty() {
        return Err(NexusError::msg("пустой ключ для Keychain"));
    }
    if account.len() > 200 || account.chars().any(|c| c.is_control()) {
        return Err(NexusError::msg("некорректный ключ для Keychain"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// macOS: нативный Keychain
// ---------------------------------------------------------------------------
#[cfg(target_os = "macos")]
mod imp {
    use super::*;

    pub fn backend() -> KeychainBackend {
        KeychainBackend::Keychain
    }

    fn entry(service: &str, account: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(service, account)
            .map_err(|e| NexusError::msg(format!("Keychain недоступен: {e}")))
    }

    pub fn set(service: &str, account: &str, secret: &str) -> Result<()> {
        entry(service, account)?
            .set_password(secret)
            .map_err(|e| NexusError::msg(format!("не удалось сохранить секрет в Keychain: {e}")))
    }

    pub fn get(service: &str, account: &str) -> Result<Option<String>> {
        match entry(service, account)?.get_password() {
            Ok(v) => Ok(Some(v)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(NexusError::msg(format!(
                "не удалось прочитать секрет из Keychain: {e}"
            ))),
        }
    }

    pub fn delete(service: &str, account: &str) -> Result<()> {
        match entry(service, account)?.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(NexusError::msg(format!(
                "не удалось удалить секрет из Keychain: {e}"
            ))),
        }
    }
}

// ---------------------------------------------------------------------------
// Прочие платформы: fallback только для dev/CI
// ---------------------------------------------------------------------------
#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::sync::OnceLock;

    fn store() -> &'static Mutex<HashMap<String, String>> {
        static STORE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
        STORE.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub fn backend() -> KeychainBackend {
        KeychainBackend::Memory
    }

    fn key(service: &str, account: &str) -> String {
        format!("{service}::{account}")
    }

    pub fn set(service: &str, account: &str, secret: &str) -> Result<()> {
        store()
            .lock()
            .map_err(|_| NexusError::msg("хранилище секретов заблокировано"))?
            .insert(key(service, account), secret.to_string());
        Ok(())
    }

    pub fn get(service: &str, account: &str) -> Result<Option<String>> {
        Ok(store()
            .lock()
            .map_err(|_| NexusError::msg("хранилище секретов заблокировано"))?
            .get(&key(service, account))
            .cloned())
    }

    pub fn delete(service: &str, account: &str) -> Result<()> {
        store()
            .lock()
            .map_err(|_| NexusError::msg("хранилище секретов заблокировано"))?
            .remove(&key(service, account));
        Ok(())
    }
}

/// Ключи, под которыми хранятся данные аккаунта.
pub mod keys {
    pub fn refresh_token(account_id: &str) -> String {
        format!("account:{account_id}:refresh")
    }
    pub fn access_token(account_id: &str) -> String {
        format!("account:{account_id}:access")
    }
    pub fn session(account_id: &str) -> String {
        format!("account:{account_id}:session")
    }
    pub fn client_id() -> &'static str {
        "microsoft:client_id"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_in_current_backend() {
        let store = KeychainStore::new("NexusClientTest");
        store.delete("test-account").unwrap();
        assert_eq!(store.get("test-account").unwrap(), None);
        store.set("test-account", "super-secret").unwrap();
        assert_eq!(store.get("test-account").unwrap().as_deref(), Some("super-secret"));
        assert!(store.exists("test-account"));
        store.delete("test-account").unwrap();
        assert_eq!(store.get("test-account").unwrap(), None);
    }

    #[test]
    fn rejects_empty_account() {
        let store = KeychainStore::default();
        assert!(store.set("", "x").is_err());
        assert!(store.get("").is_err());
    }

    #[test]
    fn key_names_are_scoped() {
        assert_eq!(keys::refresh_token("abc"), "account:abc:refresh");
        assert_eq!(keys::client_id(), "microsoft:client_id");
    }
}
