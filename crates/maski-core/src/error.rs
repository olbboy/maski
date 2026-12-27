//! Errors carry a stable `code`; the UI owns the wording, `detail` is for diagnosis.
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Error {
    pub code: &'static str,
    pub detail: String,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self { code, detail: detail.into() }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        let code = match e.kind() {
            std::io::ErrorKind::NotFound => "io.notFound",
            std::io::ErrorKind::PermissionDenied => "io.denied",
            _ => "io.failed",
        };
        Self::new(code, e.to_string())
    }
}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        match e {
            rusqlite::Error::QueryReturnedNoRows => Self::new("db.notFound", "no such record"),
            other => Self::new("db.failed", other.to_string()),
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::new("json.invalid", e.to_string())
    }
}

/// Adds the path to an IO error, which std leaves out.
pub trait At<T> {
    fn at(self, path: &std::path::Path) -> Result<T>;
}

impl<T> At<T> for std::io::Result<T> {
    fn at(self, path: &std::path::Path) -> Result<T> {
        self.map_err(|e| {
            let mut err = Error::from(e);
            err.detail = format!("{} ({})", path.display(), err.detail);
            err
        })
    }
}
