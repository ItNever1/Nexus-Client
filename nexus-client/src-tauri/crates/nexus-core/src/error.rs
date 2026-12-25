use std::path::PathBuf;

/// Единый тип ошибок движка.
#[derive(Debug, thiserror::Error)]
pub enum NexusError {
    #[error("сетевая ошибка: {0}")]
    Http(#[from] reqwest::Error),

    #[error("ошибка ввода-вывода: {0}")]
    Io(#[from] std::io::Error),

    #[error("ошибка базы данных: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("ошибка разбора JSON: {0}")]
    Json(#[from] serde_json::Error),

    #[error("ошибка архива: {0}")]
    Zip(#[from] zip::result::ZipError),

    #[error("несовпадение контрольной суммы для {path}: ожидалось {expected}, получено {actual}")]
    Integrity {
        path: String,
        expected: String,
        actual: String,
    },

    #[error("небезопасный путь отклонён: {0}")]
    UnsafePath(String),

    #[error("операция отменена")]
    Cancelled,

    #[error("требуется настройка: {0}")]
    NotConfigured(String),

    #[error("не найдено: {0}")]
    NotFound(String),

    #[error("не поддерживается: {0}")]
    Unsupported(String),

    #[error("{0}")]
    Msg(String),
}

impl NexusError {
    pub fn msg(m: impl Into<String>) -> Self {
        Self::Msg(m.into())
    }
    pub fn not_configured(m: impl Into<String>) -> Self {
        Self::NotConfigured(m.into())
    }
    pub fn unsupported(m: impl Into<String>) -> Self {
        Self::Unsupported(m.into())
    }
    /// Код для фронтенда, чтобы UI мог показать осмысленное сообщение.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Http(_) => "network",
            Self::Io(_) => "io",
            Self::Db(_) => "db",
            Self::Json(_) => "parse",
            Self::Zip(_) => "archive",
            Self::Integrity { .. } => "integrity",
            Self::UnsafePath(_) => "unsafe_path",
            Self::Cancelled => "cancelled",
            Self::NotConfigured(_) => "not_configured",
            Self::NotFound(_) => "not_found",
            Self::Unsupported(_) => "unsupported",
            Self::Msg(_) => "error",
        }
    }
}

impl From<String> for NexusError {
    fn from(v: String) -> Self {
        Self::Msg(v)
    }
}

/// Хелпер: добавить контекст к ошибке ввода-вывода, сохранив путь.
pub trait IoContext<T> {
    fn ctx(self, path: &std::path::Path) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn ctx(self, path: &std::path::Path) -> Result<T> {
        self.map_err(|e| {
            NexusError::Msg(format!("{}: {} ({})", "ошибка ввода-вывода", e, path.display()))
        })
    }
}

pub type Result<T, E = NexusError> = std::result::Result<T, E>;

/// Удобный конструктор пути с контекстом ошибки.
pub fn path_err(p: &PathBuf) -> NexusError {
    NexusError::NotFound(p.display().to_string())
}
