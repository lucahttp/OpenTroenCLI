pub const SEC_1: [u8; 3] = [0xB2, 0x3F, 0xAA];
pub const SEC_2: [u8; 3] = [0xB1, 0x02, 0xAB];

/// Third seed/key test vector from PSA specification.
/// Seed = 0xD91C, Challenge = 0x11BF5E67 -> Key = 0x17D83D3F
pub const SEED_KEY_VECTOR_3: (u16, u32, u32) = (0xD91C, 0x11BF5E67, 0x17D83D3F);

fn transform(data_msb: u8, data_lsb: u8, sec: &[u8; 3]) -> u16 {
    let mut data = ((data_msb as i32) << 8) | (data_lsb as i32);
    let mut neg = false;
    if data & 0x8000 != 0 {
        data -= 0x10000;
        data = -data;
        neg = true;
    }

    let sec0 = sec[0] as i32;
    let sec1 = sec[1] as i32;
    let sec2 = sec[2] as i32;

    let mut rem = data % sec0;
    let mut num = data / sec0;

    if neg {
        rem = -rem;
        num = -num;
    }

    let dom1 = (rem as i16 as i32) * (sec2 as u8 as i32);
    let dom2 = (num as i16 as i32) * (sec1 as u8 as i32);
    let mut result = dom1 - dom2;

    if result < 0 {
        result += (sec0 * sec2) + sec1;
    }

    (result & 0xFFFF) as u16
}

/// Computes the 32-bit key response for the PSA seed/key protocol (service 0x27).
///
/// # Arguments
/// * `pin` - The 16-bit PIN of the ECU (the secret shared with the tool).
/// * `challenge` - The 32-bit challenge returned by the ECU in the 0x27 seed response (positive response 0x67 03 XX XX XX XX).
///
/// # Returns
/// The 32-bit key to send in the 0x27 key response (request 0x27 04 XX XX XX XX).
///
/// # Verified test vectors (from PyPSADiag reference implementation)
/// - `compute_response(0x50A6, 0x242F6A10) == 0x5ADF35FE`
/// - `compute_response(0x50A6, 0x6B0A71E0) == 0x59F77DC3`
pub fn compute_response(pin: u16, challenge: u32) -> u32 {
    let pin_msb = (pin >> 8) as u8;
    let pin_lsb = (pin & 0xFF) as u8;

    let chg_b3 = ((challenge >> 24) & 0xFF) as u8;
    let chg_b2 = ((challenge >> 16) & 0xFF) as u8;
    let chg_b1 = ((challenge >> 8) & 0xFF) as u8;
    let chg_b0 = (challenge & 0xFF) as u8;

    let res_msb = transform(pin_msb, pin_lsb, &SEC_1) | transform(chg_b3, chg_b0, &SEC_2);
    let res_lsb = transform(chg_b2, chg_b1, &SEC_1) | transform((res_msb >> 8) as u8, (res_msb & 0xFF) as u8, &SEC_2);

    ((res_msb as u32) << 16) | (res_lsb as u32)
}

pub fn compute_key_from_seed_bytes(seed_bytes: &[u8; 2], challenge: u32) -> u32 {
    let pin = u16::from_be_bytes(*seed_bytes);
    compute_response(pin, challenge)
}

pub fn transform_seed(seed: u16) -> u32 {
    compute_response(seed, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_response_spec_vector() {
        let result = compute_response(0x50A6, 0x242F6A10);
        assert_eq!(result, 0x5ADF35FE, "spec test vector failed: got {:08X}", result);
    }

    #[test]
    fn test_compute_response_test_vector_2() {
        let result = compute_response(0x50A6, 0x6B0A71E0);
        assert_eq!(result, 0x59F77DC3);
    }

    #[test]
    fn test_compute_response_zero_seed() {
        let result = compute_response(0x0000, 0x00000000);
        assert_eq!(result, 0x00000000);
    }

    #[test]
    fn test_compute_response_deterministic() {
        let r1 = compute_response(0x1234, 0x56789ABC);
        let r2 = compute_response(0x1234, 0x56789ABC);
        assert_eq!(r1, r2);
    }

    #[test]
    fn test_compute_response_spec_vector_3() {
        let (seed, challenge, expected) = SEED_KEY_VECTOR_3;
        let result = compute_response(seed, challenge);
        assert_eq!(result, expected, "spec test vector 3 failed: got {:08X}", result);
    }

    #[test]
    fn test_transform_seed() {
        let seed = 0x1234;
        let transformed = transform_seed(seed);
        let expected = compute_response(seed, 0);
        assert_eq!(transformed, expected);
    }

    #[test]
    fn test_compute_response_argument_order_is_pin_then_challenge() {
        let correct = compute_response(0x50A6, 0x242F6A10);
        assert_eq!(correct, 0x5ADF35FE, "correct order (pin, challenge) must match spec vector");

        let swapped = compute_response(0x6A10, 0x50A6);
        assert_ne!(swapped, 0x5ADF35FE, "swapped order (challenge_low16, pin) must NOT match spec vector");
    }
}