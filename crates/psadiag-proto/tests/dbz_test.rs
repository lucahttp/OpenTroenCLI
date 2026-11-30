use psadiag_proto::{DbzFile, ZclFile};
use std::path::Path;

#[test]
fn test_dbz_synthetic_roundtrip() {
    let strings = ["hello", "world", "test", "café", "naïve", "résumé"];
    let dbz = make_dbz(&strings);

    assert_eq!(dbz.len(), strings.len());
    assert_eq!(dbz.header().record_count, strings.len() as u32);

    for (i, s) in strings.iter().enumerate() {
        assert_eq!(dbz.get(i), Some(*s), "mismatch at index {}", i);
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
fn test_dbz_empty() {
    let dbz = make_dbz(&[]);
    assert_eq!(dbz.len(), 0);
    assert!(dbz.is_empty());
    assert_eq!(dbz.get(0), None);
}

#[test]
fn test_dbz_invalid_magic() {
    let mut bytes = make_dbz_bytes(&["test"]);
    bytes[0] = 0xFF;
    let result = DbzFile::from_bytes(&bytes);
    assert!(matches!(result, Err(psadiag_proto::ProtoError::Dbz(_))));
}

#[test]
fn test_dbz_truncated() {
    let bytes = make_dbz_bytes(&["test", "hello"]);
    let truncated = &bytes[..bytes.len() - 10];
    let result = DbzFile::from_bytes(truncated);
    assert!(matches!(result, Err(psadiag_proto::ProtoError::Dbz(_))));
}

#[test]
fn test_dbz_offset_out_of_bounds() {
    let mut bytes = make_dbz_bytes(&["test"]);
    let index_start = 100;
    let bad_offset = (bytes.len() + 100) as u32;
    bytes[index_start..index_start + 4].copy_from_slice(&bad_offset.to_le_bytes());
    let result = DbzFile::from_bytes(&bytes);
    assert!(matches!(result, Err(psadiag_proto::ProtoError::Dbz(_))));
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

#[test]
fn test_zcl_synthetic_roundtrip() {
    let strings = ["hello", "world", "test", "café", "naïve", "résumé"];
    let zcl = make_zcl(&strings);

    assert_eq!(zcl.len(), strings.len());
    assert_eq!(zcl.header().record_count, strings.len() as u32);
    assert_eq!(zcl.header().magic, [0x31, 0x42, 0x31, 0x42]);
    assert_eq!(zcl.header().constant, 108);
    assert_eq!(zcl.header().data_start, 108 + strings.len() as u32 * 4);

    for (i, s) in strings.iter().enumerate() {
        assert_eq!(zcl.get(i), Some(*s), "mismatch at index {}", i);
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
fn test_zcl_empty() {
    let zcl = make_zcl(&[]);
    assert_eq!(zcl.len(), 0);
    assert!(zcl.is_empty());
    assert_eq!(zcl.get(0), None);
}

#[test]
fn test_zcl_invalid_magic() {
    let mut bytes = make_zcl_bytes(&["test"]);
    bytes[0] = 0xFF;
    let result = ZclFile::from_bytes(&bytes);
    assert!(matches!(result, Err(psadiag_proto::ProtoError::Dbz(_))));
}

#[test]
fn test_zcl_invalid_constant() {
    let mut bytes = make_zcl_bytes(&["test"]);
    bytes[4..8].copy_from_slice(&99u32.to_le_bytes());
    let result = ZclFile::from_bytes(&bytes);
    assert!(matches!(result, Err(psadiag_proto::ProtoError::Dbz(_))));
}

#[test]
fn test_zcl_missing_header_string() {
    let mut bytes = make_zcl_bytes(&["test"]);
    bytes[100] = 0xFF;
    let result = ZclFile::from_bytes(&bytes);
    assert!(matches!(result, Err(psadiag_proto::ProtoError::Dbz(_))));
}

#[test]
fn test_zcl_data_start_mismatch() {
    let mut bytes = make_zcl_bytes(&["test", "hello"]);
    bytes[8..12].copy_from_slice(&999u32.to_le_bytes());
    let result = ZclFile::from_bytes(&bytes);
    assert!(matches!(result, Err(psadiag_proto::ProtoError::Dbz(_))));
}

#[test]
fn test_zcl_truncated() {
    let bytes = make_zcl_bytes(&["test", "hello"]);
    let truncated = &bytes[..bytes.len() - 10];
    let result = ZclFile::from_bytes(truncated);
    assert!(matches!(result, Err(psadiag_proto::ProtoError::Dbz(_))));
}

#[test]
fn test_zcl_offset_out_of_bounds() {
    let mut bytes = make_zcl_bytes(&["test"]);
    let index_start = 108;
    let bad_offset = (bytes.len() + 100) as u32;
    bytes[index_start..index_start + 4].copy_from_slice(&bad_offset.to_le_bytes());
    let result = ZclFile::from_bytes(&bytes);
    assert!(matches!(result, Err(psadiag_proto::ProtoError::Dbz(_))));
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

fn make_dbz(strings: &[&str]) -> DbzFile {
    DbzFile::from_bytes(&make_dbz_bytes(strings)).unwrap()
}

fn make_dbz_bytes(strings: &[&str]) -> Vec<u8> {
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
    buf.extend_from_slice(&[0x42, 0x13, 0x42, 0x13]);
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

fn make_zcl(strings: &[&str]) -> ZclFile {
    ZclFile::from_bytes(&make_zcl_bytes(strings)).unwrap()
}

fn make_zcl_bytes(strings: &[&str]) -> Vec<u8> {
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
    buf.extend_from_slice(&[0x31, 0x42, 0x31, 0x42]);
    buf.extend_from_slice(&108u32.to_le_bytes());
    buf.extend_from_slice(&data_start.to_le_bytes());
    buf.extend_from_slice(&record_count.to_le_bytes());
    buf.resize(108, 0);
    buf[100..108].copy_from_slice(b"CITTA=0\n");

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