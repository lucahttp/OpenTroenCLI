use crate::error::ProtoError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbzRecord {
    pub offset: u32,
    pub length: u32,
    pub data: Vec<u8>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbzFile {
    pub magic: [u8; 4],
    pub header_size: u32,
    pub data_offset: u32,
    pub record_count: u32,
    pub field16: u32,
    pub index_offset: u32,
    pub records: Vec<DbzRecord>,
}

impl DbzFile {
    pub fn parse(data: &[u8]) -> Result<Self, ProtoError> {
        if data.len() < 20 {
            return Err(ProtoError::Dbz("file too small for DBZ header".into()));
        }

        let mut magic = [0u8; 4];
        magic.copy_from_slice(&data[0..4]);

        let header_size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        let data_offset = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        let record_count = u32::from_le_bytes([data[12], data[13], data[14], data[15]]);
        let field16 = u32::from_le_bytes([data[16], data[17], data[18], data[19]]);

        let index_offset = header_size;
        let index_end = index_offset + record_count * 4;

        if data.len() < index_end as usize {
            return Err(ProtoError::Dbz("index extends beyond file".into()));
        }

        let mut offsets = Vec::with_capacity(record_count as usize + 1);
        for i in 0..=record_count {
            let off = index_offset + i * 4;
            if off + 4 > data.len() as u32 {
                return Err(ProtoError::Dbz("index entry out of bounds".into()));
            }
            let val = u32::from_le_bytes([
                data[off as usize],
                data[(off + 1) as usize],
                data[(off + 2) as usize],
                data[(off + 3) as usize],
            ]);
            offsets.push(val);
        }

        if offsets[0] != data_offset {
            return Err(ProtoError::Dbz("first offset doesn't match data_offset".into()));
        }

        let mut records = Vec::new();
        for i in 0..record_count as usize {
            let start = offsets[i] as usize;
            let end = offsets[i + 1] as usize;
            if start > data.len() || end > data.len() || start > end {
                return Err(ProtoError::Dbz(format!("record {} bounds invalid: {}..{}", i, start, end)));
            }
            let record_data = &data[start..end];
            let text = String::from_utf8_lossy(record_data).trim_end_matches('\0').to_string();
            records.push(DbzRecord {
                offset: offsets[i],
                length: (end - start) as u32,
                data: record_data.to_vec(),
                text,
            });
        }

        Ok(DbzFile {
            magic,
            header_size,
            data_offset,
            record_count,
            field16,
            index_offset,
            records,
        })
    }

    pub fn parse_file(path: &str) -> Result<Self, ProtoError> {
        let data = std::fs::read(path).map_err(|e| ProtoError::Dbz(e.to_string()))?;
        Self::parse(&data)
    }

    pub fn get_record(&self, index: usize) -> Option<&DbzRecord> {
        self.records.get(index)
    }

    pub fn find_records(&self, query: &str) -> Vec<&DbzRecord> {
        self.records.iter()
            .filter(|r| r.text.to_lowercase().contains(&query.to_lowercase()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dbz_header_parsing() {
        let mut data = Vec::new();
        data.extend_from_slice(b"DBZ1");
        data.extend_from_slice(&20u32.to_le_bytes());
        data.extend_from_slice(&100u32.to_le_bytes());
        data.extend_from_slice(&3u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());

        data.extend_from_slice(&100u32.to_le_bytes());
        data.extend_from_slice(&120u32.to_le_bytes());
        data.extend_from_slice(&140u32.to_le_bytes());
        data.extend_from_slice(&160u32.to_le_bytes());

        data.resize(160, 0);
        data[100..108].copy_from_slice(b"RECORD1\0");
        data[120..128].copy_from_slice(b"RECORD2\0");
        data[140..148].copy_from_slice(b"RECORD3\0");

        let dbz = DbzFile::parse(&data).unwrap();
        assert_eq!(dbz.magic, *b"DBZ1");
        assert_eq!(dbz.header_size, 20);
        assert_eq!(dbz.data_offset, 100);
        assert_eq!(dbz.record_count, 3);
        assert_eq!(dbz.records.len(), 3);
        assert_eq!(dbz.records[0].text, "RECORD1");
        assert_eq!(dbz.records[1].text, "RECORD2");
        assert_eq!(dbz.records[2].text, "RECORD3");
    }

    #[test]
    fn test_dbz_invalid_magic() {
        let mut data = Vec::new();
        data.extend_from_slice(b"XXXX");
        data.extend_from_slice(&20u32.to_le_bytes());
        data.extend_from_slice(&100u32.to_le_bytes());
        data.extend_from_slice(&3u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        let result = DbzFile::parse(&data);
        assert!(result.is_err());
    }

    #[test]
    fn test_dbz_bounds_check() {
        let mut data = Vec::new();
        data.extend_from_slice(b"DBZ1");
        data.extend_from_slice(&20u32.to_le_bytes());
        data.extend_from_slice(&100u32.to_le_bytes());
        data.extend_from_slice(&3u32.to_le_bytes());
        data.extend_from_slice(&0u32.to_le_bytes());
        let result = DbzFile::parse(&data);
        assert!(result.is_err());
    }
}