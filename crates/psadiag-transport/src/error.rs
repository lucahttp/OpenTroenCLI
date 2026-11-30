use thiserror::Error;

#[derive(Debug, Error)]
pub enum TransportError {
    #[error("Transport not open")]
    NotOpen,
    #[error("Transport not configured for an ECU")]
    NotConfigured,
    #[error("Communication timeout")]
    Timeout,
    #[error("I/O error: {0}")]
    Io(String),
    #[error("Serial error: {0}")]
    Serial(String),
    #[error("VCI bridge error: {0}")]
    Vci(String),
    #[error("ELM327 error: {0}")]
    Elm327(String),
    #[error("WebSocket error: {0}")]
    WebSocket(String),
    #[error("SLCAN error: {0}")]
    Slcan(String),
    #[error("Protocol error: {0}")]
    Protocol(String),
    #[error("Unsupported operation: {0}")]
    Unsupported(String),
    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),
}

impl From<std::io::Error> for TransportError {
    fn from(err: std::io::Error) -> Self {
        TransportError::Io(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, TransportError>;