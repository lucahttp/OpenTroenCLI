use std::path::PathBuf;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum SbError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("CSV error: {0}")]
    Csv(#[from] csv::Error),

    #[cfg(feature = "sqlite")]
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error(transparent)]
    Anyhow(#[from] anyhow::Error),

    #[error("Invalid dataset format: {0}")]
    InvalidFormat(String),

    #[error("Validation error at {collection}[{index}].{field}: {message}")]
    ValidationError {
        collection: String,
        index: usize,
        field: String,
        message: String,
    },

    #[error("Dataset file not found: {0}")]
    FileNotFound(PathBuf),

    #[error("Unsupported format version: {0} (expected 1)")]
    UnsupportedVersion(u32),

    #[error("Duplicate key: {collection} already has entry with key {key}")]
    DuplicateKey { collection: String, key: String },

    #[error("Record not found: {collection} with key {key}")]
    NotFound { collection: String, key: String },

    #[error("VIN decode error: {0}")]
    VinDecode(#[from] psadiag_proto::error::ProtoError),

    #[error("No catalogue dataset installed; run `psadiag sb import <file>`")]
    NoDataset,

    #[error("Store not initialized at {0}")]
    StoreNotInitialized(PathBuf),

    #[error("Feature required: {0}")]
    FeatureRequired(String),
}

pub type Result<T> = std::result::Result<T, SbError>;

impl SbError {
    pub fn validation(collection: impl Into<String>, index: usize, field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::ValidationError {
            collection: collection.into(),
            index,
            field: field.into(),
            message: message.into(),
        }
    }
}