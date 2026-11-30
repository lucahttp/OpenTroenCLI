use crate::error::ProtoError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DtcFormat {
    Uds,
    Kwp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dtc {
    pub code: u32,
    pub status: u8,
    pub format: DtcFormat,
}

impl Dtc {
    pub fn format_code(&self) -> String {
        let letter_map = ['P', 'C', 'B', 'U'];
        let high = (self.code >> 24) & 0x3;
        let letter = letter_map[(high & 0x3) as usize];
        let code_val = (self.code >> 8) & 0xFFFF;
        format!("{}{:04X}", letter, code_val)
    }

    pub fn status_flags(&self) -> Vec<&'static str> {
        let mut flags = Vec::new();
        let s = self.status;
        if s & 0x80 != 0 { flags.push("TestFailed"); }
        if s & 0x40 != 0 { flags.push("TestFailedThisCycle"); }
        if s & 0x20 != 0 { flags.push("PendingDTC"); }
        if s & 0x10 != 0 { flags.push("ConfirmedDTC"); }
        if s & 0x08 != 0 { flags.push("TestNotCompletedSinceLastClear"); }
        if s & 0x04 != 0 { flags.push("TestFailedSinceLastClear"); }
        if s & 0x02 != 0 { flags.push("TestNotCompletedThisCycle"); }
        if s & 0x01 != 0 { flags.push("WarningIndicatorRequested"); }
        flags
    }
}

pub fn parse_uds_dtc(data: &[u8]) -> Result<Vec<Dtc>, ProtoError> {
    if data.is_empty() || data[0] != 0x59 || data.len() < 2 {
        return Err(ProtoError::Dtc("invalid UDS DTC response".into()));
    }
    if data[1] != 0x02 {
        return Err(ProtoError::Dtc("unsupported UDS DTC report type".into()));
    }
    let dtc_data = &data[2..];
    if dtc_data.len() % 4 != 0 {
        return Err(ProtoError::Dtc("UDS DTC data length not multiple of 4".into()));
    }

    let mut dtcs = Vec::new();
    for chunk in dtc_data.chunks(4) {
        let code = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], 0]);
        let status = chunk[3];
        dtcs.push(Dtc { code, status, format: DtcFormat::Uds });
    }
    Ok(dtcs)
}

pub fn parse_kwp_dtc(data: &[u8]) -> Result<Vec<Dtc>, ProtoError> {
    if data.is_empty() {
        return Err(ProtoError::Dtc("empty KWP DTC response".into()));
    }
    let service = data[0];
    let dtc_data = match service {
        0x57 => &data[1..],
        0x58 => &data[2..],
        _ => return Err(ProtoError::Dtc("invalid KWP DTC service".into())),
    };

    if dtc_data.len() % 3 != 0 {
        return Err(ProtoError::Dtc("KWP DTC data length not multiple of 3".into()));
    }

    let mut dtcs = Vec::new();
    for chunk in dtc_data.chunks(3) {
        let code = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], 0]);
        let status = 0;
        dtcs.push(Dtc { code, status, format: DtcFormat::Kwp });
    }
    Ok(dtcs)
}

pub fn parse_dtc_response(response: &[u8]) -> Result<Vec<Dtc>, ProtoError> {
    if response.is_empty() {
        return Err(ProtoError::Dtc("empty response".into()));
    }
    match response[0] {
        0x59 => parse_uds_dtc(response),
        0x57 | 0x58 => parse_kwp_dtc(response),
        _ => Err(ProtoError::Dtc(format!("unknown DTC service: {:02X}", response[0]))),
    }
}

pub fn parse_dtc_code_hex(hex: &str) -> Result<u32, ProtoError> {
    let cleaned: String = hex.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if cleaned.len() != 5 {
        return Err(ProtoError::Dtc("DTC hex must be 5 chars (e.g., P0123)".into()));
    }
    let letter = cleaned.chars().next().unwrap();
    let number = &cleaned[1..5];
    let high = match letter {
        'P' | 'p' => 0,
        'C' | 'c' => 1,
        'B' | 'b' => 2,
        'U' | 'u' => 3,
        _ => return Err(ProtoError::Dtc(format!("invalid DTC letter: {}", letter))),
    };
    let code_val = u32::from_str_radix(number, 16).map_err(|e| ProtoError::Dtc(e.to_string()))?;
    Ok((high << 24) | (code_val << 8))
}

pub fn format_dtc_code(code: u32) -> String {
    let letter_map = ['P', 'C', 'B', 'U'];
    let high = (code >> 24) & 0x3;
    let letter = letter_map[(high & 0x3) as usize];
    let code_val = (code >> 8) & 0xFFFF;
    format!("{}{:04X}", letter, code_val)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_uds_dtc() {
        let data = vec![0x59, 0x02, 0x00, 0x01, 0x23, 0x00, 0x00, 0x02, 0x34, 0x00];
        let dtcs = parse_uds_dtc(&data).unwrap();
        assert_eq!(dtcs.len(), 2);
        assert_eq!(dtcs[0].code, 0x00012300);
        assert_eq!(dtcs[0].status, 0x00);
        assert_eq!(dtcs[1].code, 0x00023400);
        assert_eq!(dtcs[1].status, 0x00);
    }

    #[test]
    fn test_parse_kwp_dtc_57() {
        let data = vec![0x57, 0x01, 0x23, 0x45, 0x67, 0x89, 0xAB];
        let dtcs = parse_kwp_dtc(&data).unwrap();
        assert_eq!(dtcs.len(), 2);
        assert_eq!(dtcs[0].code, 0x01234500);
        assert_eq!(dtcs[1].code, 0x6789AB00);
    }

    #[test]
    fn test_parse_kwp_dtc_58() {
        let data = vec![0x58, 0x02, 0x01, 0x23, 0x45];
        let dtcs = parse_kwp_dtc(&data).unwrap();
        assert_eq!(dtcs.len(), 1);
        assert_eq!(dtcs[0].code, 0x01234500);
    }

    #[test]
    fn test_format_dtc_code() {
        assert_eq!(format_dtc_code(0x00012345), "P0123");
        assert_eq!(format_dtc_code(0x01012345), "C0123");
        assert_eq!(format_dtc_code(0x02012345), "B0123");
        assert_eq!(format_dtc_code(0x03012345), "U0123");
    }

    #[test]
    fn test_parse_dtc_code_hex() {
        assert_eq!(parse_dtc_code_hex("P0123").unwrap(), 0x00012300);
        assert_eq!(parse_dtc_code_hex("C0123").unwrap(), 0x01012300);
        assert_eq!(parse_dtc_code_hex("B0123").unwrap(), 0x02012300);
        assert_eq!(parse_dtc_code_hex("U0123").unwrap(), 0x03012300);
        assert!(parse_dtc_code_hex("X0123").is_err());
        assert!(parse_dtc_code_hex("P123").is_err());
    }

    #[test]
    fn test_status_flags() {
        let dtc = Dtc { code: 0, status: 0x80, format: DtcFormat::Uds };
        assert_eq!(dtc.status_flags(), vec!["TestFailed"]);

        let dtc = Dtc { code: 0, status: 0xFF, format: DtcFormat::Uds };
        assert_eq!(dtc.status_flags().len(), 8);
    }

    #[test]
    fn test_dtc_format_code() {
        let dtc = Dtc { code: 0x00012345, status: 0, format: DtcFormat::Uds };
        assert_eq!(dtc.format_code(), "P0123");
    }
}