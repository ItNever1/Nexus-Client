use serde::Serialize;

/// Ошибка IPC: сериализуется в `{ code, message }`, чтобы UI мог показать
/// осмысленный текст и, при необходимости, обработать код программно.
#[derive(Debug, Serialize)]
pub struct CommandError {
    pub code: String,
    pub message: String,
}

impl CommandError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for CommandError {}

impl From<nexus_core::NexusError> for CommandError {
    fn from(e: nexus_core::NexusError) -> Self {
        Self {
            code: e.code().to_string(),
            message: e.to_string(),
        }
    }
}

impl From<std::io::Error> for CommandError {
    fn from(e: std::io::Error) -> Self {
        Self::new("io", e.to_string())
    }
}

impl From<serde_json::Error> for CommandError {
    fn from(e: serde_json::Error) -> Self {
        Self::new("parse", e.to_string())
    }
}

impl From<String> for CommandError {
    fn from(e: String) -> Self {
        Self::new("error", e)
    }
}

impl From<&str> for CommandError {
    fn from(e: &str) -> Self {
        Self::new("error", e)
    }
}

impl From<tauri::Error> for CommandError {
    fn from(e: tauri::Error) -> Self {
        Self::new("tauri", e.to_string())
    }
}

pub type CmdResult<T> = Result<T, CommandError>;
