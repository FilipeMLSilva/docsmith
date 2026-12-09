use std::fmt;

#[derive(Debug)]
pub enum DocsError {
    Io(std::io::Error),
    Json(serde_json::Error),

    Source(String),
}

impl fmt::Display for DocsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocsError::Io(err) => write!(f, "docsmith io error: {err}"),
            DocsError::Json(err) => write!(f, "docsmith json error: {err}"),
            DocsError::Source(msg) => write!(f, "docsmith source error: {msg}"),
        }
    }
}

impl std::error::Error for DocsError {}

impl From<std::io::Error> for DocsError {
    fn from(err: std::io::Error) -> Self {
        DocsError::Io(err)
    }
}

impl From<serde_json::Error> for DocsError {
    fn from(err: serde_json::Error) -> Self {
        DocsError::Json(err)
    }
}
