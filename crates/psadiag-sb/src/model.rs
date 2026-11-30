//! Service Box catalogue data model.
//!
//! Every record carries a `source` field so imported data is always attributable.
//! The dataset format is documented in `DATASET_FORMAT.md`.

use serde::{Deserialize, Serialize};

/// Top-level dataset container (JSON format).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dataset {
    pub format_version: u32,
    pub generated_at: String,
    pub source: String,
    #[serde(default)]
    pub vehicle_models: Vec<VehicleModel>,
    #[serde(default)]
    pub engine_variants: Vec<EngineVariant>,
    #[serde(default)]
    pub parts: Vec<Part>,
    #[serde(default)]
    pub part_groups: Vec<PartGroup>,
    #[serde(default)]
    pub diagrams: Vec<Diagram>,
    #[serde(default)]
    pub manuals: Vec<Manual>,
    #[serde(default)]
    pub torque_specs: Vec<TorqueSpec>,
    #[serde(default)]
    pub maintenance_ops: Vec<MaintenanceOp>,
}

/// Vehicle model / commercial name (e.g. "C4 II", "308 I").
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct VehicleModel {
    pub model_code: String,
    pub brand: Brand,
    pub commercial_name: String,
    pub years_from: u16,
    pub years_to: u16,
    pub platform_code: Option<String>,
    #[serde(default)]
    pub source: String,
}

/// Brand enumeration matching PSA WMI table.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Brand {
    Citroen,
    Peugeot,
    Ds,
    Renault,
    Opel,
    Vauxhall,
    DongfengPsa,
    PsaBrazil,
    PsaArgentina,
    Unknown(String),
}

impl Brand {
    pub fn from_wmi(wmi: &str) -> Self {
        match wmi {
            "VF7" | "VF8" | "VF9" | "VR7" | "VR8" | "VR9" => Brand::Citroen,
            "VF3" | "VF4" | "VF5" | "VF6" | "VR3" | "VR4" | "VR5" | "VR6" => Brand::Peugeot,
            "VF1" | "VF2" | "VR1" | "VR2" => Brand::Renault,
            "VX1" => Brand::Opel,
            "LRB" => Brand::DongfengPsa,
            "9BG" => Brand::PsaBrazil,
            "8AP" => Brand::PsaArgentina,
            w => Brand::Unknown(w.to_string()),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Brand::Citroen => "Citroën",
            Brand::Peugeot => "Peugeot",
            Brand::Ds => "DS",
            Brand::Renault => "Renault",
            Brand::Opel => "Opel",
            Brand::Vauxhall => "Vauxhall",
            Brand::DongfengPsa => "Dongfeng-PSA",
            Brand::PsaBrazil => "PSA Brazil",
            Brand::PsaArgentina => "PSA Argentina",
            Brand::Unknown(s) => s,
        }
    }
}

/// Engine variant linked to vehicle models.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EngineVariant {
    pub code: String,
    pub designation: String,
    pub displacement_cc: u16,
    pub power_kw: u16,
    pub fuel: FuelType,
    pub gearbox: GearboxType,
    pub model_codes: Vec<String>,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum FuelType {
    Petrol,
    Diesel,
    HybridPetrol,
    HybridDiesel,
    Electric,
    Lpg,
    Cng,
    Other(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum GearboxType {
    Manual,
    Automatic,
    Robotized,
    Cvt,
    Other(String),
}

/// Parts catalogue entry (EPC).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub part_number: String,
    pub reference: Option<String>,
    pub designation: String,
    pub group: String,
    pub position: Option<String>,
    pub price_ref: Option<String>,
    pub applies_to_models: Vec<String>,
    #[serde(default)]
    pub source: String,
}

/// Part group / nomenclature hierarchy.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PartGroup {
    pub code: String,
    pub designation: String,
    pub parent_code: Option<String>,
    #[serde(default)]
    pub source: String,
}

/// Wiring diagram entry.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Diagram {
    pub id: String,
    pub title: String,
    pub system: String,
    pub document_ref: Option<String>,
    pub page_from: Option<u16>,
    pub page_to: Option<u16>,
    pub revision: Option<String>,
    pub applies_to_models: Vec<String>,
    #[serde(default)]
    pub source: String,
}

/// Workshop manual entry (TIS).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Manual {
    pub id: String,
    pub title: String,
    pub section: String,
    pub document_ref: Option<String>,
    pub applies_to_models: Vec<String>,
    #[serde(default)]
    pub source: String,
}

/// Torque specification / technical data.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct TorqueSpec {
    pub id: String,
    pub subject: String,
    pub value: String,
    pub unit: String,
    pub applies_to: Vec<String>,
    #[serde(default)]
    pub source: String,
}

/// Maintenance operation (service schedule).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MaintenanceOp {
    pub id: String,
    pub title: String,
    pub interval_km: Option<u32>,
    pub interval_months: Option<u16>,
    pub applies_to: Vec<String>,
    #[serde(default)]
    pub source: String,
}

/// Search result with relevance score.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub kind: SearchKind,
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub model_codes: Vec<String>,
    pub score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum SearchKind {
    Part,
    Diagram,
    Manual,
    TorqueSpec,
    MaintenanceOp,
}

/// Filters for catalogue search.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchFilters {
    pub model_code: Option<String>,
    pub system: Option<String>,
    pub group: Option<String>,
    pub kind: Option<SearchKind>,
}

/// Vehicle identity derived from VIN.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VehicleIdentity {
    pub vin: String,
    pub brand: Brand,
    pub model_candidates: Vec<String>,
    pub build_date: Option<String>,
    pub factory: Option<String>,
    pub opr: Option<String>,
}

impl VehicleIdentity {
    pub fn matches_model(&self, model_code: &str) -> bool {
        self.model_candidates.iter().any(|m| m == model_code)
    }
}

/// Dataset metadata stored in the SQLite `meta` table.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DatasetMeta {
    pub name: String,
    pub format_version: u32,
    pub imported_at: String,
    pub source: String,
    pub vehicle_models_count: usize,
    pub engine_variants_count: usize,
    pub parts_count: usize,
    pub part_groups_count: usize,
    pub diagrams_count: usize,
    pub manuals_count: usize,
    pub torque_specs_count: usize,
    pub maintenance_ops_count: usize,
}

impl DatasetMeta {
    pub fn from_dataset(name: String, ds: &Dataset) -> Self {
        let imported_at = chrono::Utc::now().to_rfc3339();
        Self {
            name,
            format_version: ds.format_version,
            imported_at,
            source: ds.source.clone(),
            vehicle_models_count: ds.vehicle_models.len(),
            engine_variants_count: ds.engine_variants.len(),
            parts_count: ds.parts.len(),
            part_groups_count: ds.part_groups.len(),
            diagrams_count: ds.diagrams.len(),
            manuals_count: ds.manuals.len(),
            torque_specs_count: ds.torque_specs.len(),
            maintenance_ops_count: ds.maintenance_ops.len(),
        }
    }
}

/// CSV header mapping for parts import.
/// Expected columns: part_number,reference,designation,group,position,price_ref,applies_to_models,source
pub const PARTS_CSV_HEADERS: &[&str] = &[
    "part_number",
    "reference",
    "designation",
    "group",
    "position",
    "price_ref",
    "applies_to_models",
    "source",
];