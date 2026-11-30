use crate::uds::Nrc as UdsNrc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nrc {
    pub code: u8,
}

impl Nrc {
    pub fn description(&self) -> &'static str {
        match self.code {
            0x11 => "Service Not Supported",
            0x12 => "Sub-Function Not Supported",
            0x13 => "Incorrect Message Length Or Invalid Format",
            0x14 => "Answer Too Long",
            0x21 => "Busy - Repeat Request",
            0x22 => "Conditions Not Correct",
            0x24 => "Request Sequence Error",
            0x25 => "No Response From The ECU",
            0x26 => "Failure To Execute Request",
            0x31 => "Request Out Of Range",
            0x33 => "Security Access Denied",
            0x35 => "Invalid Key",
            0x36 => "Number Of Attempts Exceeded",
            0x37 => "Required Time Delay Not Expired",
            0x70 => "Upload/Download Not Accepted",
            0x71 => "Transfer Data Suspended",
            0x72 => "General Programming Failure",
            0x73 => "Wrong Block Sequence Counter",
            0x78 => "Request Correctly Received (Response Pending)",
            0x7E => "Sub-Function Not Supported In Active Session",
            0x7F => "Service Not Supported In Active Session",
            _ => "Unknown NRC",
        }
    }

    pub fn code(&self) -> u8 {
        self.code
    }

    pub fn is_retryable(&self) -> bool {
        matches!(self.code, 0x21 | 0x22 | 0x24 | 0x25 | 0x78)
    }

    pub fn from_uds(nrc: UdsNrc) -> Self {
        Nrc { code: nrc.code }
    }
}

pub fn nrc_from_code(code: u8) -> Nrc {
    Nrc { code }
}

pub fn nrc_from_response(response: &[u8]) -> Option<Nrc> {
    if response.len() >= 3 && response[0] == 0x7F {
        Some(Nrc { code: response[2] })
    } else {
        None
    }
}

impl std::fmt::Display for Nrc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02X}: {}", self.code, self.description())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nrc_descriptions() {
        assert_eq!(Nrc { code: 0x11 }.description(), "Service Not Supported");
        assert_eq!(Nrc { code: 0x78 }.description(), "Request Correctly Received (Response Pending)");
        assert_eq!(Nrc { code: 0xFF }.description(), "Unknown NRC");
    }

    #[test]
    fn test_nrc_retryable() {
        assert!(Nrc { code: 0x21 }.is_retryable());
        assert!(Nrc { code: 0x78 }.is_retryable());
        assert!(!Nrc { code: 0x11 }.is_retryable());
        assert!(!Nrc { code: 0x35 }.is_retryable());
    }

    #[test]
    fn test_nrc_from_response() {
        let resp = vec![0x7F, 0x22, 0x31];
        let nrc = nrc_from_response(&resp).unwrap();
        assert_eq!(nrc.code, 0x31);

        let resp = vec![0x62, 0xF1, 0x90];
        assert!(nrc_from_response(&resp).is_none());
    }
}