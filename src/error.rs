use std::{io, num::ParseIntError, path::PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("IO error: {0}")]
    Io(#[from] io::Error),

    #[error("error parsing integer offset: {0}")]
    ParseInt(#[from] ParseIntError),

    #[error("error parsing archive JSON header: {0}")]
    Json(#[from] serde_json::Error),

    #[error("glob error: {0}")]
    Glob(#[from] glob::GlobError),

    #[error("glob pattern error: {0}")]
    GlobPattern(#[from] glob::PatternError),

    #[error("invalid or unsafe path in archive: {0}")]
    InvalidPath(PathBuf),

    #[error("file '{name}' ({size} bytes) exceeds maximum asar file size ({max} bytes)")]
    FileTooLarge { name: String, size: u64, max: u64 },

    #[error("file not found in archive: {0}")]
    FileNotFound(PathBuf),

    #[error("path is neither an existing directory nor a valid glob: {0}")]
    InvalidSource(PathBuf),

    #[error("path contains non-UTF-8 characters: {0}")]
    InvalidUtf8Path(PathBuf),
}
