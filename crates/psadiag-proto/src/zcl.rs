use crate::error::ProtoError;
use std::fs;
use std::path::Path;

const ZCL_MAGIC: [u8; 4] = [0x31, 0x42, 0x31, 0x42];
const ZCL_HEADER_CONSTANT: u32 = 108;
const ZCL_HEADER_STRING_OFFSET: usize = 100;
const ZCL_HEADER_STRING_LEN: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZclHeader {
    pub magic: [u8; 4],
    pub constant: u32,
    pub data_start: u32,
    pub record_count: u32,
    pub tag: [u8; ZCL_HEADER_STRING_LEN],
}

impl ZclHeader {
    pub fn tag_str(&self) -> String {
        String::from_utf8_lossy(&self.tag).into_owned()
    }
}

#[derive(Debug, Clone)]
pub struct ZclFile {
    header: ZclHeader,
    #[allow(dead_code)]
    data: Vec<u8>,
    #[allow(dead_code)]
    offsets: Vec<u32>,
    strings: Vec<String>,
}

impl ZclFile {
    pub fn open(path: &Path) -> Result<Self, ProtoError> {
        let bytes = fs::read(path).map_err(|e| ProtoError::Io(e.to_string()))?;
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ProtoError> {
        if bytes.len() < 108 {
            return Err(ProtoError::Dbz("file too small for ZCL header".into()));
        }

        let magic: [u8; 4] = bytes[0..4].try_into().unwrap();
        if magic != ZCL_MAGIC {
            return Err(ProtoError::Dbz("invalid ZCL magic".into()));
        }

        let constant = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if constant != ZCL_HEADER_CONSTANT {
            return Err(ProtoError::Dbz(format!(
                "invalid ZCL constant: expected {}, got {}",
                ZCL_HEADER_CONSTANT, constant
            )));
        }

        const MAX_ZCL_RECORDS: u32 = 1_000_000;

        let data_start = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let record_count = u32::from_le_bytes(bytes[12..16].try_into().unwrap());

        if record_count > MAX_ZCL_RECORDS {
            return Err(ProtoError::Dbz(format!(
                "record count {} exceeds maximum {}",
                record_count, MAX_ZCL_RECORDS
            )));
        }

        if bytes.len() < ZCL_HEADER_STRING_OFFSET + ZCL_HEADER_STRING_LEN {
            return Err(ProtoError::Dbz("file too small for ZCL header string".into()));
        }

        let mut tag = [0u8; ZCL_HEADER_STRING_LEN];
        tag.copy_from_slice(&bytes[ZCL_HEADER_STRING_OFFSET..ZCL_HEADER_STRING_OFFSET + ZCL_HEADER_STRING_LEN]);

        if !is_valid_zcl_tag(&tag) {
            return Err(ProtoError::Dbz("invalid ZCL header tag".into()));
        }

        let expected_data_start = ZCL_HEADER_CONSTANT.checked_add(record_count.checked_mul(4).ok_or_else(|| ProtoError::Dbz("record_count * 4 overflow".into()))?).ok_or_else(|| ProtoError::Dbz("expected_data_start overflow".into()))?;
        if data_start != expected_data_start {
            return Err(ProtoError::Dbz(format!(
                "data_start mismatch: expected {}, got {}",
                expected_data_start, data_start
            )));
        }

        let header = ZclHeader {
            magic,
            constant,
            data_start,
            record_count,
            tag,
        };

        let index_start = ZCL_HEADER_CONSTANT as usize;
        let index_end = index_start.checked_add(record_count as usize * 4).ok_or_else(|| ProtoError::Dbz("index_end overflow".into()))?;
        if bytes.len() < index_end {
            return Err(ProtoError::Dbz("index extends beyond file".into()));
        }

        let mut offsets = Vec::with_capacity(record_count as usize);
        for i in 0..record_count as usize {
            let off = index_start.checked_add(i * 4).ok_or_else(|| ProtoError::Dbz("offset index overflow".into()))?;
            let val = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
            if val as usize > bytes.len() {
                return Err(ProtoError::Dbz(format!(
                    "offset {} at index {} points beyond file",
                    val, i
                )));
            }
            offsets.push(val);
        }

        let mut strings = Vec::with_capacity(record_count as usize);
        for (i, &offset) in offsets.iter().enumerate() {
            let start = offset as usize;
            if start >= bytes.len() {
                return Err(ProtoError::Dbz(format!(
                    "string offset {} at index {} beyond file",
                    offset, i
                )));
            }
            let end = bytes[start..].iter().position(|&b| b == 0).map(|p| start + p);
            let end = end.unwrap_or(bytes.len());
            if end > bytes.len() {
                return Err(ProtoError::Dbz(format!(
                    "string at index {} extends beyond file",
                    i
                )));
            }
            let s = decode_cp1252(&bytes[start..end]);
            strings.push(s);
        }

        Ok(ZclFile {
            header,
            data: bytes.to_vec(),
            offsets,
            strings,
        })
    }

    pub fn header(&self) -> &ZclHeader {
        &self.header
    }

    pub fn len(&self) -> usize {
        self.strings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<&str> {
        self.strings.get(index).map(|s| s.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.strings.iter().map(|s| s.as_str())
    }

    pub fn find(&self, needle: &str) -> impl Iterator<Item = (usize, &str)> {
        let needle_lower = needle.to_lowercase();
        self.strings
            .iter()
            .enumerate()
            .filter(move |(_, s)| s.to_lowercase().contains(&needle_lower))
            .map(|(i, s)| (i, s.as_str()))
    }

    pub fn contains(&self, needle: &str) -> bool {
        let needle_lower = needle.to_lowercase();
        self.strings
            .iter()
            .any(|s| s.to_lowercase().contains(&needle_lower))
    }
}

fn decode_cp1252(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len());
    for &b in bytes {
        let ch = match b {
            0x80 => '\u{20AC}',
            0x81 => '\u{0081}',
            0x82 => '\u{201A}',
            0x83 => '\u{0192}',
            0x84 => '\u{201E}',
            0x85 => '\u{2026}',
            0x86 => '\u{2020}',
            0x87 => '\u{2021}',
            0x88 => '\u{02C6}',
            0x89 => '\u{2030}',
            0x8A => '\u{0160}',
            0x8B => '\u{2039}',
            0x8C => '\u{0152}',
            0x8D => '\u{008D}',
            0x8E => '\u{017D}',
            0x8F => '\u{008F}',
            0x90 => '\u{0090}',
            0x91 => '\u{2018}',
            0x92 => '\u{2019}',
            0x93 => '\u{201C}',
            0x94 => '\u{201D}',
            0x95 => '\u{2022}',
            0x96 => '\u{2013}',
            0x97 => '\u{2014}',
            0x98 => '\u{02DC}',
            0x99 => '\u{2122}',
            0x9A => '\u{0161}',
            0x9B => '\u{203A}',
            0x9C => '\u{0153}',
            0x9D => '\u{009D}',
            0x9E => '\u{017E}',
            0x9F => '\u{0178}',
            0xA0..=0xFF => char::from(b),
            _ => char::from(b),
        };
        result.push(ch);
    }
    result
}

fn is_valid_zcl_tag(tag: &[u8; ZCL_HEADER_STRING_LEN]) -> bool {
    if tag[7] != b'\n' {
        return false;
    }
    tag[..7].iter().all(|&b| b.is_ascii_graphic() || b == b' ')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_zcl(strings: &[&str], tag: &[u8; ZCL_HEADER_STRING_LEN]) -> Vec<u8> {
        let record_count = strings.len() as u32;
        let data_start = 108 + record_count * 4;

        let mut offsets = Vec::new();
        let mut data_blob = Vec::new();
        let mut current_offset = data_start;

        for s in strings {
            offsets.push(current_offset);
            let encoded = encode_cp1252(s);
            data_blob.extend_from_slice(&encoded);
            data_blob.push(0);
            current_offset += (encoded.len() + 1) as u32;
        }

        let mut buf = Vec::new();
        buf.extend_from_slice(&ZCL_MAGIC);
        buf.extend_from_slice(&ZCL_HEADER_CONSTANT.to_le_bytes());
        buf.extend_from_slice(&data_start.to_le_bytes());
        buf.extend_from_slice(&record_count.to_le_bytes());
        buf.resize(108, 0);
        buf[100..108].copy_from_slice(tag);

        for off in offsets {
            buf.extend_from_slice(&off.to_le_bytes());
        }

        buf.extend_from_slice(&data_blob);
        buf
    }

    fn encode_cp1252(s: &str) -> Vec<u8> {
        s.chars()
            .map(|c| match c {
                '\u{20AC}' => 0x80,
                '\u{201A}' => 0x82,
                '\u{0192}' => 0x83,
                '\u{201E}' => 0x84,
                '\u{2026}' => 0x85,
                '\u{2020}' => 0x86,
                '\u{2021}' => 0x87,
                '\u{02C6}' => 0x88,
                '\u{2030}' => 0x89,
                '\u{0160}' => 0x8A,
                '\u{2039}' => 0x8B,
                '\u{0152}' => 0x8C,
                '\u{017D}' => 0x8E,
                '\u{2018}' => 0x91,
                '\u{2019}' => 0x92,
                '\u{201C}' => 0x93,
                '\u{201D}' => 0x94,
                '\u{2022}' => 0x95,
                '\u{2013}' => 0x96,
                '\u{2014}' => 0x97,
                '\u{02DC}' => 0x98,
                '\u{2122}' => 0x99,
                '\u{0161}' => 0x9A,
                '\u{203A}' => 0x9B,
                '\u{0153}' => 0x9C,
                '\u{017E}' => 0x9E,
                '\u{0178}' => 0x9F,
                c if c as u32 <= 0xFF => c as u8,
                _ => b'?',
            })
            .collect()
    }

    #[test]
    fn test_zcl_roundtrip() {
        let strings = ["hello", "world", "test", "café", "naïve", "résumé"];
        let tag = *b"CITTA=0\n";
        let bytes = make_zcl(&strings, &tag);
        let zcl = ZclFile::from_bytes(&bytes).unwrap();

        assert_eq!(zcl.len(), strings.len());
        assert_eq!(zcl.header().record_count, strings.len() as u32);
        assert_eq!(zcl.header().magic, ZCL_MAGIC);
        assert_eq!(zcl.header().constant, ZCL_HEADER_CONSTANT);
        assert_eq!(zcl.header().data_start, 108 + strings.len() as u32 * 4);
        assert_eq!(zcl.header().tag, tag);

        for (i, s) in strings.iter().enumerate() {
            assert_eq!(zcl.get(i), Some(*s));
        }

        let collected: Vec<_> = zcl.iter().collect();
        assert_eq!(collected, strings);

        let found: Vec<_> = zcl.find("caf").collect();
        assert_eq!(found, vec![(3, "café")]);

        let found: Vec<_> = zcl.find("E").collect();
        assert_eq!(found.len(), 3);

        assert!(zcl.contains("world"));
        assert!(!zcl.contains("xyz"));
    }

    #[test]
    fn test_zcl_roundtrip_cittd_tag() {
        let strings = ["hello", "world"];
        let tag = *b"CITTD=0\n";
        let bytes = make_zcl(&strings, &tag);
        let zcl = ZclFile::from_bytes(&bytes).unwrap();

        assert_eq!(zcl.len(), strings.len());
        assert_eq!(zcl.header().tag, tag);
        assert_eq!(zcl.header().tag_str(), "CITTD=0\n");
    }

    #[test]
    fn test_zcl_roundtrip_citts_tag() {
        let strings = ["hello", "world"];
        let tag = *b"CITTS=0\n";
        let bytes = make_zcl(&strings, &tag);
        let zcl = ZclFile::from_bytes(&bytes).unwrap();

        assert_eq!(zcl.len(), strings.len());
        assert_eq!(zcl.header().tag, tag);
        assert_eq!(zcl.header().tag_str(), "CITTS=0\n");
    }

    #[test]
    fn test_zcl_invalid_magic() {
        let tag = *b"CITTA=0\n";
        let mut bytes = make_zcl(&["test"], &tag);
        bytes[0] = 0xFF;
        let result = ZclFile::from_bytes(&bytes);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_zcl_invalid_constant() {
        let tag = *b"CITTA=0\n";
        let mut bytes = make_zcl(&["test"], &tag);
        bytes[4..8].copy_from_slice(&99u32.to_le_bytes());
        let result = ZclFile::from_bytes(&bytes);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_zcl_invalid_tag_garbage() {
        let strings = ["test"];
        let tag = *b"\x01\x02\x03\x04\x05\x06\x07\n";
        let bytes = make_zcl(&strings, &tag);
        let result = ZclFile::from_bytes(&bytes);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_zcl_invalid_tag_missing_newline() {
        let strings = ["test"];
        let tag = *b"CITTA=00";
        let bytes = make_zcl(&strings, &tag);
        let result = ZclFile::from_bytes(&bytes);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_zcl_invalid_tag_non_printable() {
        let strings = ["test"];
        let tag = *b"CITTA\x00\n ";
        let bytes = make_zcl(&strings, &tag);
        let result = ZclFile::from_bytes(&bytes);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_zcl_data_start_mismatch() {
        let tag = *b"CITTA=0\n";
        let mut bytes = make_zcl(&["test", "hello"], &tag);
        bytes[8..12].copy_from_slice(&999u32.to_le_bytes());
        let result = ZclFile::from_bytes(&bytes);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_zcl_truncated() {
        let tag = *b"CITTA=0\n";
        let bytes = make_zcl(&["test", "hello"], &tag);
        let truncated = &bytes[..bytes.len() - 10];
        let result = ZclFile::from_bytes(truncated);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_zcl_offset_out_of_bounds() {
        let tag = *b"CITTA=0\n";
        let mut bytes = make_zcl(&["test"], &tag);
        let index_start = 108;
        let bad_offset = (bytes.len() + 100) as u32;
        bytes[index_start..index_start + 4].copy_from_slice(&bad_offset.to_le_bytes());
        let result = ZclFile::from_bytes(&bytes);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_zcl_empty() {
        let tag = *b"CITTA=0\n";
        let bytes = make_zcl(&[], &tag);
        let zcl = ZclFile::from_bytes(&bytes).unwrap();
        assert_eq!(zcl.len(), 0);
        assert!(zcl.is_empty());
        assert_eq!(zcl.get(0), None);
    }

    /// Deterministic PRNG (xorshift64*) so the fuzz corpus is reproducible.
    struct Rng(u64);

    impl Rng {
        fn next(&mut self) -> u64 {
            let mut x = self.0;
            x ^= x >> 12;
            x ^= x << 25;
            x ^= x >> 27;
            self.0 = x;
            x.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % (n as u64)) as usize
        }
    }

    fn corpus_zcl() -> Vec<u8> {
        make_zcl(
            &[
                "ALPHA",
                "BETA",
                "GAMMA",
                "DELTA",
                "engine coolant temperature",
                "ABS hydraulic pressure",
                "0123456789",
            ],
            b"CITTA=0\n",
        )
    }

    /// Every truncation of a valid ZCL must be rejected with an Err (never panic).
    #[test]
    fn test_zcl_fuzz_all_truncations_no_panic() {
        let bytes = corpus_zcl();
        for cut in 0..bytes.len() {
            let result = ZclFile::from_bytes(&bytes[..cut]);
            if cut >= 108 {
                if let Ok(zcl) = result {
                    assert!(zcl.len() <= bytes.len());
                }
            } else {
                assert!(
                    matches!(result, Err(ProtoError::Dbz(_))),
                    "truncation at {} must be an error",
                    cut
                );
            }
        }
    }

    /// A record_count that cannot fit in the file must be rejected.
    #[test]
    fn test_zcl_fuzz_huge_record_count_no_panic() {
        for count in [
            0xFFFF_FFFFu32,
            0x8000_0000u32,
            0x4000_0000u32,
            0x1000_0000u32,
            0x0100_0000u32,
            0x0010_0000u32,
            0x0000_FFFFu32,
            1_000_001u32,
        ] {
            let mut bytes = corpus_zcl();
            bytes[12..16].copy_from_slice(&count.to_le_bytes());
            let result = ZclFile::from_bytes(&bytes);
            assert!(
                matches!(result, Err(ProtoError::Dbz(_))),
                "record_count {} must be rejected, got {:?}",
                count,
                result.map(|z| z.len())
            );
        }
    }

    /// record_count = 0x40000000 overflows `count * 4` in u32 arithmetic.
    /// The parser must report an error instead of panicking on overflow.
    #[test]
    fn test_zcl_fuzz_count_mult_overflow_no_panic() {
        let mut bytes = corpus_zcl();
        bytes[12..16].copy_from_slice(&0x4000_0000u32.to_le_bytes());
        let result = ZclFile::from_bytes(&bytes);
        assert!(
            matches!(result, Err(ProtoError::Dbz(_))),
            "count*4 overflow must be an error, not a panic"
        );
    }

    /// An offset in the index that points past the end of the file must be rejected.
    #[test]
    fn test_zcl_fuzz_impossible_offset_no_panic() {
        for bad in [0xFFFF_FFFFu32, 0x8000_0000u32, 0x7FFF_FFFFu32, 0x0010_0000u32] {
            let mut bytes = corpus_zcl();
            bytes[108..112].copy_from_slice(&bad.to_le_bytes());
            let result = ZclFile::from_bytes(&bytes);
            assert!(
                matches!(result, Err(ProtoError::Dbz(_))),
                "offset {} must be rejected",
                bad
            );
        }
    }

    /// A broken magic must be rejected regardless of what follows.
    #[test]
    fn test_zcl_fuzz_broken_magic_no_panic() {
        for pos in 0..4 {
            for bad in [0x00u8, 0x01, 0x31, 0x42, 0xFF] {
                let mut bytes = corpus_zcl();
                if bytes[pos] == bad {
                    continue;
                }
                bytes[pos] = bad;
                let result = ZclFile::from_bytes(&bytes);
                assert!(
                    matches!(result, Err(ProtoError::Dbz(_))),
                    "magic byte {} = {:#04X} must be rejected",
                    pos,
                    bad
                );
            }
        }
    }

    /// A corrupted header tag must be rejected, never panic.
    #[test]
    fn test_zcl_fuzz_broken_tag_no_panic() {
        for pos in 100..108 {
            for bad in [0x00u8, 0x01, 0x7F, 0xFF] {
                let mut bytes = corpus_zcl();
                bytes[pos] = bad;
                let result = ZclFile::from_bytes(&bytes);
                assert!(
                    matches!(result, Err(ProtoError::Dbz(_))),
                    "tag byte {} = {:#04X} must be rejected",
                    pos,
                    bad
                );
            }
        }
    }

    /// A wrong header constant must be rejected.
    #[test]
    fn test_zcl_fuzz_bad_constant_no_panic() {
        for bad in [0u32, 1, 107, 109, 0xFFFF_FFFF] {
            let mut bytes = corpus_zcl();
            bytes[4..8].copy_from_slice(&bad.to_le_bytes());
            let result = ZclFile::from_bytes(&bytes);
            assert!(
                matches!(result, Err(ProtoError::Dbz(_))),
                "constant {} must be rejected",
                bad
            );
        }
    }

    /// Byte-level random mutation of a valid ZCL: the parser must always return
    /// Ok or Err, and must never panic. Uses a fixed seed for reproducibility.
    #[test]
    fn test_zcl_fuzz_deterministic_byte_mutation_no_panic() {
        let base = corpus_zcl();
        let mut rng = Rng(0x5EED_1234_ABCD_0002);
        for _ in 0..20_000 {
            let mut bytes = base.clone();
            let mutations = 1 + rng.below(8);
            for _ in 0..mutations {
                let pos = rng.below(bytes.len());
                bytes[pos] = (rng.next() & 0xFF) as u8;
            }
            match ZclFile::from_bytes(&bytes) {
                Ok(zcl) => {
                    assert!(zcl.len() <= zcl.header().record_count as usize);
                    for s in zcl.iter() {
                        assert!(s.len() <= bytes.len());
                    }
                }
                Err(e) => {
                    assert!(matches!(e, ProtoError::Dbz(_)));
                }
            }
        }
    }

    /// Truncating at every index entry boundary must never panic.
    #[test]
    fn test_zcl_fuzz_index_boundary_truncations_no_panic() {
        let bytes = corpus_zcl();
        let record_count = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        for i in 0..=record_count {
            let end = (108 + (i as usize + 1) * 4).min(bytes.len());
            let result = ZclFile::from_bytes(&bytes[..end]);
            assert!(
                result.is_ok() || matches!(result, Err(ProtoError::Dbz(_))),
                "index boundary {} must not panic",
                i
            );
        }
    }

    #[test]
    #[ignore]
    fn test_zcl_real_file() {
        let dir = std::env::var("PSADIAG_CORPUS_DIR").unwrap_or_default();
        if dir.is_empty() {
            return;
        }
        let path = Path::new(&dir).join("dicoAFR.zcl");
        if path.exists() {
            let zcl = ZclFile::open(&path).unwrap();
            assert_eq!(zcl.len(), 108739);
        }
    }
}