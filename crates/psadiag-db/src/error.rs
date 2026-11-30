use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum DbError {
    #[error("Asset not found: {0}")]
    AssetNotFound(String),

    #[error("Asset directory not found at any search path")]
    AssetDirNotFound,

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),

    #[error("Invalid path: {0}")]
    InvalidPath(PathBuf),

    #[error("Zone decode error: {0}")]
    ZoneDecode(String),

    #[error("Zone encode error: {0}")]
    ZoneEncode(String),

    #[error("Field not found: {0}")]
    FieldNotFound(String),

    #[error("Invalid hex string: {0}")]
    InvalidHex(String),

    #[error("Invalid mask: {0}")]
    InvalidMask(String),

    #[error("Variant mismatch: zone length {actual} not in allowed {expected:?}")]
    VariantMismatch { actual: usize, expected: Vec<usize> },

    #[error("Missing required field: {0}")]
    MissingField(String),

    #[error("Include zone object not found: {0}")]
    IncludeNotFound(String),

    #[error("Enum reference not found: {0}")]
    EnumRefNotFound(String),
}

pub type Result<T> = std::result::Result<T, DbError>;