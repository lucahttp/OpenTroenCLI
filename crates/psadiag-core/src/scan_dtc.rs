use crate::error::{CoreError, Result};
use crate::model::{ClearAllEcuResult, DecodedDtc, DtcReport, DtcSnapshot, EcuIdentInfo, GlobalClearReport, GlobalScanEntry, GlobalScanReport, VehicleInfo, BsiFaultLogEntry, BsiFaultLogReport};
use crate::session::DiagSession;
use psadiag_db::builtins_ecus::known_ecu_addresses;
use psadiag_db::catalog::DiagnosticDb;
use psadiag_proto::dtc::{parse_kwp_dtc, parse_uds_dtc};
use psadiag_proto::hexutil::{hex_to_bytes, bytes_to_hex};
use psadiag_proto::vin::{decode_opr, decode_vin};
use psadiag_transport::{BusKind, EcuTarget, ProtocolKind, Transport};
use std::sync::atomic::{AtomicBool, Ordering};

const LETTERS: [char; 4] = ['P', 'C', 'B', 'U'];

fn uds_records(bytes: &[u8]) -> Vec<(String, u8, u8)> {
    let mut out = Vec::new();
    if bytes.len() >= 2 && bytes[0] == 0x59 && bytes[1] == 0x02 {
        let rest = &bytes[2..];
        if !rest.is_empty() {
            let (_mask_offset, records) = if rest.len() % 4 == 0 {
                (0, rest)
            } else if rest.len() > 1 && (rest.len() - 1) % 4 == 0 {
                (1, &rest[1..])
            } else {
                (0, &[][..])
            };
            if !records.is_empty() {
                for chunk in records.chunks(4) {
                    let h = chunk[0];
                    let m = chunk[1];
                    let ftb = chunk[2];
                    let status = chunk[3];
                    let letter = LETTERS[((h >> 6) & 3) as usize];
                    let number = ((h & 0x3F) as u16) << 8 | m as u16;
                    out.push((format!("{}{:04X}", letter, number), ftb, status));
                }
                return out;
            }
        }
    }
    if let Ok(dtcs) = parse_uds_dtc(bytes) {
        for d in dtcs {
            let h = (d.code >> 16) as u8;
            let m = (d.code >> 8) as u8;
            let ftb = d.code as u8;
            let status = d.status;
            let letter = LETTERS[((h >> 6) & 3) as usize];
            let number = ((h & 0x3F) as u16) << 8 | m as u16;
            out.push((format!("{}{:04X}", letter, number), ftb, status));
        }
    }
    out
}

fn kwp_records(bytes: &[u8]) -> Vec<(String, u8, u8)> {
    let mut out = Vec::new();
    if let Ok(dtcs) = parse_kwp_dtc(bytes) {
        for d in dtcs {
            let h = (d.code >> 16) as u8;
            let m = (d.code >> 8) as u8;
            let ftb = d.code as u8;
            let status = d.status;
            let letter = LETTERS[((h >> 6) & 3) as usize];
            let number = ((h & 0x3F) as u16) << 8 | m as u16;
            out.push((format!("{}{:04X}", letter, number), ftb, status));
        }
    }
    out
}

pub fn decode_dtc_hex(raw_hex: &str, protocol: ProtocolKind, db: &DiagnosticDb, dtc_family: Option<&str>) -> Vec<DecodedDtc> {
    let bytes = match hex_to_bytes(raw_hex) {
        Ok(b) => b,
        Err(_) => return Vec::new(),
    };
    let records = match protocol {
        ProtocolKind::Uds => uds_records(&bytes),
        _ => kwp_records(&bytes),
    };
    let dtc_table = dtc_family.and_then(|f| db.get_dtc_table(f));
    records
        .into_iter()
        .map(|(code, ftb, status)| {
            let description = dtc_table
                .and_then(|t| t.get(&code))
                .cloned()
                .unwrap_or_else(|| "Unknown fault code".into());
            let failure_type = db
                .dtc_failure_types
                .get(&format!("{:02X}", ftb))
                .cloned()
                .unwrap_or_else(|| "No Sub Type Information".into());
            let status_byte = format!("{:02X}", status);
            let mut status_flags = Vec::new();
            if status & 0x01 != 0 { status_flags.push("Test Failed".into()); }
            if status & 0x02 != 0 { status_flags.push("Failed This Cycle".into()); }
            if status & 0x04 != 0 { status_flags.push("Pending".into()); }
            if status & 0x08 != 0 { status_flags.push("Confirmed".into()); }
            if status & 0x10 != 0 { status_flags.push("Not Completed Since Clear".into()); }
            if status & 0x20 != 0 { status_flags.push("Failed Since Clear".into()); }
            if status & 0x40 != 0 { status_flags.push("Not Completed This Cycle".into()); }
            if status & 0x80 != 0 { status_flags.push("Warning Indicator / MIL".into()); }
            DecodedDtc {
                code,
                failure_type_byte: format!("{:02X}", ftb),
                failure_type,
                description,
                status_byte,
                status_flags,
                confirmed: status & 0x08 != 0,
                pending: status & 0x04 != 0,
                active: status & 0x01 != 0,
                mil: status & 0x80 != 0,
            }
        })
        .collect()
}

pub fn read_dtcs(transport: &mut dyn Transport, db: &DiagnosticDb, target: &EcuTarget, dtc_family: Option<&str>) -> Result<DtcReport> {
    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    session.select_ecu(target)?;
    let _ = session.open_diag_session(target.protocol)?;
    let cmd = match target.protocol {
        ProtocolKind::Uds => "190209",
        _ => "17FF00",
    };
    let raw = session.exchange(cmd, 1)?;
    DiagSession::check_nrc(&raw)?;
    if raw.trim().is_empty() {
        let _ = session.close_diag_session(target.protocol);
        return Err(CoreError::Internal("no response from ECU reading DTCs".into()));
    }
    let _ = session.close_diag_session(target.protocol);
    let dtcs = decode_dtc_hex(&raw, target.protocol, db, dtc_family);
    Ok(DtcReport {
        tx_id: target.tx_id.clone(),
        rx_id: target.rx_id.clone(),
        protocol: target.protocol.as_str().to_string(),
        dtc_family: dtc_family.map(|s| s.to_string()),
        raw_hex: raw,
        dtcs,
    })
}

pub fn clear_dtcs(transport: &mut dyn Transport, target: &EcuTarget, confirmed: bool) -> Result<bool> {
    if !confirmed {
        return Err(CoreError::SafetyConfirmationRequired(
            "Clearing DTCs requires confirmed=true / --yes".into(),
        ));
    }
    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    session.select_ecu(target)?;
    let _ = session.open_diag_session(target.protocol)?;
    let cmd = match target.protocol {
        ProtocolKind::Uds => "14FFFFFF",
        _ => "14FF00",
    };
    let reply = session.exchange(cmd, 1)?;
    DiagSession::check_nrc(&reply)?;
    let _ = session.close_diag_session(target.protocol);
    Ok(reply.starts_with("54"))
}

pub fn read_ecu_ident(transport: &mut dyn Transport, db: &DiagnosticDb, target: &EcuTarget) -> Result<EcuIdentInfo> {
    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    session.select_ecu(target)?;
    let _ = session.open_diag_session(target.protocol)?;
    let (vin, part_number, supplier, production_date, serial_number, calibration_ref, traceability, raw_zones) = if target.protocol == ProtocolKind::Uds {
        let mut raw_zones = Vec::new();
        let dids = ["F190", "F080", "F0FE", "F18B", "F18C", "2901"];
        let mut vin = None;
        let mut part_number = None;
        let mut supplier = None;
        let mut production_date = None;
        let mut serial_number = None;
        let mut calibration_ref = None;
        let mut traceability = None;
        for did in dids {
            let resp = session.exchange(&format!("22{}", did), 1)?;
            raw_zones.push((did.into(), resp.clone()));
            let data = resp.strip_prefix("62").unwrap_or(&resp);
            if data.len() >= 4 && &data[..4] == did {
                let payload = &data[4..];
                match did {
                    "F190" => {
                        let bytes = hex_to_bytes(payload).unwrap_or_default();
                        vin = Some(String::from_utf8_lossy(&bytes).trim().to_string());
                    }
                    "F080" => {
                        let bytes = hex_to_bytes(payload).unwrap_or_default();
                        if bytes.len() >= 5 {
                            part_number = Some(bytes_to_hex(&bytes[..5]));
                        }
                    }
                    "F0FE" => {
                        let bytes = hex_to_bytes(payload).unwrap_or_default();
                        if bytes.len() > 4 {
                            let sup_code = format!("{:02X}", bytes[4]);
                            supplier = db.ecu_suppliers.get(&sup_code).cloned();
                            if bytes.len() >= 25 {
                                production_date = Some(format!(
                                    "96{}80",
                                    bytes_to_hex(&bytes[21..25])
                                ));
                            }
                        }
                    }
                    "F18C" => {
                        let bytes = hex_to_bytes(payload).unwrap_or_default();
                        serial_number = Some(bytes_to_hex(&bytes));
                    }
                    "F18B" => {
                        calibration_ref = Some(payload.to_string());
                    }
                    "2901" => {
                        traceability = Some(payload.to_string());
                    }
                    _ => {}
                }
            }
        }
        (vin, part_number, supplier, production_date, serial_number, calibration_ref, traceability, raw_zones)
    } else {
        let mut raw_zones = Vec::new();
        let dids = ["80", "FE", "81", "82"];
        let vin = None;
        let mut part_number = None;
        let mut supplier = None;
        let mut production_date = None;
        let mut serial_number = None;
        let calibration_ref = None;
        let traceability = None;
        for did in dids {
            let resp = session.exchange(&format!("21{}", did), 1)?;
            raw_zones.push((did.into(), resp.clone()));
            let data = resp.strip_prefix("61").unwrap_or(&resp);
            if data.len() >= 2 && &data[..2] == did {
                let payload = &data[2..];
                match did {
                    "80" => {
                        let bytes = hex_to_bytes(payload).unwrap_or_default();
                        if bytes.len() >= 5 {
                            part_number = Some(bytes_to_hex(&bytes[..5]));
                        }
                    }
                    "FE" => {
                        let bytes = hex_to_bytes(payload).unwrap_or_default();
                        if bytes.len() > 4 {
                            let sup_code = format!("{:02X}", bytes[4]);
                            supplier = db.ecu_suppliers.get(&sup_code).cloned();
                        }
                    }
                    "81" => {
                        let bytes = hex_to_bytes(payload).unwrap_or_default();
                        production_date = Some(bytes_to_hex(&bytes));
                    }
                    "82" => {
                        let bytes_val = hex_to_bytes(payload).unwrap_or_default();
                        serial_number = Some(bytes_to_hex(&bytes_val));
                    }
                    _ => {}
                }
            }
        }
        (vin, part_number, supplier, production_date, serial_number, calibration_ref, traceability, raw_zones)
    };
    let _ = session.close_diag_session(target.protocol);
    Ok(EcuIdentInfo {
        tx_id: target.tx_id.clone(),
        rx_id: target.rx_id.clone(),
        protocol: target.protocol.as_str().to_string(),
        vin,
        part_number,
        supplier,
        production_date,
        serial_number,
        calibration_ref,
        traceability,
        raw_zones,
    })
}

pub fn read_vehicle_info(transport: &mut dyn Transport, db: &DiagnosticDb, opr: Option<&str>) -> Result<VehicleInfo> {
    let battery_voltage = transport.read_analog_voltage(0).ok().flatten();
    let bsi = EcuTarget::new("752", "652", ProtocolKind::Uds, BusKind::Diag);
    let ident = read_ecu_ident(transport, db, &bsi)?;
    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    session.select_ecu(&bsi)?;
    let _ = session.open_diag_session(ProtocolKind::Uds)?;
    let mileage = session.exchange("22DBA2", 1)?;
    let mileage_km = mileage
        .strip_prefix("62DBA2")
        .and_then(|h| hex_to_bytes(h).ok())
        .and_then(|b| {
            if b.len() == 3 {
                let km = u32::from_be_bytes([0, b[0], b[1], b[2]]) as f64 / 10.0;
                Some(km)
            } else {
                None
            }
        });
    let _ = session.close_diag_session(ProtocolKind::Uds);
    let manufacturer = ident.vin.as_ref().and_then(|v| decode_vin(v).ok().map(|vi| vi.manufacturer));
    let (build_date, factory) = if let Some(opr_str) = opr {
        decode_opr(opr_str).ok().map(|o| (Some(o.date), Some(o.factory_name))).unwrap_or((None, None))
    } else {
        (None, None)
    };
    let vin = ident.vin.clone();
    Ok(VehicleInfo {
        vin,
        manufacturer,
        mileage_km,
        battery_voltage,
        opr: opr.map(|s| s.to_string()),
        build_date,
        factory,
        bsi_ident: Some(ident),
    })
}

pub fn global_scan(
    transport: &mut dyn Transport,
    db: &DiagnosticDb,
    bus_filter: Option<BusKind>,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(usize, usize, &str),
) -> Result<GlobalScanReport> {
    let ecus = known_ecu_addresses();
    let total = ecus.len();
    let mut entries = Vec::new();
    let mut present_count = 0;
    let mut total_faults = 0;
    for (i, ecu) in ecus.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        on_progress(i + 1, total, &ecu.id);
        let timeout_ms = transport.default_timeout();
        let bus = ecu.bus.parse().unwrap_or(BusKind::Auto);
        if let Some(filter) = bus_filter {
            if filter != BusKind::Auto && filter != bus {
                continue;
            }
        }
        let protocol = ecu.protocol.parse().unwrap_or(ProtocolKind::Uds);
        let target = EcuTarget::new(&ecu.tx_id, &ecu.rx_id, protocol, bus);
        let mut session = DiagSession::new(transport, timeout_ms);
        let mut present = false;
        let mut fault_count = 0;
        let mut part_number = None;
        let mut supplier = None;
        let software_version = None;
        let calibration_ref = None;
        let mut error = None;
        if session.select_ecu(&target).is_ok() {
            if session.open_diag_session(target.protocol).is_ok() {
                present = true;
                present_count += 1;
                if let Ok(resp) = session.exchange("22F080", 1) {
                    if let Some(bytes) = resp.strip_prefix("62F080").and_then(|h| hex_to_bytes(h).ok()) {
                        if bytes.len() >= 5 {
                            part_number = Some(bytes_to_hex(&bytes[..5]));
                        }
                    }
                }
                if let Ok(resp) = session.exchange("22F0FE", 1) {
                    if let Some(bytes) = resp.strip_prefix("62F0FE").and_then(|h| hex_to_bytes(h).ok()) {
                        if bytes.len() > 4 {
                            let sup_code = format!("{:02X}", bytes[4]);
                            supplier = db.ecu_suppliers.get(&sup_code).cloned();
                        }
                    }
                }
                let raw = match protocol {
                    ProtocolKind::Uds => session.exchange("190209", 1).unwrap_or_default(),
                    _ => session.exchange("17FF00", 1).unwrap_or_default(),
                };
                let dtcs = decode_dtc_hex(&raw, protocol, db, ecu.dtc_family.as_deref());
                fault_count = dtcs.len();
                total_faults += fault_count;
            }
        }
        let _ = session.close_diag_session(target.protocol);
        if !present {
            error = Some("ECU not responding".into());
        }
        entries.push(GlobalScanEntry {
            id: ecu.id.clone(),
            name: ecu.name.clone(),
            family: ecu.family.clone(),
            tx_id: ecu.tx_id.clone(),
            rx_id: ecu.rx_id.clone(),
            bus: ecu.bus.clone(),
            protocol: ecu.protocol.clone(),
            present,
            fault_count,
            part_number,
            supplier,
            software_version,
            calibration_ref,
            profile_hint: ecu.profile_hint.clone(),
            dtc_family: ecu.dtc_family.clone(),
            error,
        });
    }
    let battery_voltage = transport.read_analog_voltage(0).ok().flatten();
    Ok(GlobalScanReport {
        scanned_count: total,
        present_count,
        total_faults,
        battery_voltage,
        ecus: entries,
    })
}

fn dtc_str_to_hex6(dtc_code: &str) -> Result<String> {
    let cleaned = dtc_code.trim().to_uppercase().replace("0X", "").replace("0x", "").replace(" ", "");
    if cleaned.len() == 6 && cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(cleaned);
    }
    if cleaned.len() == 5 && "PCBU".contains(cleaned.chars().next().unwrap()) {
        let letter = cleaned.chars().next().unwrap();
        let num_str = &cleaned[1..];
        if num_str.chars().all(|c| c.is_ascii_hexdigit()) {
            let num = u16::from_str_radix(num_str, 16).map_err(|_| CoreError::Validation("Invalid DTC number".into()))?;
            let high_nibble = "PCBU".chars().position(|c| c == letter).unwrap() as u16;
            let dtc_val = ((high_nibble & 0x03) << 14) | (num & 0x3FFF);
            return Ok(format!("{:04X}00", dtc_val));
        }
    }
    if cleaned.len() == 4 && cleaned.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(format!("{}00", cleaned));
    }
    Err(CoreError::Validation(format!("Invalid DTC code format: {}", dtc_code)))
}

pub fn clear_all_dtcs(
    transport: &mut dyn Transport,
    _db: &DiagnosticDb,
    bus_filter: Option<BusKind>,
    confirmed: bool,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(usize, usize, &str),
) -> Result<GlobalClearReport> {
    if !confirmed {
        return Err(CoreError::SafetyConfirmationRequired("Clearing all DTCs requires confirmed=true / --yes".into()));
    }
    let timeout_ms = transport.default_timeout();
    let ecus = known_ecu_addresses();
    let total = ecus.len();
    let mut results = Vec::new();
    let mut cleared_count = 0;
    let mut failed_count = 0;
    for (i, ecu) in ecus.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        on_progress(i + 1, total, &ecu.id);
        let bus = ecu.bus.parse().unwrap_or(BusKind::Auto);
        if let Some(filter) = bus_filter {
            if filter != BusKind::Auto && filter != bus {
                continue;
            }
        }
        let protocol = ecu.protocol.parse().unwrap_or(ProtocolKind::Uds);
        let target = EcuTarget::new(&ecu.tx_id, &ecu.rx_id, protocol, bus);
        let mut session = DiagSession::new(transport, timeout_ms);
        let mut present = false;
        if session.select_ecu(&target).is_ok() {
            if session.open_diag_session(target.protocol).is_ok() {
                present = true;
            }
        }
        let _ = session.close_diag_session(target.protocol);
        if !present {
            results.push(ClearAllEcuResult {
                id: ecu.id.clone(),
                name: ecu.name.clone(),
                tx_id: ecu.tx_id.clone(),
                rx_id: ecu.rx_id.clone(),
                ok: false,
                error: Some("ECU not responding".into()),
            });
            failed_count += 1;
            continue;
        }
        match clear_dtcs(transport, &target, true) {
            Ok(ok) => {
                results.push(ClearAllEcuResult {
                    id: ecu.id.clone(),
                    name: ecu.name.clone(),
                    tx_id: ecu.tx_id.clone(),
                    rx_id: ecu.rx_id.clone(),
                    ok,
                    error: if ok { None } else { Some("Clear DTCs command failed".into()) },
                });
                if ok { cleared_count += 1; } else { failed_count += 1; }
            }
            Err(e) => {
                results.push(ClearAllEcuResult {
                    id: ecu.id.clone(),
                    name: ecu.name.clone(),
                    tx_id: ecu.tx_id.clone(),
                    rx_id: ecu.rx_id.clone(),
                    ok: false,
                    error: Some(e.to_string()),
                });
                failed_count += 1;
            }
        }
    }
    Ok(GlobalClearReport {
        total_attempted: results.len(),
        cleared_count,
        failed_count,
        results,
    })
}

pub fn read_dtc_snapshot(
    transport: &mut dyn Transport,
    target: &EcuTarget,
    dtc_code: &str,
) -> Result<DtcSnapshot> {
    let hex6 = dtc_str_to_hex6(dtc_code)?;
    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    session.select_ecu(target)?;
    session.open_diag_session(target.protocol)?;
    let (snapshot_raw_hex, extended_raw_hex) = match target.protocol {
        ProtocolKind::Uds => {
            let snapshot = session.exchange(&format!("1904{}FF", hex6), 1)?;
            let extended = session.exchange(&format!("1906{}FF", hex6), 1)?;
            let ext = if extended.starts_with("7F") { None } else { Some(extended) };
            (snapshot, ext)
        }
        _ => {
            let snapshot = session.exchange("1201", 1)?;
            (snapshot, None)
        }
    };
    session.close_diag_session(target.protocol)?;
    let mut entries = Vec::new();
    let mut mileage_km = None;
    let mut battery_voltage = None;
    if snapshot_raw_hex.len() >= 8 {
        let data = &snapshot_raw_hex;
        if let Some(idx) = data.find("DBA2") {
            let after = &data[idx + 4..];
            if after.len() >= 6 {
                if let Ok(bytes) = hex_to_bytes(&after[..6]) {
                    if bytes.len() == 3 {
                        let km = u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]) as f64 / 10.0;
                        mileage_km = Some(km);
                        entries.push(("Mileage".into(), format!("{:.1} km", km)));
                    }
                }
            }
        }
        if let Some(idx) = data.find("D401") {
            let after = &data[idx + 4..];
            if after.len() >= 4 {
                if let Ok(bytes) = hex_to_bytes(&after[..4]) {
                    if bytes.len() == 2 {
                        let v = u16::from_be_bytes([bytes[0], bytes[1]]) as f32 / 100.0;
                        battery_voltage = Some(v);
                        entries.push(("Battery Voltage".into(), format!("{:.2} V", v)));
                    }
                }
            }
        }
    }
    Ok(DtcSnapshot {
        dtc_code: dtc_code.to_string(),
        snapshot_raw_hex,
        extended_raw_hex,
        mileage_km,
        battery_voltage,
        entries,
    })
}

pub fn read_bsi_fault_log(
    transport: &mut dyn Transport,
) -> Result<BsiFaultLogReport> {
    let target = EcuTarget::new("752", "652", ProtocolKind::Uds, BusKind::Diag);
    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    session.select_ecu(&target)?;
    session.open_diag_session(target.protocol)?;
    let mut resp = session.exchange("22F081", 1)?;
    if resp.starts_with("7F") {
        resp = session.exchange("22F080", 1)?;
    }
    session.close_diag_session(target.protocol)?;
    let raw_hex = resp.clone();
    let data = resp.strip_prefix("62F081").or_else(|| resp.strip_prefix("62F080")).unwrap_or(&resp);
    let mut entries = Vec::new();
    if data.len() % 16 == 0 && !data.is_empty() {
        for (i, chunk) in data.as_bytes().chunks(16).enumerate() {
            let chunk_str = std::str::from_utf8(chunk).unwrap_or("");
            if chunk_str.len() == 16 {
                if let Ok(bytes) = hex_to_bytes(chunk_str) {
                    if bytes.len() == 8 {
                        let h = bytes[0];
                        let m = bytes[1];
                        let _ftb = bytes[2];
                        let status = bytes[3];
                        let letter = LETTERS[((h >> 6) & 3) as usize];
                        let number = ((h & 0x3F) as u16) << 8 | m as u16;
                        let dtc_code = format!("{}{:04X}", letter, number);
                        let status_byte = format!("{:02X}", status);
                        let mileage_km = if bytes[4..].iter().any(|&b| b != 0) {
                            let km = u32::from_be_bytes([0, bytes[4], bytes[5], bytes[6]]) as f64 / 10.0;
                            Some(km)
                        } else {
                            None
                        };
                        entries.push(BsiFaultLogEntry {
                            index: i,
                            dtc_code,
                            status_byte,
                            mileage_km,
                            raw_hex: chunk_str.to_string(),
                        });
                    }
                }
            }
        }
    }
    Ok(BsiFaultLogReport { raw_hex, entries })
}