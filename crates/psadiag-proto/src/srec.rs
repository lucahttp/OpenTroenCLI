use crate::crc::crc16_x25;
use crate::error::ProtoError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SRecord {
    pub record_type: char,
    pub address: u32,
    pub data: Vec<u8>,
    pub byte_count: u8,
}

impl SRecord {
    pub fn parse(line: &str) -> Result<Self, ProtoError> {
        let line = line.trim();
        if !line.starts_with('S') {
            return Err(ProtoError::Srec("line does not start with S".into()));
        }
        if line.len() < 10 {
            return Err(ProtoError::Srec("line too short".into()));
        }

        let record_type = line.chars().nth(1).ok_or(ProtoError::Srec("missing record type".into()))?;
        let byte_count = u8::from_str_radix(&line[2..4], 16).map_err(|e| ProtoError::Srec(e.to_string()))?;

        let addr_len = match record_type {
            '0' | '1' | '9' => 2,
            '2' | '8' => 3,
            '3' | '7' => 4,
            '5' | '6' => 2,
            _ => return Err(ProtoError::Srec(format!("unknown record type: {}", record_type))),
        };

        let addr_start = 4;
        let addr_end = addr_start + addr_len * 2;
        let address = u32::from_str_radix(&line[addr_start..addr_end], 16)
            .map_err(|e| ProtoError::Srec(e.to_string()))?;

        let data_start = addr_end;
        let data_end = data_start + (byte_count as usize - addr_len - 1) * 2;
        if data_end > line.len() {
            return Err(ProtoError::Srec("data extends beyond line".into()));
        }
        // Also need 2 chars for checksum
        if data_end + 2 > line.len() {
            return Err(ProtoError::Srec("line truncated, missing checksum".into()));
        }

        let mut data = Vec::new();
        for i in (data_start..data_end).step_by(2) {
            let byte = u8::from_str_radix(&line[i..i + 2], 16)
                .map_err(|e| ProtoError::Srec(e.to_string()))?;
            data.push(byte);
        }

        let checksum = u8::from_str_radix(&line[data_end..data_end + 2], 16)
            .map_err(|e| ProtoError::Srec(e.to_string()))?;

        let mut sum = byte_count;
        for i in (4..data_end).step_by(2) {
            let byte = u8::from_str_radix(&line[i..i + 2], 16).unwrap();
            sum = sum.wrapping_add(byte);
        }
        sum = (!sum) & 0xFF;
        if sum != checksum {
            return Err(ProtoError::Srec(format!("checksum mismatch: expected {:02X}, got {:02X}", sum, checksum)));
        }

        Ok(SRecord {
            record_type,
            address,
            data,
            byte_count,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalUlpMetadata {
    pub file_type: String,
    pub part_number: String,
    pub software_version: String,
    pub supplier: String,
    pub date: String,
    pub vehicle: String,
    pub engine: String,
    pub checksum: u16,
    pub data_records: Vec<SRecord>,
    pub s0_data: Vec<u8>,
    pub s7_address: u32,
    pub s8_address: u32,
    pub s9_address: u32,
}

impl CalUlpMetadata {
    pub fn parse(file_data: &str) -> Result<Self, ProtoError> {
        let mut data_records = Vec::new();
        let mut s0_data = Vec::new();
        let mut s7_address = 0u32;
        let mut s8_address = 0u32;
        let mut s9_address = 0u32;
        let mut file_type = String::new();
        let mut part_number = String::new();
        let mut software_version = String::new();
        let mut supplier = String::new();
        let mut date = String::new();
        let mut vehicle = String::new();
        let mut engine = String::new();
        let mut checksum = 0u16;

        for line in file_data.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let record = SRecord::parse(line)?;
            match record.record_type {
                '0' => {
                    s0_data = record.data;
                    if s0_data.len() >= 20 {
                        file_type = String::from_utf8_lossy(&s0_data[0..20]).trim_end_matches('\0').trim_end().to_string();
                    }
                }
                '1' | '2' | '3' => {
                    data_records.push(record);
                }
                '7' => {
                    s7_address = record.address;
                }
                '8' => {
                    s8_address = record.address;
                }
                '9' => {
                    s9_address = record.address;
                }
                '5' | '6' => {
                }
                _ => {}
            }
        }

        if !s0_data.is_empty() {
            let parse_field = |start: usize, len: usize| -> String {
                if s0_data.len() >= start + len {
                    String::from_utf8_lossy(&s0_data[start..start + len]).trim_end_matches('\0').trim_end().to_string()
                } else {
                    String::new()
                }
            };

            if s0_data.len() >= 20 {
                part_number = parse_field(20, 20);
            }
            if s0_data.len() >= 40 {
                software_version = parse_field(40, 20);
            }
            if s0_data.len() >= 60 {
                supplier = parse_field(60, 20);
            }
            if s0_data.len() >= 80 {
                date = parse_field(80, 20);
            }
            if s0_data.len() >= 100 {
                vehicle = parse_field(100, 20);
            }
            if s0_data.len() >= 120 {
                engine = parse_field(120, 20);
            }
            if s0_data.len() >= 142 {
                checksum = u16::from_be_bytes([s0_data[140], s0_data[141]]);
            }
        }

        Ok(CalUlpMetadata {
            file_type,
            part_number,
            software_version,
            supplier,
            date,
            vehicle,
            engine,
            checksum,
            data_records,
            s0_data,
            s7_address,
            s8_address,
            s9_address,
        })
    }

    pub fn generate_flash_frames(&self) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        let mut seq = 1u8;

        for record in &self.data_records {
            let chunk_data = record.data.clone();
            for chunk in chunk_data.chunks(256) {
                let mut frame = Vec::with_capacity(262);
                frame.push(0x36);
                frame.push(seq);
                frame.extend_from_slice(&record.address.to_be_bytes());
                frame.push(chunk.len() as u8);
                frame.extend_from_slice(chunk);
                let crc = crc16_x25(&frame);
                frame.extend_from_slice(&crc);
                frames.push(frame);
                seq = seq.wrapping_add(1);
            }
        }

        frames
    }

    pub fn generate_zi_frame(&self) -> Vec<u8> {
        let mut zi_data = self.s0_data.clone();
        let crc1 = crc16_x25(&zi_data);
        zi_data.extend_from_slice(&crc1);
        let crc2 = crc16_x25(&zi_data);

        let mut frame = Vec::new();
        frame.push(0x36);
        frame.push(0x01);
        frame.extend_from_slice(&zi_data);
        frame.extend_from_slice(&crc2);
        frame
    }
}

pub fn parse_srec_file(content: &str) -> Result<Vec<SRecord>, ProtoError> {
    let mut records = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        records.push(SRecord::parse(line)?);
    }
    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_s1_record() {
        let line = "S1130000283F0A000000000000000000000000007B";
        let record = SRecord::parse(line).unwrap();
        assert_eq!(record.record_type, '1');
        assert_eq!(record.address, 0x0000);
        assert_eq!(record.data.len(), 16);
    }

    #[test]
    fn test_parse_s3_record() {
        let line = "S31500000000283F0A0000000000000000000000000079";
        let record = SRecord::parse(line).unwrap();
        assert_eq!(record.record_type, '3');
        assert_eq!(record.address, 0x00000000);
        assert_eq!(record.data.len(), 16);
    }

    #[test]
    fn test_parse_s0_record() {
        let line = "S011000048454C4C4F20574F524C44000000D2";
        let record = SRecord::parse(line).unwrap();
        assert_eq!(record.record_type, '0');
        assert_eq!(record.address, 0x0000);
        assert_eq!(&record.data, b"HELLO WORLD\0\0\0");
    }

    #[test]
    fn test_parse_s7_record() {
        let line = "S70500000000FA";
        let record = SRecord::parse(line).unwrap();
        assert_eq!(record.record_type, '7');
        assert_eq!(record.address, 0x00000000);
    }

    #[test]
    fn test_checksum_validation() {
        let line = "S1130000283F0A000000000000000000000000007B";
        let record = SRecord::parse(line).unwrap();
        assert_eq!(record.data.len(), 16);
    }

    #[test]
    fn test_calulp_metadata_parse() {
        let content = r#"S091000043414C2046494C45202020202020202020202020504152543132332020202020202020202020202056312E3020202020202020202020202020202020535550504C494552202020202020202020202020323032343031303120202020202020202020202056454849434C4520202020202020202020202020454E47494E452020202020202020202020202020123432
S1130000283F0A000000000000000000000000007B
S70500000000FA
S9030000FC"#;
        let metadata = CalUlpMetadata::parse(content).unwrap();
        assert_eq!(metadata.file_type, "CAL FILE");
        assert_eq!(metadata.part_number, "PART123");
        assert_eq!(metadata.software_version, "V1.0");
        assert_eq!(metadata.supplier, "SUPPLIER");
        assert_eq!(metadata.date, "20240101");
        assert_eq!(metadata.vehicle, "VEHICLE");
        assert_eq!(metadata.engine, "ENGINE");
        assert_eq!(metadata.checksum, 0x1234);
        assert_eq!(metadata.data_records.len(), 1);
        assert_eq!(metadata.s7_address, 0);
        assert_eq!(metadata.s9_address, 0);
    }

    #[test]
    fn test_generate_flash_frames() {
        let content = r#"S091000043414C2046494C45202020202020202020202020504152543132332020202020202020202020202056312E3020202020202020202020202020202020535550504C494552202020202020202020202020323032343031303120202020202020202020202056454849434C4520202020202020202020202020454E47494E452020202020202020202020202020123432
S1130000283F0A000000000000000000000000007B
S70500000000FA
S9030000FC"#;
        let metadata = CalUlpMetadata::parse(content).unwrap();
        let frames = metadata.generate_flash_frames();
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0][0], 0x36);
        assert_eq!(frames[0][1], 1);
        assert_eq!(frames[0].len(), 25);
    }

    /// S-record with wrong checksum must be rejected.
    #[test]
    fn test_srec_bad_checksum_rejected() {
        // Valid: S1130000283F0A000000000000000000000000007B
        // Last byte 0x7B is checksum. Change it to 0x7C -> invalid.
        let bad = "S1130000283F0A000000000000000000000000007C";
        let result = SRecord::parse(bad);
        assert!(matches!(result, Err(ProtoError::Srec(_))));
    }

    /// S-record with wrong byte-count (length field) must be rejected.
    #[test]
    fn test_srec_bad_byte_count_rejected() {
        // S1 13 = 19 bytes expected, but we give fewer data bytes.
        let bad = "S1130000283F0A000000000000000000000000007B";
        // Actually this is valid. Let's make one with wrong count:
        // S1 10 = 16 bytes expected, but we provide 17 data bytes
        let bad2 = "S1100000283F0A000000000000000000000000007B";
        let result = SRecord::parse(bad2);
        assert!(matches!(result, Err(ProtoError::Srec(_))));
    }

    /// S-record with address overflow (S1 16-bit, S2 24-bit, S3 32-bit) must be rejected.
    #[test]
    fn test_srec_address_overflow_rejected() {
        // S1 address is 16-bit. This has 24-bit address (6 hex chars).
        let bad = "S113000000283F0A000000000000000000007B"; // 000000 = 24 bits
        let result = SRecord::parse(bad);
        assert!(matches!(result, Err(ProtoError::Srec(_))));

        // S2 address is 24-bit. This has 32-bit address.
        let bad2 = "S21500000000283F0A0000000000000000000079";
        let result2 = SRecord::parse(bad2);
        assert!(matches!(result2, Err(ProtoError::Srec(_))));
    }

    /// Unknown record type must be rejected.
    #[test]
    fn test_srec_unknown_type_rejected() {
        let bad = "SX130000283F0A000000000000000000000000007B"; // SX not standard
        let result = SRecord::parse(bad);
        assert!(matches!(result, Err(ProtoError::Srec(_))));
    }

    /// S-record with non-hex characters must be rejected.
    #[test]
    fn test_srec_non_hex_rejected() {
        let bad = "S1130000283F0A000000000000000000000000007G"; // G not hex
        let result = SRecord::parse(bad);
        assert!(matches!(result, Err(ProtoError::Srec(_))));
    }

    /// Truncated S-record must be rejected.
    #[test]
    fn test_srec_truncated_rejected() {
        let bad = "S1130000283F0A00000000000000000000000000"; // missing checksum
        let result = SRecord::parse(bad);
        assert!(matches!(result, Err(ProtoError::Srec(_))));
    }

    /// Empty line is skipped (not an error).
    #[test]
    fn test_srec_empty_line_skipped() {
        let content = "\nS1130000283F0A000000000000000000000000007B\n\n";
        let records = parse_srec_file(content).unwrap();
        assert_eq!(records.len(), 1);
    }

    /// Line with only whitespace is skipped.
    #[test]
    fn test_srec_whitespace_only_skipped() {
        let content = "   \t  \nS1130000283F0A000000000000000000000000007B";
        let records = parse_srec_file(content).unwrap();
        assert_eq!(records.len(), 1);
    }

    /// CAL/ULP metadata with corrupted header must be rejected.
    #[test]
    fn test_calulp_bad_header_rejected() {
        let content = r#"S091000043414C2046494C45202020202020202020202020504152543132332020202020202020202020202056312E3020202020202020202020202020202020535550504C494552202020202020202020202020323032343031303120202020202020202020202056454849434C4520202020202020202020202020454E47494E452020202020202020202020202020123432
S1130000283F0A000000000000000000000000007B
S70500000000FA
S9030000FC"#;
        // Corrupt the S0 header checksum
        let bad = content.replace("123432", "123433");
        let result = CalUlpMetadata::parse(&bad);
        assert!(matches!(result, Err(ProtoError::Srec(_))));
    }

    /// CAL/ULP metadata without S0 is accepted (fields empty).
    #[test]
    fn test_calulp_missing_s0_accepted() {
        let content = r#"S1130000283F0A000000000000000000000000007B
S70500000000FA
S9030000FC"#;
        let metadata = CalUlpMetadata::parse(content).unwrap();
        assert_eq!(metadata.file_type, "");
        assert_eq!(metadata.part_number, "");
        assert_eq!(metadata.data_records.len(), 1);
    }

    /// CAL/ULP metadata with wrong S0 length must be rejected.
    #[test]
    fn test_calulp_bad_s0_length_rejected() {
        let content = r#"S090000043414C2046494C45202020202020202020202020504152543132332020202020202020202020202056312E3020202020202020202020202020202020535550504C494552202020202020202020202020323032343031303120202020202020202020202056454849434C4520202020202020202020202020454E47494E452020202020202020202020202020123432
S1130000283F0A000000000000000000000000007B
S70500000000FA
S9030000FC"#; // S0 length 90 instead of 91
        let result = CalUlpMetadata::parse(content);
        assert!(matches!(result, Err(ProtoError::Srec(_))));
    }
}