use crate::error::ProtoError;

pub fn hex_to_bytes(hex: &str) -> Result<Vec<u8>, ProtoError> {
    let cleaned: String = hex.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if cleaned.len() != hex.chars().filter(|c| !c.is_whitespace()).count() {
        return Err(ProtoError::InvalidHex("non-hex characters in input".into()));
    }
    if cleaned.len() % 2 != 0 {
        return Err(ProtoError::OddLength);
    }
    (0..cleaned.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&cleaned[i..i + 2], 16).map_err(|e| ProtoError::InvalidHex(e.to_string())))
        .collect()
}

pub fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect()
}

pub fn normalize_hex(hex: &str) -> String {
    hex.chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect::<String>()
        .to_ascii_uppercase()
}

pub fn is_hex(hex: &str) -> bool {
    hex.chars().all(|c| c.is_ascii_hexdigit())
}

pub fn hex_to_u16(hex: &str) -> Result<u16, ProtoError> {
    let cleaned = normalize_hex(hex);
    if cleaned.len() > 4 {
        return Err(ProtoError::InvalidHex("too many digits for u16".into()));
    }
    u16::from_str_radix(&cleaned, 16).map_err(|e| ProtoError::InvalidHex(e.to_string()))
}

pub fn hex_to_u32(hex: &str) -> Result<u32, ProtoError> {
    let cleaned = normalize_hex(hex);
    if cleaned.len() > 8 {
        return Err(ProtoError::InvalidHex("too many digits for u32".into()));
    }
    u32::from_str_radix(&cleaned, 16).map_err(|e| ProtoError::InvalidHex(e.to_string()))
}

pub fn format_spaced_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hex_to_bytes() {
        assert_eq!(hex_to_bytes("34A0").unwrap(), vec![0x34, 0xA0]);
        assert_eq!(hex_to_bytes("34 a0").unwrap(), vec![0x34, 0xA0]);
        assert_eq!(hex_to_bytes("34 a0 ").unwrap(), vec![0x34, 0xA0]);
        assert!(hex_to_bytes("34A").is_err());
        assert!(hex_to_bytes("GG").is_err());
    }

    #[test]
    fn test_bytes_to_hex() {
        assert_eq!(bytes_to_hex(&[0x34, 0xA0]), "34A0");
        assert_eq!(bytes_to_hex(&[0x00, 0xFF]), "00FF");
    }

    #[test]
    fn test_normalize_hex() {
        assert_eq!(normalize_hex("34 a0"), "34A0");
        assert_eq!(normalize_hex("  34\ta0\n"), "34A0");
        assert_eq!(normalize_hex("34a0"), "34A0");
    }

    #[test]
    fn test_is_hex() {
        assert!(is_hex("34A0"));
        assert!(is_hex("34a0"));
        assert!(!is_hex("34G0"));
        assert!(!is_hex("34 0"));
    }

    #[test]
    fn test_hex_to_u16() {
        assert_eq!(hex_to_u16("ABCD").unwrap(), 0xABCD);
        assert_eq!(hex_to_u16("abcd").unwrap(), 0xABCD);
        assert_eq!(hex_to_u16("0000").unwrap(), 0);
        assert!(hex_to_u16("10000").is_err());
    }

    #[test]
    fn test_hex_to_u32() {
        assert_eq!(hex_to_u32("1234ABCD").unwrap(), 0x1234ABCD);
        assert!(hex_to_u32("1234ABCDE").is_err());
    }

    #[test]
    fn test_format_spaced_hex() {
        assert_eq!(format_spaced_hex(&[0x34, 0xA0, 0x00]), "34 A0 00");
    }
}