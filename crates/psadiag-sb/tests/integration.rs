//! Integration tests for the psadiag-sb catalogue engine.
//!
//! Covers: importer roundtrip, store idempotency, FTS5 full-text search,
//! VIN anchoring, dataset validation and `source == "EXAMPLE"` attribution.

use psadiag_sb::importer;
use psadiag_sb::model::{
    Brand, Dataset, DatasetMeta, FuelType, GearboxType, Part, SearchFilters, SearchKind,
    VehicleIdentity, PARTS_CSV_HEADERS,
};
use psadiag_sb::{SbError, Store, StoreConfig};
use std::fs;
use tempfile::tempdir;

// ---------------------------------------------------------------- helpers

fn store_with_synthetic() -> Store {
    let mut store = Store::in_memory().expect("open in-memory store");
    let ds = importer::create_synthetic_dataset();
    store.import_dataset(&ds).expect("import synthetic dataset");
    store
}

fn count_of(store: &Store, label: &str) -> usize {
    store
        .counts()
        .expect("counts")
        .into_iter()
        .find(|(l, _)| l == label)
        .map(|(_, n)| n)
        .unwrap_or(0)
}

// ------------------------------------------------------------ roundtrip

#[test]
fn import_dataset_from_json_file_roundtrips_into_store() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("dataset.json");

    let original = importer::create_synthetic_dataset();
    fs::write(&file, serde_json::to_string_pretty(&original).unwrap()).unwrap();

    let imported = importer::import_dataset(&file, true).expect("import json file");
    assert_eq!(imported.format_version, original.format_version);
    assert_eq!(imported.vehicle_models.len(), 2);
    assert_eq!(imported.parts.len(), 1);
    assert_eq!(imported.diagrams.len(), 1);

    let mut store = Store::in_memory().unwrap();
    let written = store.import_dataset(&imported).expect("import into store");
    assert_eq!(written, 9, "9 records in the synthetic dataset");

    let models = store.vehicle_models().unwrap();
    assert_eq!(models.len(), 2);
    assert_eq!(models[0].model_code, "EX_308_I");
    assert_eq!(models[1].model_code, "EX_C4_II");

    let meta = store.meta().expect("meta").expect("meta present");
    assert_eq!(meta.vehicle_models_count, 2);
    assert_eq!(meta.parts_count, 1);
    assert_eq!(meta.maintenance_ops_count, 1);
    assert_eq!(meta.format_version, 1);
}

#[test]
fn import_from_directory_collects_all_collections() {
    let dir = tempdir().unwrap();
    let ds = importer::create_synthetic_dataset();

    fs::write(dir.path().join("vehicle_models.json"), serde_json::to_string(&ds.vehicle_models).unwrap()).unwrap();
    fs::write(dir.path().join("engine_variants.json"), serde_json::to_string(&ds.engine_variants).unwrap()).unwrap();
    fs::write(dir.path().join("parts.json"), serde_json::to_string(&ds.parts).unwrap()).unwrap();
    fs::write(dir.path().join("part_groups.json"), serde_json::to_string(&ds.part_groups).unwrap()).unwrap();
    fs::write(dir.path().join("diagrams.json"), serde_json::to_string(&ds.diagrams).unwrap()).unwrap();
    fs::write(dir.path().join("manuals.json"), serde_json::to_string(&ds.manuals).unwrap()).unwrap();
    fs::write(dir.path().join("torque_specs.json"), serde_json::to_string(&ds.torque_specs).unwrap()).unwrap();
    fs::write(dir.path().join("maintenance_ops.json"), serde_json::to_string(&ds.maintenance_ops).unwrap()).unwrap();

    let imported = importer::import_dataset(dir.path(), true).expect("import directory");
    assert_eq!(imported.vehicle_models.len(), 2);
    assert_eq!(imported.engine_variants.len(), 1);
    assert_eq!(imported.parts.len(), 1);
    assert_eq!(imported.part_groups.len(), 1);
    assert_eq!(imported.diagrams.len(), 1);
    assert_eq!(imported.manuals.len(), 1);
    assert_eq!(imported.torque_specs.len(), 1);
    assert_eq!(imported.maintenance_ops.len(), 1);
}

#[test]
fn import_parts_from_csv() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("parts.csv");
    let header = PARTS_CSV_HEADERS.join(",");
    // CSV import only creates parts, not vehicle_models - leave applies_to_models empty
    let csv = format!(
        "{header}\nEX_999,PR_999,Test Part,BRAKE,FRONT,PRICE_999,,EXAMPLE\n"
    );
    fs::write(&file, csv).unwrap();

    let imported = importer::import_dataset(&file, true).expect("import csv");
    assert_eq!(imported.parts.len(), 1);
    assert_eq!(imported.parts[0].part_number, "EX_999");
    assert!(imported.parts[0].applies_to_models.is_empty());
    assert_eq!(imported.vehicle_models.len(), 0);
}

#[test]
fn import_rejects_unsupported_file_type() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("dataset.txt");
    fs::write(&file, "not a dataset").unwrap();
    let err = importer::import_dataset(&file, true).unwrap_err();
    assert!(matches!(err, SbError::InvalidFormat(_)));
}

// ---------------------------------------------------------- idempotency

#[test]
fn store_import_is_idempotent() {
    let mut store = Store::in_memory().unwrap();
    let ds = importer::create_synthetic_dataset();

    let first = store.import_dataset(&ds).unwrap();
    let counts_first = store.counts().unwrap();
    let search_first = store.search("Brake", &SearchFilters::default(), 50).unwrap();

    let second = store.import_dataset(&ds).unwrap();
    let counts_second = store.counts().unwrap();
    let search_second = store.search("Brake", &SearchFilters::default(), 50).unwrap();

    assert_eq!(first, second);
    assert_eq!(counts_first, counts_second);
    assert_eq!(search_first.len(), search_second.len());
    assert_eq!(count_of(&store, "Part"), 1);
    assert_eq!(count_of(&store, "VehicleModel"), 2);
    assert_eq!(count_of(&store, "MaintenanceOp"), 1);
}

#[test]
fn store_import_replaces_previous_contents() {
    let mut store = Store::in_memory().unwrap();
    let ds = importer::create_synthetic_dataset();
    store.import_dataset(&ds).unwrap();
    assert_eq!(count_of(&store, "VehicleModel"), 2);

    let mut smaller = importer::create_synthetic_dataset();
    smaller.vehicle_models.truncate(1);
    store.import_dataset(&smaller).unwrap();

    assert_eq!(count_of(&store, "VehicleModel"), 1);
    let models = store.vehicle_models().unwrap();
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].model_code, "EX_C4_II");
}

#[test]
fn merge_datasets_is_idempotent() {
    let mut ds1 = importer::create_synthetic_dataset();
    let ds2 = importer::create_synthetic_dataset();
    importer::merge_datasets(&mut ds1, ds2).unwrap();
    assert_eq!(ds1.parts.len(), 1);
    assert_eq!(ds1.vehicle_models.len(), 2);
}

#[test]
fn merge_datasets_updates_existing_records() {
    let mut ds1 = importer::create_synthetic_dataset();
    let mut ds2 = importer::create_synthetic_dataset();
    ds2.parts[0].designation = "Updated Designation".to_string();
    importer::merge_datasets(&mut ds1, ds2).unwrap();

    let part = ds1.parts.iter().find(|p| p.part_number == "EX_123456").unwrap();
    assert_eq!(part.designation, "Updated Designation");
}

// ------------------------------------------------------------ FTS5 search

#[test]
fn fts_search_finds_parts_by_designation() {
    let store = store_with_synthetic();
    let results = store.search("Brake", &SearchFilters::default(), 10).unwrap();

    assert!(!results.is_empty(), "expected a hit for 'Brake'");
    let hit = results.iter().find(|r| r.kind == SearchKind::Part).expect("part hit");
    assert_eq!(hit.id, "EX_123456");
    assert_eq!(hit.title, "EX_123456");
    assert!(hit.model_codes.contains(&"EX_C4_II".to_string()));
}

#[test]
fn fts_search_finds_diagrams_manuals_and_torque_specs() {
    let store = store_with_synthetic();
    let default = SearchFilters::default();

    let diagrams = store.search("Wiring", &default, 10).unwrap();
    assert!(diagrams.iter().any(|r| r.kind == SearchKind::Diagram && r.id == "EX_DIAG_001"));

    let manuals = store.search("Removal", &default, 10).unwrap();
    assert!(manuals.iter().any(|r| r.kind == SearchKind::Manual && r.id == "EX_MAN_001"));

    let torque = store.search("Cylinder", &default, 10).unwrap();
    assert!(torque.iter().any(|r| r.kind == SearchKind::TorqueSpec && r.id == "EX_TORQUE_001"));

    let maint = store.search("Change", &default, 10).unwrap();
    assert!(maint.iter().any(|r| r.kind == SearchKind::MaintenanceOp && r.id == "EX_MAINT_001"));
}

#[test]
fn fts_search_respects_filters() {
    let store = store_with_synthetic();

    let mut by_kind = SearchFilters::default();
    by_kind.kind = Some(SearchKind::Part);
    let parts = store.search("EXAMPLE", &by_kind, 10).unwrap();
    assert!(parts.iter().all(|r| r.kind == SearchKind::Part));

    let mut by_model = SearchFilters::default();
    by_model.model_code = Some("EX_308_I".to_string());
    let models = store.search("EXAMPLE", &by_model, 10).unwrap();
    // Every hit applies to the requested model; a record may apply to several
    // models at once, so hits can also carry other model codes.
    assert!(models.iter().all(|r| r.model_codes.contains(&"EX_308_I".to_string())));
    // The C4-only part must not show up.
    assert!(!models.iter().any(|r| r.id == "EX_123456" && r.kind == SearchKind::Part));

    let mut by_model = SearchFilters::default();
    by_model.model_code = Some("EX_C4_II".to_string());
    let c4 = store.search("EXAMPLE", &by_model, 10).unwrap();
    assert!(c4.iter().all(|r| r.model_codes.contains(&"EX_C4_II".to_string())));
    assert!(c4.iter().any(|r| r.id == "EX_123456" && r.kind == SearchKind::Part));

    let mut by_system = SearchFilters::default();
    by_system.system = Some("BSI".to_string());
    let systems = store.search("Diagram", &by_system, 10).unwrap();
    assert!(systems.iter().all(|r| r.kind == SearchKind::Diagram));
}

#[test]
fn fts_search_handles_empty_and_unknown_queries() {
    let store = store_with_synthetic();
    let default = SearchFilters::default();

    assert!(store.search("", &default, 10).unwrap().is_empty());
    assert!(store.search("   ", &default, 10).unwrap().is_empty());
    assert!(store.search("zzz_no_such_term_zzz", &default, 10).unwrap().is_empty());
}

#[test]
fn fts_search_does_not_leak_fts_syntax() {
    let store = store_with_synthetic();
    let default = SearchFilters::default();

    // The query is wrapped in a phrase and quotes are stripped, so raw FTS5
    // operators can never be injected: they only ever narrow the match set.
    for query in [
        "Brake OR (unbalanced",
        "NEAR(a b)",
        "*",
        "a AND",
        "title : x",
        "^caret",
        "col:val",
    ] {
        let results = store
            .search(query, &default, 10)
            .unwrap_or_else(|e| panic!("query {query:?} raised an error: {e}"));
        assert!(
            results.is_empty(),
            "query {query:?} unexpectedly matched {results:?}"
        );
    }
}

#[test]
fn fts_search_strips_embedded_quotes() {
    let store = store_with_synthetic();
    let default = SearchFilters::default();

    // A stray quote is removed rather than breaking the phrase.
    let quoted = store.search("\"Brake", &default, 10).unwrap();
    let plain = store.search("Brake", &default, 10).unwrap();
    assert_eq!(quoted.len(), plain.len());
    assert_eq!(quoted.len(), 1);
}

#[test]
fn fts_search_limit_is_respected() {
    let store = store_with_synthetic();
    let results = store.search("EXAMPLE", &SearchFilters::default(), 2).unwrap();
    assert!(results.len() <= 2);
}

// --------------------------------------------------------- VIN anchoring

#[test]
fn identify_vin_anchors_citroeen_wmi_to_models() {
    let store = store_with_synthetic();
    let identity: VehicleIdentity = store.identify_vin("VF7XXXXXXXXXXXXXX").unwrap();

    assert_eq!(identity.brand, Brand::Citroen);
    assert_eq!(identity.vin, "VF7XXXXXXXXXXXXXX");
    assert!(identity.model_candidates.contains(&"EX_C4_II".to_string()));
    assert!(!identity.model_candidates.contains(&"EX_308_I".to_string()));
    assert!(identity.matches_model("EX_C4_II"));
    assert!(!identity.matches_model("EX_308_I"));
}

#[test]
fn identify_vin_anchors_peugeot_wmi_to_models() {
    let store = store_with_synthetic();
    let identity = store.identify_vin("VF3XXXXXXXXXXXXXX").unwrap();

    assert_eq!(identity.brand, Brand::Peugeot);
    assert!(identity.model_candidates.contains(&"EX_308_I".to_string()));
    assert!(!identity.model_candidates.contains(&"EX_C4_II".to_string()));
}

#[test]
fn identify_vin_unknown_wmi_yields_no_candidates() {
    let store = store_with_synthetic();
    let identity = store.identify_vin("ZZ9XXXXXXXXXXXXXX").unwrap();

    assert_eq!(identity.brand, Brand::Unknown("ZZ9".to_string()));
    assert!(identity.model_candidates.is_empty());
    assert!(!identity.matches_model("EX_C4_II"));
}

#[test]
fn brand_from_wmi_covers_known_prefixes() {
    assert_eq!(Brand::from_wmi("VF7"), Brand::Citroen);
    assert_eq!(Brand::from_wmi("VF9"), Brand::Citroen);
    assert_eq!(Brand::from_wmi("VF3"), Brand::Peugeot);
    assert_eq!(Brand::from_wmi("VF1"), Brand::Renault);
    assert_eq!(Brand::from_wmi("VX1"), Brand::Opel);
    assert_eq!(Brand::from_wmi("LRB"), Brand::DongfengPsa);
    assert_eq!(Brand::from_wmi("9BG"), Brand::PsaBrazil);
    assert_eq!(Brand::from_wmi("8AP"), Brand::PsaArgentina);
    assert_eq!(Brand::from_wmi("XX1"), Brand::Unknown("XX1".to_string()));
}

// ---------------------------------------------------- dataset validation

#[test]
fn validate_dataset_accepts_synthetic_dataset() {
    let ds = importer::create_synthetic_dataset();
    assert!(importer::validate_dataset(&ds).is_ok());
}

#[test]
fn validate_dataset_rejects_duplicate_keys() {
    let mut ds = importer::create_synthetic_dataset();
    ds.parts.push(Part {
        part_number: "EX_123456".to_string(),
        reference: None,
        designation: "Duplicate".to_string(),
        group: "BRAKE".to_string(),
        position: None,
        price_ref: None,
        applies_to_models: vec![],
        source: "EXAMPLE".to_string(),
    });
    let err = importer::validate_dataset(&ds).unwrap_err();
    assert!(matches!(err, SbError::DuplicateKey { .. }));
}

#[test]
fn validate_dataset_rejects_unknown_model_reference() {
    let mut ds = importer::create_synthetic_dataset();
    ds.parts[0].applies_to_models.push("NO_SUCH_MODEL".to_string());
    let err = importer::validate_dataset(&ds).unwrap_err();
    assert!(matches!(err, SbError::ValidationError { .. }));
}

#[test]
fn validate_dataset_rejects_unknown_parent_group() {
    let mut ds = importer::create_synthetic_dataset();
    ds.part_groups[0].parent_code = Some("NO_SUCH_GROUP".to_string());
    let err = importer::validate_dataset(&ds).unwrap_err();
    assert!(matches!(err, SbError::ValidationError { .. }));
}

#[test]
fn validate_dataset_rejects_unsupported_format_version() {
    let mut ds = importer::create_synthetic_dataset();
    ds.format_version = 99;
    let err = importer::validate_dataset(&ds).unwrap_err();
    assert!(matches!(err, SbError::UnsupportedVersion(99)));
}

// ------------------------------------------------ source == "EXAMPLE"

#[test]
fn synthetic_dataset_rows_are_attributed_to_example() {
    let ds = importer::create_synthetic_dataset();
    assert_eq!(ds.source, "EXAMPLE");

    for m in &ds.vehicle_models {
        assert_eq!(m.source, "EXAMPLE", "model {}", m.model_code);
    }
    for e in &ds.engine_variants {
        assert_eq!(e.source, "EXAMPLE", "engine {}", e.code);
    }
    for p in &ds.parts {
        assert_eq!(p.source, "EXAMPLE", "part {}", p.part_number);
    }
    for g in &ds.part_groups {
        assert_eq!(g.source, "EXAMPLE", "group {}", g.code);
    }
    for d in &ds.diagrams {
        assert_eq!(d.source, "EXAMPLE", "diagram {}", d.id);
    }
    for m in &ds.manuals {
        assert_eq!(m.source, "EXAMPLE", "manual {}", m.id);
    }
    for t in &ds.torque_specs {
        assert_eq!(t.source, "EXAMPLE", "torque {}", t.id);
    }
    for o in &ds.maintenance_ops {
        assert_eq!(o.source, "EXAMPLE", "maintenance {}", o.id);
    }
}

#[test]
fn stored_rows_keep_their_source_after_import() {
    let mut store = Store::in_memory().unwrap();
    let ds = importer::create_synthetic_dataset();
    store.import_dataset(&ds).unwrap();

    let meta: DatasetMeta = store.meta().unwrap().unwrap();
    assert_eq!(meta.source, "EXAMPLE");
    assert_eq!(meta.name, "catalogue");

    for m in store.vehicle_models().unwrap() {
        assert_eq!(m.source, "EXAMPLE", "model {}", m.model_code);
    }
}

// ------------------------------------------------------ persistence

#[test]
fn store_on_disk_keeps_data_across_reopen() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("catalogue.db");

    {
        let mut store = Store::open(&StoreConfig::new(&path)).unwrap();
        let ds = importer::create_synthetic_dataset();
        store.import_dataset(&ds).unwrap();
        assert_eq!(count_of(&store, "VehicleModel"), 2);
    }

    let store = Store::open(&StoreConfig::new(&path)).unwrap();
    assert_eq!(count_of(&store, "VehicleModel"), 2);
    assert_eq!(count_of(&store, "Part"), 1);
    assert!(store.meta().unwrap().is_some());
}

// ------------------------------------------------------ model roundtrip

#[test]
fn dataset_serialises_to_json_and_back() {
    let ds = importer::create_synthetic_dataset();
    let json = serde_json::to_string(&ds).unwrap();
    let back: Dataset = serde_json::from_str(&json).unwrap();

    assert_eq!(back.vehicle_models.len(), ds.vehicle_models.len());
    assert_eq!(back.parts.len(), ds.parts.len());
    assert_eq!(back.diagrams.len(), ds.diagrams.len());
    assert_eq!(back.source, ds.source);
    assert_eq!(back.vehicle_models[0].brand, Brand::Citroen);
}

#[test]
fn model_enum_roundtrips_through_json() {
    let variants = vec![
        (FuelType::Diesel, GearboxType::Manual),
        (FuelType::Electric, GearboxType::Automatic),
        (FuelType::Other("Lpg".into()), GearboxType::Cvt),
    ];
    for (fuel, gearbox) in variants {
        let fuel_json = serde_json::to_string(&fuel).unwrap();
        let gearbox_json = serde_json::to_string(&gearbox).unwrap();
        assert_eq!(serde_json::from_str::<FuelType>(&fuel_json).unwrap(), fuel);
        assert_eq!(serde_json::from_str::<GearboxType>(&gearbox_json).unwrap(), gearbox);
    }
}
