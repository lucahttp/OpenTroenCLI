use crate::model::*;
use psadiag_db::zone_decode::DecodedZone;
use psadiag_transport::{AdapterInfo, CanFrame, DetectedDevice, EcuTarget, TransportConfig};
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

fn default_soft() -> String {
    "soft".to_string()
}

fn default_interval() -> u64 {
    250
}

fn default_sniff_ms() -> u64 {
    5_000
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum Req {
    Ping,
    DiscoverDevices {
        #[serde(default)]
        awroot: Option<String>,
    },
    Connect(TransportConfig),
    Disconnect,
    AdapterInfo,
    ListEcus,
    VehicleInfo {
        #[serde(default)]
        opr: Option<String>,
    },
    GlobalScan {
        #[serde(default)]
        bus: Option<String>,
    },
    ReadDtcs {
        target: EcuTarget,
        #[serde(default)]
        dtc_family: Option<String>,
    },
    ClearDtcs {
        target: EcuTarget,
        #[serde(default)]
        confirmed: bool,
    },
    ReadZones {
        ecu_profile: String,
        #[serde(default)]
        zones: Option<Vec<String>>,
        #[serde(default)]
        bus: Option<String>,
    },
    WriteZones {
        ecu_profile: String,
        items: Vec<(String, String)>,
        #[serde(default)]
        key: Option<String>,
        #[serde(default = "default_true")]
        write_traceability: bool,
        #[serde(default)]
        dry_run: bool,
        #[serde(default)]
        confirmed: bool,
        #[serde(default)]
        bus: Option<String>,
    },
    ReadLiveOnce {
        param_ids: Vec<String>,
    },
    StartLiveWatch {
        param_ids: Vec<String>,
        #[serde(default = "default_interval")]
        interval_ms: u64,
        #[serde(default)]
        max_samples: Option<usize>,
    },
    RunActuator {
        actuator_id: String,
        #[serde(default)]
        duration_secs: Option<u64>,
        #[serde(default)]
        confirmed: bool,
    },
    RunRoutine {
        routine_id: String,
        #[serde(default)]
        key: Option<String>,
        #[serde(default)]
        arg_hex: Option<String>,
        #[serde(default)]
        confirmed: bool,
    },
    ResetEcu {
        target: EcuTarget,
        #[serde(default = "default_soft")]
        reset_type: String,
        #[serde(default)]
        ecu_name: Option<String>,
        #[serde(default)]
        confirmed: bool,
    },
    ReadEcuIdent {
        target: EcuTarget,
    },
    ClearAllDtcs {
        #[serde(default)]
        bus: Option<String>,
        #[serde(default)]
        confirmed: bool,
    },
    ReadDtcSnapshot {
        target: EcuTarget,
        dtc_code: String,
    },
    ReadBsiFaultLog,
    InspectFlash {
        path: String,
    },
    FlashEcu {
        target: EcuTarget,
        path: String,
        #[serde(default)]
        dry_run: bool,
        #[serde(default)]
        confirmed: bool,
    },
    RecoverKey {
        target: EcuTarget,
        #[serde(default)]
        start_key: Option<u16>,
        #[serde(default)]
        end_key: Option<u16>,
        #[serde(default)]
        max_rounds: Option<usize>,
    },
    SniffPin {
        #[serde(default = "default_sniff_ms")]
        duration_ms: u64,
    },
    SniffCan {
        #[serde(default)]
        filter_ids: Vec<u16>,
        #[serde(default = "default_sniff_ms")]
        duration_ms: u64,
    },
    RawCommand {
        #[serde(default)]
        target: Option<EcuTarget>,
        command_hex: String,
    },
    Cancel {
        op_id: String,
    },
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data", rename_all = "snake_case")]
pub enum Resp {
    Pong,
    Devices(Vec<DetectedDevice>),
    Connected(AdapterInfo),
    Disconnected,
    AdapterInfo(Option<AdapterInfo>),
    EcuList(Vec<String>),
    VehicleInfo(VehicleInfo),
    ScanProgress {
        op_id: String,
        current: usize,
        total: usize,
        ecu: String,
    },
    ScanComplete {
        op_id: String,
        report: GlobalScanReport,
    },
    Dtcs(DtcReport),
    DtcsCleared {
        ok: bool,
    },
    ZoneProgress {
        op_id: String,
        current: usize,
        total: usize,
        zone_id: String,
    },
    ZonesRead {
        op_id: String,
        zones: Vec<DecodedZone>,
    },
    ZonesWritten {
        op_id: String,
        report: ZoneWriteReport,
    },
    LiveSamples {
        op_id: String,
        samples: Vec<LiveSample>,
    },
    LiveDone {
        op_id: String,
        count: usize,
    },
    ActuatorDone(ActuatorResult),
    RoutineStep {
        op_id: String,
        step: RoutineStep,
    },
    RoutineDone {
        op_id: String,
        result: RoutineResult,
    },
    EcuResetDone {
        ok: bool,
        response: String,
    },
    EcuIdent(EcuIdentInfo),
    AllDtcsCleared {
        op_id: String,
        report: GlobalClearReport,
    },
    DtcSnapshot(DtcSnapshot),
    BsiFaultLog(BsiFaultLogReport),
    FlashInspected(FlashInspection),
    FlashProgress {
        op_id: String,
        percent: u8,
        frame: usize,
        total: usize,
    },
    FlashDone {
        op_id: String,
        result: FlashResult,
    },
    KeyProgress {
        op_id: String,
        round: usize,
        remaining: usize,
    },
    KeyDone {
        op_id: String,
        result: KeyRecoveryResult,
    },
    CanFrame {
        op_id: String,
        frame: CanFrame,
    },
    PinDone {
        op_id: String,
        result: PinRecoveryResult,
    },
    SniffDone {
        op_id: String,
        summary: SniffSummary,
    },
    RawResult(RawCommandResult),
    Cancelled {
        op_id: String,
    },
    Log {
        level: String,
        message: String,
    },
    Error {
        op_id: Option<String>,
        code: i32,
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcRequest {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(flatten)]
    pub req: Req,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(flatten)]
    pub resp: Resp,
}
