use crate::assets::AssetLocator;
use crate::error::{DbError, Result};
use crate::ecu::EcuProfile;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticDb {
    pub ecu_families: HashMap<String, String>,
    pub ecu_suppliers: HashMap<String, String>,
    pub tool_types: HashMap<String, String>,
    pub error_responses: HashMap<String, String>,
    pub dtc_failure_types: HashMap<String, String>,
    pub dtc_tables: HashMap<String, HashMap<String, String>>,
    pub calibration_types: HashMap<String, String>,
}

impl DiagnosticDb {
    pub fn load_from_assets(assets_dir: Option<&Path>) -> Result<Self> {
        let assets = AssetLocator::discover(assets_dir)?;

        let ecu_families = load_simple_json(&assets.join("data/ECU_FAMILIES.json"))?;
        let ecu_suppliers = load_simple_json(&assets.join("data/ECU_SUPPLIERS.json"))?;
        let tool_types = load_simple_json(&assets.join("data/ToolType.json"))?;
        let error_responses = load_error_responses(&assets.join("data/ErrorResponse.json"))?;
        let dtc_failure_types = load_dtc_failure_types(&assets.join("data/DTCFailureType.json"))?;
        let dtc_tables = load_dtc_tables(&assets.join("data/dtc"))?;
        let calibration_types = load_simple_json(&assets.join("data/CalibrationTypes.json")).unwrap_or_default();

        Ok(DiagnosticDb {
            ecu_families,
            ecu_suppliers,
            tool_types,
            error_responses,
            dtc_failure_types,
            dtc_tables,
            calibration_types,
        })
    }

    pub fn list_ecu_profiles(&self, assets_dir: Option<&Path>) -> Result<Vec<String>> {
        let assets = AssetLocator::discover(assets_dir)?;
        let json_dir = assets.join("json");
        let mut profiles = Vec::new();

        for entry in std::fs::read_dir(json_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                for file_entry in std::fs::read_dir(path)? {
                    let file_entry = file_entry?;
                    let file_path = file_entry.path();
                    // A profile is any file whose content is a JSON object with a
                    // `name` and a `zones` map. The payload ships one profile
                    // without the `.json` suffix (`AIRBAG/RBG_UDS`), so filtering
                    // by extension alone would silently drop it.
                    if !is_ecu_profile_file(&file_path) {
                        continue;
                    }
                    if let Some(name) = file_path.file_stem() {
                        profiles.push(name.to_string_lossy().to_string());
                    }
                }
            }
        }
        profiles.sort();
        profiles.dedup();
        Ok(profiles)
    }

    pub fn load_ecu_profile(&self, name_or_path: &str, assets_dir: Option<&Path>) -> Result<EcuProfile> {
        let assets = AssetLocator::discover(assets_dir)?;
        let path = if Path::new(name_or_path).exists() {
            PathBuf::from(name_or_path)
        } else {
            let json_dir = assets.join("json");
            let mut found = None;
            for entry in std::fs::read_dir(json_dir)? {
                let entry = entry?;
                if entry.path().is_dir() {
                    for file_entry in std::fs::read_dir(entry.path())? {
                        let file_entry = file_entry?;
                        if file_entry.path().file_stem().map_or(false, |s| s == name_or_path) {
                            found = Some(file_entry.path());
                            break;
                        }
                    }
                }
                if found.is_some() { break; }
            }
            found.ok_or_else(|| DbError::AssetNotFound(format!("ECU profile '{}' not found", name_or_path)))?
        };
        EcuProfile::load_from_file(&path, Some(&assets))
    }

    pub fn search_ecus(&self, query: &str, assets_dir: Option<&Path>) -> Result<Vec<String>> {
        let all = self.list_ecu_profiles(assets_dir)?;
        let q = query.to_lowercase();
        Ok(all.into_iter().filter(|s| s.to_lowercase().contains(&q)).collect())
    }

    pub fn get_dtc_table(&self, family_or_path: &str) -> Option<&HashMap<String, String>> {
        self.dtc_tables.get(family_or_path)
            .or_else(|| self.dtc_tables.get(&format!("data/dtc/{}.json", family_or_path)))
    }
}

/// Returns true when the file is an ECU profile: a JSON object carrying both a
/// `name` and a `zones` map. The extension is irrelevant, because the original
/// payload ships `AIRBAG/RBG_UDS` without the `.json` suffix.
fn is_ecu_profile_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    let Ok(content) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) else {
        return false;
    };
    let Some(obj) = value.as_object() else {
        return false;
    };
    obj.contains_key("name") && obj.contains_key("zones")
}

fn load_simple_json(path: &Path) -> Result<HashMap<String, String>> {
    let content = std::fs::read_to_string(path)?;
    let json: serde_json::Value = serde_json::from_str(&content)?;
    let mut map = HashMap::new();
    if let Some(obj) = json.as_object() {
        for (k, v) in obj {
            if k == "_comment" { continue; }
            map.insert(k.clone(), v.as_str().unwrap_or("").to_string());
        }
    }
    Ok(map)
}

fn load_error_responses(path: &Path) -> Result<HashMap<String, String>> {
    let content = std::fs::read_to_string(path)?;
    let json: serde_json::Value = serde_json::from_str(&content)?;
    let mut map = HashMap::new();
    if let Some(obj) = json.as_object() {
        for (k, v) in obj {
            if let Some(name) = v.get("name").and_then(|n| n.as_str()) {
                map.insert(k.clone(), name.to_string());
            }
        }
    }
    Ok(map)
}

fn load_dtc_failure_types(path: &Path) -> Result<HashMap<String, String>> {
    let content = std::fs::read_to_string(path)?;
    let json: serde_json::Value = serde_json::from_str(&content)?;
    let mut map = HashMap::new();
    if let Some(obj) = json.as_object() {
        for (k, v) in obj {
            if let Some(name) = v.get("name").and_then(|n| n.as_str()) {
                map.insert(k.clone(), name.to_string());
            }
        }
    }
    Ok(map)
}

fn load_dtc_tables(dtc_dir: &Path) -> Result<HashMap<String, HashMap<String, String>>> {
    let mut tables = HashMap::new();
    for entry in std::fs::read_dir(dtc_dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().map_or(false, |e| e == "json") {
            let content = std::fs::read_to_string(&path)?;
            let json: serde_json::Value = serde_json::from_str(&content)?;
            let mut map = HashMap::new();
            if let Some(obj) = json.as_object() {
                for (k, v) in obj {
                    if k == "_comment" { continue; }
                    if let Some(name) = v.get("name").and_then(|n| n.as_str()) {
                        map.insert(k.clone(), name.to_string());
                    }
                }
            }
            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            tables.insert(stem.clone(), map.clone());
            tables.insert(format!("data/dtc/{}.json", stem), map);
        }
    }
    Ok(tables)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bundled payload ships 54 ECU profiles: 53 with the `.json` suffix and
    /// `AIRBAG/RBG_UDS`, which has no extension at all.
    #[test]
    fn every_bundled_ecu_profile_is_listed() {
        let db = DiagnosticDb::load_from_assets(None).expect("assets must load");
        let profiles = db.list_ecu_profiles(None).expect("profiles must list");
        assert_eq!(
            profiles.len(),
            54,
            "expected 54 ECU profiles, got {}",
            profiles.len()
        );
    }

    /// The extensionless profile must not be dropped by the listing.
    #[test]
    fn the_profile_without_a_json_suffix_is_listed() {
        let db = DiagnosticDb::load_from_assets(None).expect("assets must load");
        let profiles = db.list_ecu_profiles(None).expect("profiles must list");
        assert!(
            profiles.iter().any(|p| p == "RBG_UDS"),
            "AIRBAG/RBG_UDS is a JSON profile without the .json suffix and must be listed"
        );
    }

    /// And it must be loadable by name, like every other profile.
    #[test]
    fn the_profile_without_a_json_suffix_can_be_loaded() {
        let db = DiagnosticDb::load_from_assets(None).expect("assets must load");
        let profile = db
            .load_ecu_profile("RBG_UDS", None)
            .expect("RBG_UDS must load");
        assert!(!profile.tx_id.is_empty());
    }
}