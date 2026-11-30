use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveParamDef {
    pub id: String,
    pub name: String,
    pub category: String,
    pub tx_id: String,
    pub rx_id: String,
    pub protocol: String,
    pub command_hex: String,
    pub response_prefix: String,
    pub byte_offset: usize,
    pub byte_len: usize,
    pub signed: bool,
    pub scale: f64,
    pub offset: f64,
    pub unit: String,
}

pub fn builtin_live_params() -> Vec<LiveParamDef> {
    vec![
        lp("odometer", "Odometer", "Engine", "752", "652", "CAN", "22DBA2", "62DBA2", 0, 3, false, 0.1, 0.0, "km"),
        lp("battery-voltage", "Battery Voltage", "Electrical", "752", "652", "CAN", "22D401", "62D401", 0, 2, false, 0.01, 0.0, "V"),
        lp("engine-rpm", "Engine RPM", "Engine", "6A8", "688", "CAN", "22D001", "62D001", 0, 2, false, 0.25, 0.0, "rpm"),
        lp("coolant-temp", "Coolant Temperature", "Engine", "6A8", "688", "CAN", "22D002", "62D002", 0, 1, false, 1.0, -40.0, "C"),
        lp("vehicle-speed", "Vehicle Speed", "Chassis", "6A8", "688", "CAN", "22D003", "62D003", 0, 1, false, 1.0, 0.0, "km/h"),
        lp("intake-air-temp", "Intake Air Temperature", "Engine", "6A8", "688", "CAN", "22D004", "62D004", 0, 1, false, 1.0, -40.0, "C"),
        lp("throttle-pos", "Throttle Position", "Engine", "6A8", "688", "CAN", "22D005", "62D005", 0, 1, false, 0.392157, 0.0, "%"),
        lp("fuel-level", "Fuel Level", "Engine", "752", "652", "CAN", "22D402", "62D402", 0, 1, false, 1.0, 0.0, "%"),
        lp("rail-pressure", "Rail Pressure", "Engine", "6A8", "688", "CAN", "22D006", "62D006", 0, 2, false, 0.1, 0.0, "bar"),
        lp("dpf-soot", "DPF Soot Load", "Engine", "6A8", "688", "CAN", "22D010", "62D010", 0, 2, false, 0.1, 0.0, "g"),
        lp("dpf-diff-pressure", "DPF Differential Pressure", "Engine", "6A8", "688", "CAN", "22D011", "62D011", 0, 2, false, 1.0, 0.0, "mbar"),
        lp("adblue-level", "AdBlue Level", "Engine", "6A8", "688", "CAN", "22D012", "62D012", 0, 1, false, 0.5, 0.0, "L"),
        lp("battery-soc", "Battery State of Charge", "Electrical", "752", "652", "CAN", "22D403", "62D403", 0, 1, false, 1.0, 0.0, "%"),
        lp("steering-angle", "Steering Angle", "Chassis", "6AD", "68D", "CAN", "22D501", "62D501", 0, 2, true, 0.1, 0.0, "deg"),
        lp("wheel-speed-fl", "Wheel Speed FL", "Chassis", "6AD", "68D", "CAN", "22D601", "62D601", 0, 2, false, 0.01, 0.0, "km/h"),
        lp("wheel-speed-fr", "Wheel Speed FR", "Chassis", "6AD", "68D", "CAN", "22D602", "62D602", 0, 2, false, 0.01, 0.0, "km/h"),
        lp("wheel-speed-rl", "Wheel Speed RL", "Chassis", "6AD", "68D", "CAN", "22D603", "62D603", 0, 2, false, 0.01, 0.0, "km/h"),
        lp("wheel-speed-rr", "Wheel Speed RR", "Chassis", "6AD", "68D", "CAN", "22D604", "62D604", 0, 2, false, 0.01, 0.0, "km/h"),
        lp("injector-corr-1", "Injector 1 Flow Correction", "Engine", "6A8", "688", "CAN", "22D021", "62D021", 0, 2, true, 0.01, 0.0, "mm3/stroke"),
        lp("injector-corr-2", "Injector 2 Flow Correction", "Engine", "6A8", "688", "CAN", "22D022", "62D022", 0, 2, true, 0.01, 0.0, "mm3/stroke"),
        lp("injector-corr-3", "Injector 3 Flow Correction", "Engine", "6A8", "688", "CAN", "22D023", "62D023", 0, 2, true, 0.01, 0.0, "mm3/stroke"),
        lp("injector-corr-4", "Injector 4 Flow Correction", "Engine", "6A8", "688", "CAN", "22D024", "62D024", 0, 2, true, 0.01, 0.0, "mm3/stroke"),
        lp("turbo-pressure-target", "Turbo Boost Target", "Engine", "6A8", "688", "CAN", "22D025", "62D025", 0, 2, false, 1.0, 0.0, "mbar"),
        lp("turbo-pressure-actual", "Turbo Boost Actual", "Engine", "6A8", "688", "CAN", "22D026", "62D026", 0, 2, false, 1.0, 0.0, "mbar"),
        lp("egr-pos-target", "EGR Valve Target Position", "Engine", "6A8", "688", "CAN", "22D027", "62D027", 0, 1, false, 0.5, 0.0, "%"),
        lp("egr-pos-actual", "EGR Valve Actual Position", "Engine", "6A8", "688", "CAN", "22D028", "62D028", 0, 1, false, 0.5, 0.0, "%"),
        lp("dpf-dist-since-regen", "DPF Distance Since Last Regen", "Engine", "6A8", "688", "CAN", "22D013", "62D013", 0, 2, false, 1.0, 0.0, "km"),
        lp("dpf-exhaust-temp-pre", "DPF Pre-Cat Exhaust Temp", "Engine", "6A8", "688", "CAN", "22D014", "62D014", 0, 2, false, 0.1, -40.0, "C"),
        lp("dpf-exhaust-temp-post", "DPF Post-Cat Exhaust Temp", "Engine", "6A8", "688", "CAN", "22D015", "62D015", 0, 2, false, 0.1, -40.0, "C"),
        lp("eolys-additive-level", "Eolys Additive Remaining", "Engine", "6A8", "688", "CAN", "22D016", "62D016", 0, 1, false, 10.0, 0.0, "mL"),
        lp("ac-pressure", "A/C Refrigerant Pressure", "Electrical", "752", "652", "CAN", "22D404", "62D404", 0, 1, false, 0.1, 0.0, "bar"),
        lp("gearbox-oil-temp", "Gearbox Oil Temperature", "Chassis", "7E1", "7E9", "CAN", "22D701", "62D701", 0, 1, false, 1.0, -40.0, "C"),
    ]
}

fn lp(id: &str, name: &str, category: &str, tx: &str, rx: &str, proto: &str, cmd: &str, resp: &str, off: usize, len: usize, signed: bool, scale: f64, offset: f64, unit: &str) -> LiveParamDef {
    LiveParamDef { id: id.into(), name: name.into(), category: category.into(), tx_id: tx.into(), rx_id: rx.into(), protocol: proto.into(), command_hex: cmd.into(), response_prefix: resp.into(), byte_offset: off, byte_len: len, signed, scale, offset, unit: unit.into() }
}

pub fn find_live_param(id: &str) -> Option<LiveParamDef> {
    builtin_live_params().into_iter().find(|p| p.id.eq_ignore_ascii_case(id))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActuatorDef {
    pub id: String,
    pub name: String,
    pub ecu_name: String,
    pub tx_id: String,
    pub rx_id: String,
    pub protocol: String,
    pub did_hex: String,
    pub adjust_data_hex: String,
    pub default_duration_secs: u64,
    pub requires_engine_off: bool,
    pub safety_note: String,
}

pub fn builtin_actuators() -> Vec<ActuatorDef> {
    vec![
        act("fuel-pump", "Fuel Pump", "ECU", "6A8", "688", "CAN", "E001", "01", 5, false, "Engine must be running"),
        act("cooling-fan-low", "Cooling Fan Low Speed", "ECU", "6A8", "688", "CAN", "E002", "01", 10, false, "Monitor coolant temp"),
        act("cooling-fan-high", "Cooling Fan High Speed", "ECU", "6A8", "688", "CAN", "E002", "02", 10, false, "Monitor coolant temp"),
        act("doors-lock", "Lock Doors", "BCM", "752", "652", "CAN", "E101", "01", 2, false, "Ensure all doors closed"),
        act("doors-unlock", "Unlock Doors", "BCM", "752", "652", "CAN", "E101", "02", 2, false, "Ensure vehicle stationary"),
        act("horn", "Horn", "BCM", "752", "652", "CAN", "E102", "01", 2, false, "Short test only"),
        act("hazards", "Hazard Lights", "BCM", "752", "652", "CAN", "E103", "01", 10, false, "Parking brake engaged"),
        act("wipers-front", "Front Wipers", "BCM", "752", "652", "CAN", "E104", "01", 5, false, "Wipers in park position"),
        act("cluster-gauges", "Cluster Gauges Test", "Cluster", "75F", "65F", "CAN", "E201", "01", 10, false, "Ignition ON only"),
        act("cluster-lamps", "Cluster Warning Lamps", "Cluster", "75F", "65F", "CAN", "E202", "01", 10, false, "Ignition ON only"),
        act("egr-valve", "EGR Valve", "ECU", "6A8", "688", "CAN", "E003", "32", 5, true, "Engine OFF required"),
        act("ac-clutch", "A/C Clutch", "ECU", "6A8", "688", "CAN", "E004", "01", 5, false, "A/C system charged"),
        act("additive-pump", "FAP Additive Pump", "ECU", "6A8", "688", "CAN", "E005", "01", 5, false, "Monitor additive line"),
        act("adblue-injector", "AdBlue Dosing Injector", "ECU", "6A8", "688", "CAN", "E006", "01", 3, false, "Do not spray continuously"),
        act("turbo-solenoid", "Turbo Wastegate Solenoid", "ECU", "6A8", "688", "CAN", "E007", "32", 5, true, "Engine OFF required"),
        act("air-doser", "Intake Air Doser Butterfly", "ECU", "6A8", "688", "CAN", "E008", "32", 5, true, "Engine OFF required"),
        act("headlights-low", "Low Beam Headlights", "BCM", "752", "652", "CAN", "E105", "01", 5, false, "Ignition ON"),
        act("headlights-high", "High Beam Headlights", "BCM", "752", "652", "CAN", "E106", "01", 5, false, "Ignition ON"),
        act("mirrors-fold", "Fold/Unfold Mirrors", "BCM", "752", "652", "CAN", "E107", "01", 3, false, "Clear mirror swing area"),
        act("abs-pump-bleed", "ABS Hydraulic Pump Bleed", "ESP", "6AD", "68D", "CAN", "E301", "01", 5, false, "Keep brake reservoir full"),
    ]
}

fn act(id: &str, name: &str, ecu: &str, tx: &str, rx: &str, proto: &str, did: &str, adj: &str, dur: u64, eng_off: bool, note: &str) -> ActuatorDef {
    ActuatorDef { id: id.into(), name: name.into(), ecu_name: ecu.into(), tx_id: tx.into(), rx_id: rx.into(), protocol: proto.into(), did_hex: did.into(), adjust_data_hex: adj.into(), default_duration_secs: dur, requires_engine_off: eng_off, safety_note: note.into() }
}

pub fn find_actuator(id: &str) -> Option<ActuatorDef> {
    builtin_actuators().into_iter().find(|a| a.id.eq_ignore_ascii_case(id))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutineDef {
    pub id: String,
    pub name: String,
    pub ecu_name: String,
    pub tx_id: String,
    pub rx_id: String,
    pub protocol: String,
    pub bus: String,
    pub rid_hex: String,
    pub start_arg_hex: String,
    pub requires_security: bool,
    pub poll_interval_ms: u64,
    pub timeout_secs: u64,
    pub compatible_families: Vec<String>,
    pub description: String,
}

pub fn builtin_routines() -> Vec<RoutineDef> {
    vec![
        rt("eco-mode-exit", "Eco Mode Exit", "BCM", "752", "652", "CAN", "DIAG", "DF0A", "3C", false, 250, 10, &[], "Exit eco driving mode"),
        rt("visiopark-calibrate", "VisioPark Calibration", "Park Assist", "764", "664", "CAN", "DIAG", "DF0C", "", true, 1000, 120, &[], "Calibrate park assist cameras"),
        rt("battery-register", "Battery Registration", "ECU", "6A8", "688", "CAN", "DIAG", "DF20", "", false, 250, 30, &[], "Register new battery"),
        rt("scr-reset-df2b", "SCR Reset (DF2B)", "ECU", "6A8", "688", "CAN", "DIAG", "DF2B", "", false, 250, 30, &[], "Reset SCR system"),
        rt("scr-reset-dd1e", "SCR Reset (DD1E)", "ECU", "6A8", "688", "CAN", "DIAG", "DD1E", "", false, 250, 30, &[], "Reset SCR system alt"),
        rt("stop-start-off", "Stop-Start Disable", "ECU", "6A8", "688", "CAN", "DIAG", "DFC7", "02", false, 250, 30, &[], "Disable stop-start"),
        rt("stop-start-normal", "Stop-Start Normal", "ECU", "6A8", "688", "CAN", "DIAG", "DFC7", "00", false, 250, 30, &[], "Enable stop-start normal"),
        rt("dpf-regen-request", "DPF Regeneration Request", "ECU", "6A8", "688", "CAN", "DIAG", "DF10", "01", false, 1000, 300, &[], "Request DPF regeneration"),
        rt("steering-angle-cal", "Steering Angle Calibration", "EPS", "6AD", "68D", "CAN", "DIAG", "DF05", "", false, 500, 30, &[], "Calibrate steering angle sensor"),
        rt("throttle-relearn", "Throttle Body Relearn", "ECU", "6A8", "688", "CAN", "DIAG", "DF21", "", false, 500, 30, &[], "Relearn throttle body position"),
        rt("service-interval-reset", "Service Maintenance Reset", "BCM", "752", "652", "CAN", "DIAG", "DF30", "", false, 250, 15, &[], "Reset maintenance distance/time counter"),
        rt("dpf-replace-reset", "DPF Replacement Reset", "ECU", "6A8", "688", "CAN", "DIAG", "DF11", "", false, 250, 30, &[], "Reset soot/ash counters after DPF replacement"),
        rt("eolys-refill-reset", "Eolys Additive Refill Reset", "ECU", "6A8", "688", "CAN", "DIAG", "DF12", "", false, 250, 30, &[], "Reset Eolys additive tank counter"),
        rt("eolys-pump-prime", "Eolys Additive Pump Prime", "ECU", "6A8", "688", "CAN", "DIAG", "DF13", "01", false, 500, 30, &[], "Prime FAP additive circuit"),
        rt("injector-code-write", "Injector IMA Coding", "ECU", "6A8", "688", "CAN", "DIAG", "DF22", "", true, 250, 30, &[], "Write injector calibration code (pass --arg hex)"),
        rt("autoadaptives-reset", "Engine Autoadaptives Reset", "ECU", "6A8", "688", "CAN", "DIAG", "DF23", "", false, 250, 30, &[], "Reset fuel/air/throttle learned adaptations"),
        rt("abs-esp-bleed", "ABS/ESP Secondary Circuit Bleed", "ESP", "6AD", "68D", "CAN", "DIAG", "DF40", "01", false, 500, 60, &[], "Actuate ABS block for secondary brake bleeding"),
        rt("gearbox-clutch-learn", "Gearbox Clutch & Actuator Learn", "BVA", "7E1", "7E9", "CAN", "DIAG", "DF50", "", false, 500, 60, &[], "Perform gearbox clutch touch-point learning"),
        rt("bsi-customer-mode", "BSI Customer/Delivery Mode", "BCM", "752", "652", "CAN", "DIAG", "DF0B", "01", false, 250, 15, &[], "Switch BSI between showroom/park and customer mode"),
        rt("key-learning", "Transponder Key Programming", "BCM", "752", "652", "CAN", "DIAG", "DF60", "", true, 500, 60, &[], "Learn transponder keys (requires PIN / security)"),
    ]
}

fn rt(id: &str, name: &str, ecu: &str, tx: &str, rx: &str, proto: &str, bus: &str, rid: &str, arg: &str, sec: bool, poll: u64, timeout: u64, fam: &[&str], desc: &str) -> RoutineDef {
    RoutineDef { id: id.into(), name: name.into(), ecu_name: ecu.into(), tx_id: tx.into(), rx_id: rx.into(), protocol: proto.into(), bus: bus.into(), rid_hex: rid.into(), start_arg_hex: arg.into(), requires_security: sec, poll_interval_ms: poll, timeout_secs: timeout, compatible_families: fam.iter().map(|s| (*s).into()).collect(), description: desc.into() }
}

pub fn find_routine(id: &str) -> Option<RoutineDef> {
    builtin_routines().into_iter().find(|r| r.id.eq_ignore_ascii_case(id))
}