use crate::error::ProtoError;
use crate::seedkey::compute_response;

pub const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pin(pub [u8; 4]);

impl Pin {
    pub fn from_bytes(bytes: [u8; 4]) -> Result<Self, ProtoError> {
        for &b in &bytes {
            if !ALPHABET.contains(&b) {
                return Err(ProtoError::PinExtraction(format!("invalid PIN char: {:02X}", b)));
            }
        }
        Ok(Pin(bytes))
    }

    pub fn from_str(s: &str) -> Result<Self, ProtoError> {
        let bytes = s.as_bytes();
        if bytes.len() != 4 {
            return Err(ProtoError::PinExtraction("PIN must be 4 characters".into()));
        }
        let mut arr = [0u8; 4];
        arr.copy_from_slice(bytes);
        Self::from_bytes(arr)
    }

    pub fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap()
    }
}

pub fn extract_pin_from_challenge_response(challenge: &[u8], response: &[u8]) -> Result<Pin, ProtoError> {
    if challenge.len() < 5 || response.len() < 5 {
        return Err(ProtoError::PinExtraction("challenge/response too short".into()));
    }
    if challenge[0] != 0x00 || response[0] != 0x04 {
        return Err(ProtoError::PinExtraction("invalid challenge/response ID".into()));
    }

    let challenge_data = &challenge[1..6];
    let response_data = &response[1..5];

    for i in 0..36_u32 {
        for j in 0..36_u32 {
            for k in 0..36_u32 {
                for l in 0..36_u32 {
                    let pin = [ALPHABET[i as usize], ALPHABET[j as usize], ALPHABET[k as usize], ALPHABET[l as usize]];
                    let seed = u16::from_be_bytes([pin[0], pin[1]]);
                    let variant = u32::from_be_bytes([pin[2], pin[3], 0, 0]) | (challenge_data[3] as u32) << 8 | challenge_data[4] as u32;
                    let computed = compute_response(seed, variant);
                    let computed_bytes = computed.to_be_bytes();
                    if &computed_bytes[..] == response_data {
                        return Ok(Pin::from_bytes(pin).unwrap());
                    }
                }
            }
        }
    }

    Err(ProtoError::PinExtraction("PIN not found in search space".into()))
}

pub fn compute_pin_response(pin: &Pin, challenge: &[u8]) -> [u8; 4] {
    let challenge_data = &challenge[1..6];
    let seed = u16::from_be_bytes([pin.0[0], pin.0[1]]);
    let variant = u32::from_be_bytes([pin.0[2], pin.0[3], 0, 0]) | (challenge_data[3] as u32) << 8 | challenge_data[4] as u32;
    let response = compute_response(seed, variant);
    let response_bytes = response.to_be_bytes();
    [response_bytes[0], response_bytes[1], response_bytes[2], response_bytes[3]]
}

pub fn brute_force_pin(challenge: &[u8], response: &[u8]) -> Result<Pin, ProtoError> {
    extract_pin_from_challenge_response(challenge, response)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pin_from_str() {
        let pin = Pin::from_str("1234").unwrap();
        assert_eq!(pin.as_str(), "1234");
        assert_eq!(pin.as_bytes(), &[b'1', b'2', b'3', b'4']);
    }

    #[test]
    fn test_pin_invalid_char() {
        assert!(Pin::from_str("12#4").is_err());
        assert!(Pin::from_str("123").is_err());
        assert!(Pin::from_str("12345").is_err());
    }

    #[test]
    fn test_alphabet_size() {
        assert_eq!(ALPHABET.len(), 36);
        assert_eq!(ALPHABET[0], b'0');
        assert_eq!(ALPHABET[9], b'9');
        assert_eq!(ALPHABET[10], b'A');
        assert_eq!(ALPHABET[35], b'Z');
    }

    #[test]
    fn test_search_space_size() {
        assert_eq!(36_u32.pow(4), 1_679_616);
    }

    #[test]
    fn test_compute_pin_response_roundtrip() {
        let pin = Pin::from_str("ABCD").unwrap();
        let challenge = [0x00, 0x12, 0x34, 0x56, 0x78, 0x9A];
        let response = compute_pin_response(&pin, &challenge);
        assert_eq!(response.len(), 4);
    }
}