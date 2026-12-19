use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum DualSaveError {
    #[error("the game is running ({0}); close it before changing saves")]
    GameRunning(String),
    #[error("another DualSave operation is already in progress")]
    Busy,
    #[error("unsafe path: {0}")]
    UnsafePath(String),
    #[error("profile not found: {0}")]
    ProfileNotFound(Uuid),
    #[error("invalid profile name: {0}")]
    InvalidName(String),
    #[error("a profile named \"{0}\" already exists")]
    DuplicateName(String),
    #[error("validation failed: {0}")]
    Validation(String),
    #[error("integrity check failed: {0}")]
    Integrity(String),
    #[error("this profile belongs to Rockstar profile folder {expected}, but the active folder is {actual}")]
    IdentityMismatch { expected: String, actual: String },
    #[error("no save folder has been selected for this game")]
    NoSaveFolder,
    #[error("backup not found: {0}")]
    BackupNotFound(String),
    #[error("injected failure: {0}")]
    Injected(String),
    #[error("i/o error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("json error at {path}: {source}")]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, DualSaveError>;

pub trait IoCtx<T> {
    fn ctx(self, path: &Path) -> Result<T>;
}

impl<T> IoCtx<T> for std::io::Result<T> {
    fn ctx(self, path: &Path) -> Result<T> {
        self.map_err(|source| DualSaveError::Io {
            path: path.to_path_buf(),
            source,
        })
    }
}
