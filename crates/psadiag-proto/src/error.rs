use crate::nrc::Nrc;
use thiserror::Error;

#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum ProtoError {
    #[error("invalid hex string: {0}")]
    InvalidHex(String),

    #[error("hex string has odd length")]
    OddLength,

    #[error("CRC error: {0}")]
    Crc(String),

    #[error("seed/key error: {0}")]
    SeedKey(String),

    #[error("PIN extraction error: {0}")]
    PinExtraction(String),

    #[error("ISO-TP error: {0}")]
    IsoTp(String),

    #[error("UDS error: {0}")]
    Uds(String),

    #[error("DTC parsing error: {0}")]
    Dtc(String),

    #[error("SREC parsing error: {0}")]
    Srec(String),

    #[error("VIN/OPR error: {0}")]
    VinOpr(String),

    #[error("DBZ parsing error: {0}")]
    Dbz(String),

    #[error("Negative Response: NRC {0}")]
    NegativeResponse(Nrc),

    #[error("I/O error: {0}")]
    Io(String),

    #[error("cancelled")]
    Cancelled,
}

impl ProtoError {
    pub fn from_nrc(nrc: Nrc) -> Self {
        ProtoError::NegativeResponse(nrc)
    }
}

impl From<std::io::Error> for ProtoError {
    fn from(e: std::io::Error) -> Self {
        ProtoError::Io(e.to_string())
    }
}

impl From<std::num::ParseIntError> for ProtoError {
    fn from(e: std::num::ParseIntError) -> Self {
        ProtoError::InvalidHex(e.to_string())
    }
}