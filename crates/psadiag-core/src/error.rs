use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("transport error: {0}")]
    Transport(#[from] psadiag_transport::TransportError),
    #[error("database error: {0}")]
    Db(#[from] psadiag_db::DbError),
    #[error("protocol error: {0}")]
    Proto(#[from] psadiag_proto::ProtoError),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("negative response 0x{sid:02X} NRC 0x{nrc:02X}: {description}")]
    NegativeResponse {
        sid: u8,
        nrc: u8,
        description: String,
    },
    #[error("security access denied: {0}")]
    SecurityAccess(String),
    #[error("safety confirmation required: {0}")]
    SafetyConfirmationRequired(String),
    #[error("validation error: {0}")]
    Validation(String),
    #[error("operation cancelled")]
    Cancelled,
    #[error("not connected to a vehicle")]
    NotConnected,
    #[error("internal error: {0}")]
    Internal(String),
}

impl CoreError {
    pub fn exit_code(&self) -> i32 {
        match self {
            CoreError::Transport(_) => 3,
            CoreError::Db(_) => 2,
            CoreError::Proto(_) => 1,
            CoreError::Io(_) => 1,
            CoreError::NegativeResponse { .. } => 4,
            CoreError::SecurityAccess(_) => 4,
            CoreError::SafetyConfirmationRequired(_) => 5,
            CoreError::Validation(_) => 2,
            CoreError::Cancelled => 1,
            CoreError::NotConnected => 3,
            CoreError::Internal(_) => 1,
        }
    }
}

pub type Result<T> = std::result::Result<T, CoreError>;
