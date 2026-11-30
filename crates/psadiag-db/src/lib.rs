pub mod assets;
pub mod builtins_ecus;
pub mod builtins_ops;
pub mod catalog;
pub mod csv_io;
pub mod ecu;
pub mod error;
pub mod zone_decode;
pub mod zone_encode;

pub use crate::assets::AssetLocator;
pub use crate::builtins_ecus::{KnownEcuAddress, known_ecu_addresses};
pub use crate::builtins_ops::{ActuatorDef, builtin_actuators, find_actuator, LiveParamDef, builtin_live_params, find_live_param, RoutineDef, builtin_routines, find_routine};
pub use crate::catalog::DiagnosticDb;
pub use crate::csv_io::{diff_snapshots, read_csv_snapshot, read_json_snapshot, write_csv_snapshot, write_json_snapshot, ZoneDiff, ZoneSnapshotRow};
pub use crate::ecu::{EcuProfile, EnumOption, FieldDef, Keys, ZoneDef, ZoneLength};
pub use crate::error::{DbError, Result};
pub use crate::zone_decode::{DecodedField, DecodedValue, DecodedZone, ZoneStatus, decode_zone};
pub use crate::zone_encode::encode_zone_field;

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_diagnostic_db_loads_all_data() {
        let db = DiagnosticDb::load_from_assets(None).expect("Failed to load DiagnosticDb");

        assert!(db.ecu_families.len() >= 50, "Expected 50+ families, got {}", db.ecu_families.len());
        assert!(db.ecu_suppliers.len() >= 190, "Expected 190+ suppliers, got {}", db.ecu_suppliers.len());
        assert!(db.dtc_tables.len() >= 29, "Expected 29+ DTC tables, got {}", db.dtc_tables.len());
        assert!(!db.error_responses.is_empty(), "Error responses should not be empty");
        assert!(!db.dtc_failure_types.is_empty(), "DTC failure types should not be empty");
        assert!(!db.tool_types.is_empty(), "Tool types should not be empty");
        // calibration_types may be empty if CalibrationTypes.json doesn't exist
    }

    #[test]
    fn test_all_ecu_profiles_load_cleanly() {
        let db = DiagnosticDb::load_from_assets(None).expect("Failed to load DiagnosticDb");
        let profiles = db.list_ecu_profiles(None).expect("Failed to list ECU profiles");

        assert_eq!(profiles.len(), 54, "Expected 54 ECU profiles, got {}", profiles.len());

        for profile_name in &profiles {
            let result = db.load_ecu_profile(profile_name, None);
            assert!(result.is_ok(), "Failed to load ECU profile '{}': {:?}", profile_name, result.err());
        }
    }

    #[test]
    fn test_decode_simulation_files() {
        let db = DiagnosticDb::load_from_assets(None).expect("Failed to load DiagnosticDb");
        let assets = AssetLocator::discover(None).expect("Failed to find assets");

        let bsi_csv = assets.join("simu/BSI2010_EV.csv");
        let dae_csv = assets.join("simu/DAE_BVH2.csv");
        let rcc_csv = assets.join("simu/RCC.csv");

        assert!(bsi_csv.exists(), "BSI2010_EV.csv not found at {:?}", bsi_csv);
        assert!(dae_csv.exists(), "DAE_BVH2.csv not found at {:?}", dae_csv);
        assert!(rcc_csv.exists(), "RCC.csv not found at {:?}", rcc_csv);

        let bsi_snapshots = read_csv_snapshot(&bsi_csv).expect("Failed to read BSI CSV");
        let dae_snapshots = read_csv_snapshot(&dae_csv).expect("Failed to read DAE CSV");
        let rcc_snapshots = read_csv_snapshot(&rcc_csv).expect("Failed to read RCC CSV");

        assert!(!bsi_snapshots.is_empty(), "BSI snapshots should not be empty");
        assert!(!dae_snapshots.is_empty(), "DAE snapshots should not be empty");
        assert!(!rcc_snapshots.is_empty(), "RCC snapshots should not be empty");

        let bsi_profile = db.load_ecu_profile("BSI2010", None).expect("Failed to load BSI2010");
        let dae_profile = db.load_ecu_profile("DAE_BVH2", None).expect("Failed to load DAE_BVH2");
        let rcc_profile = db.load_ecu_profile("RCC", None).expect("Failed to load RCC");

        for snap in &bsi_snapshots {
            if let Some(zone) = bsi_profile.find_zone(&snap.zone_id) {
                if snap.value_hex.starts_with("0x") || snap.value_hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    let decoded = decode_zone(zone, &snap.value_hex, Some(&db));
                    assert_eq!(decoded.status, ZoneStatus::Ok, "Zone {} failed to decode: {:?}", snap.zone_id, decoded.status);
                    assert!(decoded.integrity_ok, "Zone {} integrity check failed", snap.zone_id);
                }
            }
        }

        for snap in &dae_snapshots {
            if let Some(zone) = dae_profile.find_zone(&snap.zone_id) {
                if snap.value_hex.starts_with("0x") || snap.value_hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    let decoded = decode_zone(zone, &snap.value_hex, Some(&db));
                    assert_eq!(decoded.status, ZoneStatus::Ok, "Zone {} failed to decode: {:?}", snap.zone_id, decoded.status);
                    assert!(decoded.integrity_ok, "Zone {} integrity check failed", snap.zone_id);
                }
            }
        }

        for snap in &rcc_snapshots {
            if let Some(zone) = rcc_profile.find_zone(&snap.zone_id) {
                if snap.value_hex.starts_with("0x") || snap.value_hex.chars().all(|c| c.is_ascii_hexdigit()) {
                    let decoded = decode_zone(zone, &snap.value_hex, Some(&db));
                    assert_eq!(decoded.status, ZoneStatus::Ok, "Zone {} failed to decode: {:?}", snap.zone_id, decoded.status);
                    assert!(decoded.integrity_ok, "Zone {} integrity check failed", snap.zone_id);
                }
            }
        }
    }

    #[test]
    fn test_roundtrip_encode_decode_multi_zone() {
        let db = DiagnosticDb::load_from_assets(None).expect("Failed to load DiagnosticDb");
        let profile = db.load_ecu_profile("BSI2010", None).expect("Failed to load BSI2010");

        let multi_zone = profile.find_zone("2300");
        let multi_zone = multi_zone.expect("Multi zone 2300 not found in BSI2010");

        let original_hex = "00FF00AA";
        let decoded_orig = decode_zone(multi_zone, original_hex, Some(&db));
        assert!(decoded_orig.integrity_ok);

        let checkbox_field = decoded_orig.fields.iter().find(|f| f.form_type == "checkbox");
        if let Some(field) = checkbox_field {
            let new_value = if field.value == DecodedValue::Bool(true) { "0" } else { "1" };
            let encoded = encode_zone_field(multi_zone, original_hex, &field.name, new_value).expect("Encode failed");
            let decoded_new = decode_zone(multi_zone, &encoded, Some(&db));
            assert!(decoded_new.integrity_ok, "Integrity failed after checkbox toggle");

            let toggled_field = decoded_new.fields.iter().find(|f| f.name == field.name).expect("Field not found after roundtrip");
            assert_eq!(toggled_field.value, DecodedValue::Bool(!matches!(field.value, DecodedValue::Bool(true))));

            let other_fields: Vec<_> = decoded_new.fields.iter().filter(|f| f.name != field.name).collect();
            for f in other_fields {
                let orig = decoded_orig.fields.iter().find(|of| of.name == f.name).expect("Original field missing");
                assert_eq!(f.value, orig.value, "Field {} corrupted during roundtrip", f.name);
            }
        }

        let combobox_field = decoded_orig.fields.iter().find(|f| f.form_type == "combobox");
        if let Some(field) = combobox_field {
            if let Some(options) = multi_zone.params.as_deref() {
                if let Some(field_def) = options.iter().find(|f| f.name == field.name) {
                    if let Some(opts) = &field_def.params {
                        if !opts.is_empty() {
                            let new_label = opts[0].name.as_deref().unwrap_or("");
                            let encoded = encode_zone_field(multi_zone, original_hex, &field.name, new_label).expect("Encode combobox failed");
                            let decoded_new = decode_zone(multi_zone, &encoded, Some(&db));
                            assert!(decoded_new.integrity_ok, "Integrity failed after combobox change");
                        }
                    }
                }
            }
        }

        let masked_field = decoded_orig.fields.iter().find(|f| f.bit_mask.is_some() && f.form_type == "string");
        if let Some(field) = masked_field {
            let new_val = "42";
            let encoded = encode_zone_field(multi_zone, original_hex, &field.name, new_val).expect("Encode masked failed");
            let decoded_new = decode_zone(multi_zone, &encoded, Some(&db));
            assert!(decoded_new.integrity_ok, "Integrity failed after masked numeric change");

            let other_fields: Vec<_> = decoded_new.fields.iter().filter(|f| f.name != field.name).collect();
            for f in other_fields {
                let orig = decoded_orig.fields.iter().find(|of| of.name == f.name).expect("Original field missing");
                assert_eq!(f.value, orig.value, "Field {} corrupted during roundtrip", f.name);
            }
        }

        let ascii_field = decoded_orig.fields.iter().find(|f| {
            f.form_type == "string"
        });
        if let Some(field) = ascii_field {
            let new_val = "TEST123";
            let encoded = encode_zone_field(multi_zone, original_hex, &field.name, new_val).expect("Encode ascii failed");
            let decoded_new = decode_zone(multi_zone, &encoded, Some(&db));
            assert!(decoded_new.integrity_ok, "Integrity failed after ascii change");

            let other_fields: Vec<_> = decoded_new.fields.iter().filter(|f| f.name != field.name).collect();
            for f in other_fields {
                let orig = decoded_orig.fields.iter().find(|of| of.name == f.name).expect("Original field missing");
                assert_eq!(f.value, orig.value, "Field {} corrupted during roundtrip", f.name);
            }
        }
    }

    #[test]
    fn test_csv_json_snapshot_roundtrip_and_diff() {
        let dir = tempdir().expect("Failed to create temp dir");
        let csv_path = dir.path().join("test_snapshot.csv");
        let json_path = dir.path().join("test_snapshot.json");

        let rows = vec![
            ZoneSnapshotRow {
                zone_id: "2020".to_string(),
                value_hex: "00FF00AA".to_string(),
                value_type: Some("multi".to_string()),
                raw: Some("raw1".to_string()),
                description: Some("Multi zone test".to_string()),
            },
            ZoneSnapshotRow {
                zone_id: "2021".to_string(),
                value_hex: "1234".to_string(),
                value_type: Some("combobox".to_string()),
                raw: Some("raw2".to_string()),
                description: Some("Combo zone test".to_string()),
            },
        ];

        write_csv_snapshot(&csv_path, &rows).expect("Failed to write CSV");
        let read_rows = read_csv_snapshot(&csv_path).expect("Failed to read CSV");
        assert_eq!(read_rows.len(), rows.len());
        for (orig, read) in rows.iter().zip(read_rows.iter()) {
            assert_eq!(orig.zone_id, read.zone_id);
            assert_eq!(orig.value_hex, read.value_hex);
        }

        write_json_snapshot(&json_path, &rows).expect("Failed to write JSON");
        let read_json = read_json_snapshot(&json_path).expect("Failed to read JSON");
        assert_eq!(read_json.len(), rows.len());

        let modified_rows = vec![
            ZoneSnapshotRow {
                zone_id: "2020".to_string(),
                value_hex: "00FF00BB".to_string(),
                value_type: Some("multi".to_string()),
                raw: Some("raw1".to_string()),
                description: Some("Multi zone test modified".to_string()),
            },
            ZoneSnapshotRow {
                zone_id: "2021".to_string(),
                value_hex: "1234".to_string(),
                value_type: Some("combobox".to_string()),
                raw: Some("raw2".to_string()),
                description: Some("Combo zone test".to_string()),
            },
            ZoneSnapshotRow {
                zone_id: "2022".to_string(),
                value_hex: "5678".to_string(),
                value_type: Some("string".to_string()),
                raw: None,
                description: Some("New zone".to_string()),
            },
        ];

        let diffs = diff_snapshots(&rows, &modified_rows);
        assert_eq!(diffs.len(), 2);
        let zone_2020_diff = diffs.iter().find(|d| d.zone_id == "2020").expect("Diff for 2020 missing");
        assert_eq!(zone_2020_diff.before, Some("00FF00AA".to_string()));
        assert_eq!(zone_2020_diff.after, Some("00FF00BB".to_string()));
        let zone_2022_diff = diffs.iter().find(|d| d.zone_id == "2022").expect("Diff for 2022 missing");
        assert_eq!(zone_2022_diff.before, None);
        assert_eq!(zone_2022_diff.after, Some("5678".to_string()));
    }

    #[test]
    fn test_builtin_catalogs_non_empty_and_findable() {
        let ecus = known_ecu_addresses();
        assert!(!ecus.is_empty(), "Known ECU addresses should not be empty");
        assert!(ecus.len() >= 25, "Expected 25+ known ECU addresses, got {}", ecus.len());

        let bsi = find_live_param("odometer");
        assert!(bsi.is_some(), "Odometer live param should exist");
        let params = builtin_live_params();
        assert!(!params.is_empty(), "Built-in live params should not be empty");
        assert!(params.len() >= 18, "Expected 18+ live params, got {}", params.len());

        let actuators = builtin_actuators();
        assert!(!actuators.is_empty(), "Built-in actuators should not be empty");
        assert!(actuators.len() >= 10, "Expected 10+ actuators, got {}", actuators.len());
        let fuel_pump = find_actuator("fuel-pump");
        assert!(fuel_pump.is_some(), "Fuel pump actuator should exist");

        let routines = builtin_routines();
        assert!(!routines.is_empty(), "Built-in routines should not be empty");
        assert!(routines.len() >= 10, "Expected 10+ routines, got {}", routines.len());
        let battery_reg = find_routine("battery-register");
        assert!(battery_reg.is_some(), "Battery registration routine should exist");
    }
}