use crate::error::Result;
use csv;
use serde::{Deserialize, Serialize};
use serde_json;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneSnapshotRow {
    pub zone_id: String,
    pub value_hex: String,
    pub value_type: Option<String>,
    pub raw: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneDiff {
    pub zone_id: String,
    pub before: Option<String>,
    pub after: Option<String>,
    pub description: Option<String>,
}

fn read_csv_with_fallback(path: &Path) -> Result<Vec<Vec<String>>> {
    let bytes = std::fs::read(path)?;
    let content = match String::from_utf8(bytes.clone()) {
        Ok(s) => s,
        Err(_) => bytes.iter().map(|&b| b as char).collect::<String>(),
    };

    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(content.as_bytes());

    let mut rows = Vec::new();
    for record in reader.records() {
        let record = record?;
        let row: Vec<String> = record.iter().map(|s| s.to_string()).collect();
        if !row.is_empty() {
            rows.push(row);
        }
    }
    Ok(rows)
}

pub fn read_csv_snapshot(path: &Path) -> Result<Vec<ZoneSnapshotRow>> {
    let rows = read_csv_with_fallback(path)?;

    let mut snapshots = Vec::new();
    for row in rows {
        let zone_id = row.get(0).cloned().unwrap_or_default();
        if zone_id.is_empty() {
            continue;
        }

        let value_hex = row.get(1).cloned().unwrap_or_default();

        let (value_type, raw, description) = match row.len() {
            2 => (None, None, None),
            3 => (None, None, row.get(2).cloned()),
            5 => (
                row.get(2).cloned(),
                row.get(3).cloned(),
                row.get(4).cloned(),
            ),
            _ => {
                let value_type = row.get(2).cloned();
                let raw = row.get(3).cloned();
                let description = row.get(4).cloned().or_else(|| row.get(2).cloned());
                (value_type, raw, description)
            }
        };

        snapshots.push(ZoneSnapshotRow {
            zone_id,
            value_hex,
            value_type,
            raw,
            description,
        });
    }
    Ok(snapshots)
}

pub fn write_csv_snapshot(path: &Path, rows: &[ZoneSnapshotRow]) -> Result<()> {
    let mut writer = csv::WriterBuilder::new()
        .has_headers(false)
        .from_path(path)?;

    for row in rows {
        let record = vec![
            row.zone_id.clone(),
            row.value_hex.clone(),
            row.value_type.clone().unwrap_or_default(),
            row.raw.clone().unwrap_or_default(),
            row.description.clone().unwrap_or_default(),
        ];
        writer.write_record(&record)?;
    }
    writer.flush()?;
    Ok(())
}

pub fn read_json_snapshot(path: &Path) -> Result<Vec<ZoneSnapshotRow>> {
    let content = std::fs::read_to_string(path)?;
    let rows: Vec<ZoneSnapshotRow> = serde_json::from_str(&content)?;
    Ok(rows)
}

pub fn write_json_snapshot(path: &Path, rows: &[ZoneSnapshotRow]) -> Result<()> {
    let content = serde_json::to_string_pretty(rows)?;
    std::fs::write(path, content)?;
    Ok(())
}

pub fn diff_snapshots(before: &[ZoneSnapshotRow], after: &[ZoneSnapshotRow]) -> Vec<ZoneDiff> {
    use std::collections::HashMap;

    let before_map: HashMap<String, &ZoneSnapshotRow> = before
        .iter()
        .map(|r| (r.zone_id.to_uppercase(), r))
        .collect();
    let after_map: HashMap<String, &ZoneSnapshotRow> = after
        .iter()
        .map(|r| (r.zone_id.to_uppercase(), r))
        .collect();

    let mut all_zone_ids: Vec<String> = before_map
        .keys()
        .chain(after_map.keys())
        .cloned()
        .collect();
    all_zone_ids.sort();
    all_zone_ids.dedup();

    let mut diffs = Vec::new();
    for zone_id in all_zone_ids {
        let before_row = before_map.get(&zone_id);
        let after_row = after_map.get(&zone_id);

        match (before_row, after_row) {
            (Some(b), Some(a)) => {
                if b.value_hex != a.value_hex {
                    diffs.push(ZoneDiff {
                        zone_id: b.zone_id.clone(),
                        before: Some(b.value_hex.clone()),
                        after: Some(a.value_hex.clone()),
                        description: b.description.clone().or(a.description.clone()),
                    });
                }
            }
            (Some(b), None) => {
                diffs.push(ZoneDiff {
                    zone_id: b.zone_id.clone(),
                    before: Some(b.value_hex.clone()),
                    after: None,
                    description: b.description.clone(),
                });
            }
            (None, Some(a)) => {
                diffs.push(ZoneDiff {
                    zone_id: a.zone_id.clone(),
                    before: None,
                    after: Some(a.value_hex.clone()),
                    description: a.description.clone(),
                });
            }
            (None, None) => {}
        }
    }
    diffs
}