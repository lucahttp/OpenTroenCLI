//! Dataset importer with validation, dry-run, and idempotent import.

use std::fs;
use std::path::Path;
use std::collections::{HashMap, HashSet};

use anyhow::Context;
use csv::ReaderBuilder;
use log::{info, warn};
use serde_json;

use crate::model::*;
use crate::error::{Result, SbError};

const EXPECTED_FORMAT_VERSION: u32 = 1;

/// Import a dataset from a JSON file or directory of JSON files.
pub fn import_dataset(path: &Path, dry_run: bool) -> Result<Dataset> {
    info!("Importing dataset from {}", path.display());

    let dataset = if path.is_dir() {
        import_from_directory(path, dry_run)?
    } else if path.extension().and_then(|s| s.to_str()) == Some("json") {
        import_from_json_file(path, dry_run)?
    } else if path.extension().and_then(|s| s.to_str()) == Some("csv") {
        import_from_csv_file(path, dry_run)?
    } else {
        return Err(SbError::InvalidFormat(format!(
            "Unsupported file type: {} (expected .json or .csv, or a directory)",
            path.display()
        )));
    };

    validate_dataset(&dataset)?;

    if !dry_run {
        info!("Dataset validation passed (dry-run={})", dry_run);
    } else {
        info!("Dry-run validation passed");
    }

    Ok(dataset)
}

/// Import from a single JSON file.
fn import_from_json_file(path: &Path, _dry_run: bool) -> Result<Dataset> {
    let content = fs::read_to_string(path)
        .with_context(|| format!("Failed to read {}", path.display()))?;
    let dataset: Dataset = serde_json::from_str(&content)
        .with_context(|| format!("Failed to parse JSON from {}", path.display()))?;
    Ok(dataset)
}

/// Import from a directory of JSON files (one per collection).
fn import_from_directory(dir: &Path, _dry_run: bool) -> Result<Dataset> {
    let mut dataset = Dataset {
        format_version: EXPECTED_FORMAT_VERSION,
        generated_at: chrono::Utc::now().to_rfc3339(),
        source: "directory_import".to_string(),
        vehicle_models: Vec::new(),
        engine_variants: Vec::new(),
        parts: Vec::new(),
        part_groups: Vec::new(),
        diagrams: Vec::new(),
        manuals: Vec::new(),
        torque_specs: Vec::new(),
        maintenance_ops: Vec::new(),
    };

    let entries = fs::read_dir(dir)
        .with_context(|| format!("Failed to read directory {}", dir.display()))?;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }

        let filename = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let content = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read {}", path.display()))?;

        match filename {
            "vehicle_models" => {
                dataset.vehicle_models = serde_json::from_str(&content)
                    .with_context(|| format!("Failed to parse vehicle_models from {}", path.display()))?;
            }
            "engine_variants" => {
                dataset.engine_variants = serde_json::from_str(&content)
                    .with_context(|| format!("Failed to parse engine_variants from {}", path.display()))?;
            }
            "parts" => {
                dataset.parts = serde_json::from_str(&content)
                    .with_context(|| format!("Failed to parse parts from {}", path.display()))?;
            }
            "part_groups" => {
                dataset.part_groups = serde_json::from_str(&content)
                    .with_context(|| format!("Failed to parse part_groups from {}", path.display()))?;
            }
            "diagrams" => {
                dataset.diagrams = serde_json::from_str(&content)
                    .with_context(|| format!("Failed to parse diagrams from {}", path.display()))?;
            }
            "manuals" => {
                dataset.manuals = serde_json::from_str(&content)
                    .with_context(|| format!("Failed to parse manuals from {}", path.display()))?;
            }
            "torque_specs" => {
                dataset.torque_specs = serde_json::from_str(&content)
                    .with_context(|| format!("Failed to parse torque_specs from {}", path.display()))?;
            }
            "maintenance_ops" => {
                dataset.maintenance_ops = serde_json::from_str(&content)
                    .with_context(|| format!("Failed to parse maintenance_ops from {}", path.display()))?;
            }
            "meta" => {
                let meta: serde_json::Value = serde_json::from_str(&content)
                    .with_context(|| format!("Failed to parse meta from {}", path.display()))?;
                if let Some(fv) = meta.get("format_version").and_then(|v| v.as_u64()) {
                    dataset.format_version = fv as u32;
                }
                if let Some(src) = meta.get("source").and_then(|v| v.as_str()) {
                    dataset.source = src.to_string();
                }
                if let Some(generation) = meta.get("generated_at").and_then(|v| v.as_str()) {
                    dataset.generated_at = generation.to_string();
                }
            }
            _ => {
                warn!("Ignoring unknown JSON file: {}", path.display());
            }
        }
    }

    Ok(dataset)
}

/// Import parts from a CSV file.
fn import_from_csv_file(path: &Path, _dry_run: bool) -> Result<Dataset> {
    let mut rdr = ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .from_path(path)
        .with_context(|| format!("Failed to open CSV {}", path.display()))?;

    let headers = rdr.headers()?.clone();
    let header_map: HashMap<String, usize> = headers.iter().enumerate().map(|(i, h)| (h.to_string(), i)).collect();

    let get_field = |record: &csv::StringRecord, name: &str| -> String {
        header_map.get(name).and_then(|&i| record.get(i)).unwrap_or("").to_string()
    };

    let mut parts = Vec::new();
    for (idx, result) in rdr.records().enumerate() {
        let record = result.with_context(|| format!("CSV read error at row {}", idx + 1))?;
        let part = Part {
            part_number: get_field(&record, "part_number"),
            reference: {
                let v = get_field(&record, "reference");
                if v.is_empty() { None } else { Some(v) }
            },
            designation: get_field(&record, "designation"),
            group: get_field(&record, "group"),
            position: {
                let v = get_field(&record, "position");
                if v.is_empty() { None } else { Some(v) }
            },
            price_ref: {
                let v = get_field(&record, "price_ref");
                if v.is_empty() { None } else { Some(v) }
            },
            applies_to_models: get_field(&record, "applies_to_models")
                .split(';')
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .collect(),
            source: get_field(&record, "source"),
        };
        if part.part_number.is_empty() {
            return Err(SbError::validation("parts", idx, "part_number", "empty part_number"));
        }
        parts.push(part);
    }

    Ok(Dataset {
        format_version: EXPECTED_FORMAT_VERSION,
        generated_at: chrono::Utc::now().to_rfc3339(),
        source: format!("csv_import:{}", path.display()),
        vehicle_models: Vec::new(),
        engine_variants: Vec::new(),
        parts,
        part_groups: Vec::new(),
        diagrams: Vec::new(),
        manuals: Vec::new(),
        torque_specs: Vec::new(),
        maintenance_ops: Vec::new(),
    })
}

/// Validate a dataset thoroughly.
pub fn validate_dataset(dataset: &Dataset) -> Result<()> {
    if dataset.format_version != EXPECTED_FORMAT_VERSION {
        return Err(SbError::UnsupportedVersion(dataset.format_version));
    }

    // Check for duplicate keys in each collection
    check_duplicates(&dataset.vehicle_models, |m| &m.model_code, "vehicle_models")?;
    check_duplicates(&dataset.engine_variants, |e| &e.code, "engine_variants")?;
    check_duplicates(&dataset.parts, |p| &p.part_number, "parts")?;
    check_duplicates(&dataset.part_groups, |g| &g.code, "part_groups")?;
    check_duplicates(&dataset.diagrams, |d| &d.id, "diagrams")?;
    check_duplicates(&dataset.manuals, |m| &m.id, "manuals")?;
    check_duplicates(&dataset.torque_specs, |t| &t.id, "torque_specs")?;
    check_duplicates(&dataset.maintenance_ops, |m| &m.id, "maintenance_ops")?;

    // Validate cross-references
    let model_codes: HashSet<&String> = dataset.vehicle_models.iter().map(|m| &m.model_code).collect();

    for (idx, ev) in dataset.engine_variants.iter().enumerate() {
        for mc in &ev.model_codes {
            if !model_codes.contains(mc) {
                return Err(SbError::validation(
                    "engine_variants",
                    idx,
                    "model_codes",
                    format!("references unknown model_code: {}", mc),
                ));
            }
        }
    }

    for (idx, p) in dataset.parts.iter().enumerate() {
        for mc in &p.applies_to_models {
            if !model_codes.contains(mc) {
                return Err(SbError::validation(
                    "parts",
                    idx,
                    "applies_to_models",
                    format!("references unknown model_code: {}", mc),
                ));
            }
        }
    }

    for (idx, d) in dataset.diagrams.iter().enumerate() {
        for mc in &d.applies_to_models {
            if !model_codes.contains(mc) {
                return Err(SbError::validation(
                    "diagrams",
                    idx,
                    "applies_to_models",
                    format!("references unknown model_code: {}", mc),
                ));
            }
        }
    }

    for (idx, m) in dataset.manuals.iter().enumerate() {
        for mc in &m.applies_to_models {
            if !model_codes.contains(mc) {
                return Err(SbError::validation(
                    "manuals",
                    idx,
                    "applies_to_models",
                    format!("references unknown model_code: {}", mc),
                ));
            }
        }
    }

    // Validate part group hierarchy
    let group_codes: HashSet<&String> = dataset.part_groups.iter().map(|g| &g.code).collect();
    for (idx, g) in dataset.part_groups.iter().enumerate() {
        if let Some(parent) = &g.parent_code {
            if !group_codes.contains(parent) {
                return Err(SbError::validation(
                    "part_groups",
                    idx,
                    "parent_code",
                    format!("references unknown parent_code: {}", parent),
                ));
            }
        }
    }

    Ok(())
}

fn check_duplicates<T, F, K>(items: &[T], key_fn: F, collection: &str) -> Result<()>
where
    F: Fn(&T) -> &K,
    K: std::hash::Hash + Eq + std::fmt::Display,
{
    let mut seen = HashSet::new();
    for (_idx, item) in items.iter().enumerate() {
        let key = key_fn(item);
        if !seen.insert(key) {
            return Err(SbError::DuplicateKey {
                collection: collection.to_string(),
                key: key.to_string(),
            });
        }
    }
    Ok(())
}

/// Merge a new dataset into an existing one (idempotent update).
pub fn merge_datasets(existing: &mut Dataset, new: Dataset) -> Result<()> {
    // Update metadata
    existing.generated_at = chrono::Utc::now().to_rfc3339();
    if new.source != "directory_import" && new.source != "csv_import" {
        existing.source = new.source;
    }

    // Merge each collection (replace by key)
    merge_collection(&mut existing.vehicle_models, new.vehicle_models, |m| m.model_code.clone());
    merge_collection(&mut existing.engine_variants, new.engine_variants, |e| e.code.clone());
    merge_collection(&mut existing.parts, new.parts, |p| p.part_number.clone());
    merge_collection(&mut existing.part_groups, new.part_groups, |g| g.code.clone());
    merge_collection(&mut existing.diagrams, new.diagrams, |d| d.id.clone());
    merge_collection(&mut existing.manuals, new.manuals, |m| m.id.clone());
    merge_collection(&mut existing.torque_specs, new.torque_specs, |t| t.id.clone());
    merge_collection(&mut existing.maintenance_ops, new.maintenance_ops, |m| m.id.clone());

    Ok(())
}

fn merge_collection<T, F, K>(existing: &mut Vec<T>, new_items: Vec<T>, key_fn: F)
where
    F: Fn(&T) -> K,
    K: Eq + std::hash::Hash,
{
    use std::collections::HashMap;
    let mut map: HashMap<K, T> = existing.drain(..).map(|item| (key_fn(&item), item)).collect();
    for item in new_items {
        map.insert(key_fn(&item), item);
    }
    existing.extend(map.into_values());
}

/// Create a minimal synthetic dataset for testing (all rows marked as EXAMPLE).
pub fn create_synthetic_dataset() -> Dataset {
    Dataset {
        format_version: EXPECTED_FORMAT_VERSION,
        generated_at: chrono::Utc::now().to_rfc3339(),
        source: "EXAMPLE".to_string(),
        vehicle_models: vec![
            VehicleModel {
                model_code: "EX_C4_II".to_string(),
                brand: Brand::Citroen,
                commercial_name: "C4 II (Example)".to_string(),
                years_from: 2010,
                years_to: 2018,
                platform_code: Some("PF2".to_string()),
                source: "EXAMPLE".to_string(),
            },
            VehicleModel {
                model_code: "EX_308_I".to_string(),
                brand: Brand::Peugeot,
                commercial_name: "308 I (Example)".to_string(),
                years_from: 2007,
                years_to: 2014,
                platform_code: Some("PF2".to_string()),
                source: "EXAMPLE".to_string(),
            },
        ],
        engine_variants: vec![
            EngineVariant {
                code: "EX_DV6TED4".to_string(),
                designation: "1.6 HDi 110 (Example)".to_string(),
                displacement_cc: 1560,
                power_kw: 82,
                fuel: FuelType::Diesel,
                gearbox: GearboxType::Manual,
                model_codes: vec!["EX_C4_II".to_string(), "EX_308_I".to_string()],
                source: "EXAMPLE".to_string(),
            },
        ],
        parts: vec![
            Part {
                part_number: "EX_123456".to_string(),
                reference: Some("PR_123".to_string()),
                designation: "Brake Disc Front (Example)".to_string(),
                group: "BRAKE".to_string(),
                position: Some("FRONT_LEFT".to_string()),
                price_ref: Some("PRICE_001".to_string()),
                applies_to_models: vec!["EX_C4_II".to_string()],
                source: "EXAMPLE".to_string(),
            },
        ],
        part_groups: vec![
            PartGroup {
                code: "BRAKE".to_string(),
                designation: "Braking System (Example)".to_string(),
                parent_code: None,
                source: "EXAMPLE".to_string(),
            },
        ],
        diagrams: vec![
            Diagram {
                id: "EX_DIAG_001".to_string(),
                title: "BSI Wiring Diagram (Example)".to_string(),
                system: "BSI".to_string(),
                document_ref: Some("DOC_001".to_string()),
                page_from: Some(1),
                page_to: Some(5),
                revision: Some("A".to_string()),
                applies_to_models: vec!["EX_C4_II".to_string()],
                source: "EXAMPLE".to_string(),
            },
        ],
        manuals: vec![
            Manual {
                id: "EX_MAN_001".to_string(),
                title: "Engine Removal (Example)".to_string(),
                section: "ENGINE".to_string(),
                document_ref: Some("DOC_002".to_string()),
                applies_to_models: vec!["EX_C4_II".to_string()],
                source: "EXAMPLE".to_string(),
            },
        ],
        torque_specs: vec![
            TorqueSpec {
                id: "EX_TORQUE_001".to_string(),
                subject: "Cylinder Head Bolts (Example)".to_string(),
                value: "20 + 90°".to_string(),
                unit: "Nm".to_string(),
                applies_to: vec!["EX_DV6TED4".to_string()],
                source: "EXAMPLE".to_string(),
            },
        ],
        maintenance_ops: vec![
            MaintenanceOp {
                id: "EX_MAINT_001".to_string(),
                title: "Oil Change (Example)".to_string(),
                interval_km: Some(15000),
                interval_months: Some(12),
                applies_to: vec!["EX_C4_II".to_string(), "EX_308_I".to_string()],
                source: "EXAMPLE".to_string(),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_synthetic_dataset_validates() {
        let ds = create_synthetic_dataset();
        assert!(validate_dataset(&ds).is_ok());
    }

    #[test]
    fn test_import_json_file() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("dataset.json");
        let ds = create_synthetic_dataset();
        let json = serde_json::to_string_pretty(&ds).unwrap();
        fs::write(&file, json).unwrap();

        let imported = import_dataset(&file, true).unwrap();
        assert_eq!(imported.vehicle_models.len(), 2);
        assert_eq!(imported.parts.len(), 1);
    }

    #[test]
    fn test_import_directory() {
        let dir = tempdir().unwrap();
        let ds = create_synthetic_dataset();

        fs::write(dir.path().join("vehicle_models.json"), serde_json::to_string(&ds.vehicle_models).unwrap()).unwrap();
        fs::write(dir.path().join("parts.json"), serde_json::to_string(&ds.parts).unwrap()).unwrap();
        fs::write(dir.path().join("diagrams.json"), serde_json::to_string(&ds.diagrams).unwrap()).unwrap();

        let imported = import_dataset(dir.path(), true).unwrap();
        assert_eq!(imported.vehicle_models.len(), 2);
        assert_eq!(imported.parts.len(), 1);
        assert_eq!(imported.diagrams.len(), 1);
    }

    #[test]
    fn test_import_csv() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("parts.csv");
        let csv_content = "part_number,reference,designation,group,position,price_ref,applies_to_models,source\n\
            EX_999,PR_999,Test Part,BRAKE,FRONT,PRICE_999,,EXAMPLE\n";
        fs::write(&file, csv_content).unwrap();

        let imported = import_dataset(&file, true).unwrap();
        assert_eq!(imported.parts.len(), 1);
        assert_eq!(imported.parts[0].part_number, "EX_999");
        assert_eq!(imported.parts[0].applies_to_models.len(), 0);
    }

    #[test]
    fn test_validation_catches_duplicate() {
        let mut ds = create_synthetic_dataset();
        ds.parts.push(Part {
            part_number: "EX_123456".to_string(), // duplicate
            reference: None,
            designation: "Duplicate".to_string(),
            group: "BRAKE".to_string(),
            position: None,
            price_ref: None,
            applies_to_models: vec![],
            source: "EXAMPLE".to_string(),
        });
        let err = validate_dataset(&ds).unwrap_err();
        assert!(matches!(err, SbError::DuplicateKey { .. }));
    }

    #[test]
    fn test_validation_catches_unknown_model_ref() {
        let mut ds = create_synthetic_dataset();
        ds.parts[0].applies_to_models.push("UNKNOWN_MODEL".to_string());
        let err = validate_dataset(&ds).unwrap_err();
        assert!(matches!(err, SbError::ValidationError { .. }));
    }

    #[test]
    fn test_merge_datasets_idempotent() {
        let mut ds1 = create_synthetic_dataset();
        let ds2 = create_synthetic_dataset();
        merge_datasets(&mut ds1, ds2).unwrap();
        assert_eq!(ds1.parts.len(), 1); // not duplicated
    }

    #[test]
    fn test_merge_datasets_updates() {
        let mut ds1 = create_synthetic_dataset();
        let mut ds2 = create_synthetic_dataset();
        ds2.parts[0].designation = "Updated Designation".to_string();
        merge_datasets(&mut ds1, ds2).unwrap();
        assert_eq!(ds1.parts[0].designation, "Updated Designation");
    }
}