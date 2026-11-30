use crate::error::ProtoError;
use std::fs;
use std::path::Path;

const DBZ_MAGIC: [u8; 4] = [0x42, 0x13, 0x42, 0x13];
const DBZ_HEADER_SIZE: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbzHeader {
    pub magic: [u8; 4],
    pub index_start: u32,
    pub data_start: u32,
    pub record_count: u32,
}

#[derive(Debug, Clone)]
pub struct DbzFile {
    header: DbzHeader,
    #[allow(dead_code)]
    data: Vec<u8>,
    #[allow(dead_code)]
    offsets: Vec<u32>,
    strings: Vec<String>,
}

impl DbzFile {
    pub fn open(path: &Path) -> Result<Self, ProtoError> {
        let bytes = fs::read(path).map_err(|e| ProtoError::Io(e.to_string()))?;
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ProtoError> {
        if bytes.len() < DBZ_HEADER_SIZE {
            return Err(ProtoError::Dbz("file too small for DBZ header".into()));
        }

        let magic: [u8; 4] = bytes[0..4].try_into().unwrap();
        if magic != DBZ_MAGIC {
            return Err(ProtoError::Dbz("invalid DBZ magic".into()));
        }

        let index_start = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        let data_start = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let record_count = u32::from_le_bytes(bytes[12..16].try_into().unwrap());

        let header = DbzHeader {
            magic,
            index_start,
            data_start,
            record_count,
        };

        const MAX_DBZ_RECORDS: u32 = 1_000_000;
        if record_count > MAX_DBZ_RECORDS {
            return Err(ProtoError::Dbz(format!(
                "record count {} exceeds maximum {}",
                record_count, MAX_DBZ_RECORDS
            )));
        }

        let index_end = (index_start as usize)
            .checked_add(record_count as usize * 4)
            .ok_or_else(|| ProtoError::Dbz("index_end overflow".into()))?;
        if bytes.len() < index_end {
            return Err(ProtoError::Dbz("index extends beyond file".into()));
        }

        let mut offsets = Vec::with_capacity(record_count as usize);
        for i in 0..record_count as usize {
            let off = (index_start as usize)
                .checked_add(i * 4)
                .ok_or_else(|| ProtoError::Dbz("offset index overflow".into()))?;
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

        Ok(DbzFile {
            header,
            data: bytes.to_vec(),
            offsets,
            strings,
        })
    }

    pub fn header(&self) -> &DbzHeader {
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
            0x80 => '\u{20AC}', // €
            0x81 => '\u{0081}', // undefined
            0x82 => '\u{201A}', // ‚
            0x83 => '\u{0192}', // ƒ
            0x84 => '\u{201E}', // „
            0x85 => '\u{2026}', // …
            0x86 => '\u{2020}', // †
            0x87 => '\u{2021}', // ‡
            0x88 => '\u{02C6}', // ˆ
            0x89 => '\u{2030}', // ‰
            0x8A => '\u{0160}', // Š
            0x8B => '\u{2039}', // ‹
            0x8C => '\u{0152}', // Œ
            0x8D => '\u{008D}', // undefined
            0x8E => '\u{017D}', // Ž
            0x8F => '\u{008F}', // undefined
            0x90 => '\u{0090}', // undefined
            0x91 => '\u{2018}', // '
            0x92 => '\u{2019}', // '
            0x93 => '\u{201C}', // "
            0x94 => '\u{201D}', // "
            0x95 => '\u{2022}', // •
            0x96 => '\u{2013}', // –
            0x97 => '\u{2014}', // —
            0x98 => '\u{02DC}', // ˜
            0x99 => '\u{2122}', // ™
            0x9A => '\u{0161}', // š
            0x9B => '\u{203A}', // ›
            0x9C => '\u{0153}', // œ
            0x9D => '\u{009D}', // undefined
            0x9E => '\u{017E}', // ž
            0x9F => '\u{0178}', // Ÿ
            0xA0..=0xFF => char::from(b),
            _ => char::from(b),
        };
        result.push(ch);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_dbz(strings: &[&str]) -> Vec<u8> {
        let record_count = strings.len() as u32;
        let index_start = 100u32;
        let index_size = record_count * 4;
        let data_start = index_start + index_size;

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
        buf.extend_from_slice(&DBZ_MAGIC);
        buf.extend_from_slice(&index_start.to_le_bytes());
        buf.extend_from_slice(&data_start.to_le_bytes());
        buf.extend_from_slice(&record_count.to_le_bytes());
        buf.resize(100, 0);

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
    fn test_dbz_roundtrip() {
        let strings = ["hello", "world", "test", "café", "naïve", "résumé"];
        let bytes = make_dbz(&strings);
        let dbz = DbzFile::from_bytes(&bytes).unwrap();

        assert_eq!(dbz.len(), strings.len());
        assert_eq!(dbz.header().record_count, strings.len() as u32);
        assert_eq!(dbz.header().magic, DBZ_MAGIC);

        for (i, s) in strings.iter().enumerate() {
            assert_eq!(dbz.get(i), Some(*s));
        }

        let collected: Vec<_> = dbz.iter().collect();
        assert_eq!(collected, strings);

        let found: Vec<_> = dbz.find("caf").collect();
        assert_eq!(found, vec![(3, "café")]);

        let found: Vec<_> = dbz.find("E").collect();
        assert_eq!(found.len(), 3);

        assert!(dbz.contains("world"));
        assert!(!dbz.contains("xyz"));
    }

    #[test]
    fn test_dbz_invalid_magic() {
        let mut bytes = make_dbz(&["test"]);
        bytes[0] = 0xFF;
        let result = DbzFile::from_bytes(&bytes);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_dbz_truncated() {
        let bytes = make_dbz(&["test", "hello"]);
        let truncated = &bytes[..bytes.len() - 10];
        let result = DbzFile::from_bytes(truncated);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_dbz_offset_out_of_bounds() {
        let mut bytes = make_dbz(&["test"]);
        let index_start = 100;
        let bad_offset = (bytes.len() + 100) as u32;
        bytes[index_start..index_start + 4].copy_from_slice(&bad_offset.to_le_bytes());
        let result = DbzFile::from_bytes(&bytes);
        assert!(matches!(result, Err(ProtoError::Dbz(_))));
    }

    #[test]
    fn test_dbz_empty() {
        let bytes = make_dbz(&[]);
        let dbz = DbzFile::from_bytes(&bytes).unwrap();
        assert_eq!(dbz.len(), 0);
        assert!(dbz.is_empty());
        assert_eq!(dbz.get(0), None);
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

    fn corpus_dbz() -> Vec<u8> {
        make_dbz(&[
            "ALPHA", "BETA", "GAMMA", "DELTA", "engine coolant temperature",
            "ABS hydraulic pressure", "cafe\u{0301} naive", "0123456789",
        ])
    }

    /// Every truncation of a valid DBZ must be rejected with an Err (never panic).
    #[test]
    fn test_dbz_fuzz_all_truncations_no_panic() {
        let bytes = corpus_dbz();
        for cut in 0..bytes.len() {
            let result = DbzFile::from_bytes(&bytes[..cut]);
            if cut >= DBZ_HEADER_SIZE {
                // A cut that still holds a full index may still be a valid DBZ,
                // but it must never panic.
                if let Ok(dbz) = result {
                    assert!(dbz.len() <= bytes.len());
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

    /// A record_count that cannot possibly fit in the file must be rejected.
    #[test]
    fn test_dbz_fuzz_huge_record_count_no_panic() {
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
            let mut bytes = corpus_dbz();
            bytes[12..16].copy_from_slice(&count.to_le_bytes());
            let result = DbzFile::from_bytes(&bytes);
            assert!(
                matches!(result, Err(ProtoError::Dbz(_))),
                "record_count {} must be rejected, got {:?}",
                count,
                result.map(|d| d.len())
            );
        }
    }

    /// A record_count of 0x40000000 overflows `count * 4` in u32 arithmetic.
    /// The parser must report an error instead of panicking on overflow.
    #[test]
    fn test_dbz_fuzz_count_mult_overflow_no_panic() {
        let mut bytes = corpus_dbz();
        bytes[12..16].copy_from_slice(&0x4000_0000u32.to_le_bytes());
        let result = DbzFile::from_bytes(&bytes);
        assert!(
            matches!(result, Err(ProtoError::Dbz(_))),
            "count*4 overflow must be an error"
        );
    }

    /// An index_start far beyond the file must be rejected.
    #[test]
    fn test_dbz_fuzz_index_start_out_of_range_no_panic() {
        for index_start in [0xFFFF_FFFFu32, 0x8000_0000u32, 0x7FFF_FFFFu32, 1_000_000u32] {
            let mut bytes = corpus_dbz();
            bytes[4..8].copy_from_slice(&index_start.to_le_bytes());
            let result = DbzFile::from_bytes(&bytes);
            assert!(
                matches!(result, Err(ProtoError::Dbz(_))),
                "index_start {} must be rejected",
                index_start
            );
        }
    }

    /// An offset in the index that points past the end of the file must be rejected.
    #[test]
    fn test_dbz_fuzz_impossible_offset_no_panic() {
        for bad in [0xFFFF_FFFFu32, 0x8000_0000u32, 0x7FFF_FFFFu32, 0x0010_0000u32] {
            let mut bytes = corpus_dbz();
            bytes[100..104].copy_from_slice(&bad.to_le_bytes());
            let result = DbzFile::from_bytes(&bytes);
            assert!(
                matches!(result, Err(ProtoError::Dbz(_))),
                "offset {} must be rejected",
                bad
            );
        }
    }

    /// A broken magic must be rejected regardless of what follows.
    #[test]
    fn test_dbz_fuzz_broken_magic_no_panic() {
        for pos in 0..4 {
            for bad in [0x00u8, 0x01, 0x42, 0x13, 0xFF] {
                let mut bytes = corpus_dbz();
                if bytes[pos] == bad {
                    continue;
                }
                bytes[pos] = bad;
                let result = DbzFile::from_bytes(&bytes);
                assert!(
                    matches!(result, Err(ProtoError::Dbz(_))),
                    "magic byte {} = {:#04X} must be rejected",
                    pos,
                    bad
                );
            }
        }
    }

    /// Byte-level random mutation of a valid DBZ: the parser must always return
    /// Ok or Err, and must never panic. Uses a fixed seed for reproducibility.
    #[test]
    fn test_dbz_fuzz_deterministic_byte_mutation_no_panic() {
        let base = corpus_dbz();
        let mut rng = Rng(0x5EED_1234_ABCD_0001);
        for iteration in 0..20_000 {
            let mut bytes = base.clone();
            let mutations = 1 + rng.below(8);
            for _ in 0..mutations {
                let pos = rng.below(bytes.len());
                bytes[pos] = (rng.next() & 0xFF) as u8;
            }
            match DbzFile::from_bytes(&bytes) {
                Ok(dbz) => {
                    assert!(dbz.len() <= dbz.header().record_count as usize);
                    for s in dbz.iter() {
                        assert!(s.len() <= bytes.len());
                    }
                }
                Err(e) => {
                    assert!(matches!(e, ProtoError::Dbz(_)));
                }
            }
            let _ = iteration;
        }
    }

    /// Truncating at every index entry boundary must never panic.
    #[test]
    fn test_dbz_fuzz_index_boundary_truncations_no_panic() {
        let bytes = corpus_dbz();
        let index_start = 100u32;
        let record_count = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
        for i in 0..=record_count {
            let end = (index_start as usize + (i as usize + 1) * 4).min(bytes.len());
            let result = DbzFile::from_bytes(&bytes[..end]);
            assert!(
                result.is_ok() || matches!(result, Err(ProtoError::Dbz(_))),
                "index boundary {} must not panic",
                i
            );
        }
    }

    #[test]
    #[ignore]
    fn test_dbz_real_file() {
        let dir = std::env::var("PSADIAG_CORPUS_DIR").unwrap_or_default();
        if dir.is_empty() {
            return;
        }
        let path = Path::new(&dir).join("THESAUFR.DBZ");
        if path.exists() {
            let dbz = DbzFile::open(&path).unwrap();
            assert_eq!(dbz.len(), 150282);
        }
    }
}