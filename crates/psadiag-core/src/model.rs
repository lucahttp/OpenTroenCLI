use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalScanEntry {
    pub id: String,
    pub name: String,
    pub family: String,
    pub tx_id: String,
    pub rx_id: String,
    pub bus: String,
    pub protocol: String,
    pub present: bool,
    pub fault_count: usize,
    pub part_number: Option<String>,
    pub supplier: Option<String>,
    pub software_version: Option<String>,
    pub calibration_ref: Option<String>,
    pub profile_hint: Option<String>,
    pub dtc_family: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalScanReport {
    pub scanned_count: usize,
    pub present_count: usize,
    pub total_faults: usize,
    pub battery_voltage: Option<f32>,
    pub ecus: Vec<GlobalScanEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcuIdentInfo {
    pub tx_id: String,
    pub rx_id: String,
    pub protocol: String,
    pub vin: Option<String>,
    pub part_number: Option<String>,
    pub supplier: Option<String>,
    pub production_date: Option<String>,
    pub serial_number: Option<String>,
    pub calibration_ref: Option<String>,
    pub traceability: Option<String>,
    pub raw_zones: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VehicleInfo {
    pub vin: Option<String>,
    pub manufacturer: Option<String>,
    pub mileage_km: Option<f64>,
    pub battery_voltage: Option<f32>,
    pub opr: Option<String>,
    pub build_date: Option<String>,
    pub factory: Option<String>,
    pub bsi_ident: Option<EcuIdentInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecodedDtc {
    pub code: String,
    pub failure_type_byte: String,
    pub failure_type: String,
    pub description: String,
    pub status_byte: String,
    pub status_flags: Vec<String>,
    pub confirmed: bool,
    pub pending: bool,
    pub active: bool,
    pub mil: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DtcReport {
    pub tx_id: String,
    pub rx_id: String,
    pub protocol: String,
    pub dtc_family: Option<String>,
    pub raw_hex: String,
    pub dtcs: Vec<DecodedDtc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoneWriteItemResult {
    pub zone_id: String,
    pub before_hex: Option<String>,
    pub requested_hex: String,
    pub after_hex: Option<String>,
    pub ok: bool,
    pub verified: bool,
    pub dry_run: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoneWriteReport {
    pub ecu_name: String,
    pub dry_run: bool,
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub traceability_written: bool,
    pub traceability_message: String,
    pub cleanup_ok: bool,
    pub items: Vec<ZoneWriteItemResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveSample {
    pub id: String,
    pub name: String,
    pub category: String,
    pub value: f64,
    pub unit: String,
    pub raw_hex: String,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActuatorResult {
    pub actuator_id: String,
    pub did_hex: String,
    pub activated: bool,
    pub returned_to_ecu: bool,
    pub activate_response: String,
    pub return_response: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutineStep {
    pub poll: usize,
    pub status_hex: String,
    pub message: String,
    pub finished: bool,
    pub ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutineResult {
    pub routine_id: String,
    pub rid_hex: String,
    pub ok: bool,
    pub outcome: String,
    pub elapsed_ms: u64,
    pub steps: Vec<RoutineStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashInspection {
    pub path: String,
    pub valid: bool,
    pub family_mux: String,
    pub family_name: String,
    pub cal_type: String,
    pub unlock_key: String,
    pub supplier_code: String,
    pub supplier_name: String,
    pub cal_number: String,
    pub data_records: usize,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashResult {
    pub path: String,
    pub dry_run: bool,
    pub ok: bool,
    pub frames_sent: usize,
    pub total_frames: usize,
    pub zi_written: bool,
    pub elapsed_ms: u64,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyRecoveryResult {
    pub tx_id: String,
    pub rx_id: String,
    pub protocol: String,
    pub session_hex: String,
    pub sa_level: u8,
    pub rounds: usize,
    pub elapsed_ms: u64,
    pub confirmed_keys: Vec<String>,
    pub remaining_candidates: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PinRecoveryResult {
    pub frames_captured: usize,
    pub pairs_matched: usize,
    pub pairs_hex: Vec<(String, String)>,
    pub candidates: Vec<String>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SniffSummary {
    pub total_frames: usize,
    pub unique_ids: Vec<u32>,
    pub elapsed_ms: u64,
    pub sample_frames: Vec<psadiag_transport::CanFrame>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawCommandResult {
    pub sent: String,
    pub received: String,
    pub elapsed_ms: u64,
    pub nrc: Option<(u8, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DtcSnapshot {
    pub dtc_code: String,
    pub snapshot_raw_hex: String,
    pub extended_raw_hex: Option<String>,
    pub mileage_km: Option<f64>,
    pub battery_voltage: Option<f32>,
    pub entries: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClearAllEcuResult {
    pub id: String,
    pub name: String,
    pub tx_id: String,
    pub rx_id: String,
    pub ok: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlobalClearReport {
    pub total_attempted: usize,
    pub cleared_count: usize,
    pub failed_count: usize,
    pub results: Vec<ClearAllEcuResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BsiFaultLogEntry {
    pub index: usize,
    pub dtc_code: String,
    pub status_byte: String,
    pub mileage_km: Option<f64>,
    pub raw_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BsiFaultLogReport {
    pub raw_hex: String,
    pub entries: Vec<BsiFaultLogEntry>,
}
