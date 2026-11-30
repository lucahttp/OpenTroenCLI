use crate::error::{CoreError, Result};
use crate::model::{LiveSample, ActuatorResult, RoutineResult, FlashInspection, FlashResult, RoutineStep};
use psadiag_db::{DiagnosticDb, LiveParamDef, ActuatorDef};
use psadiag_proto::crc::crc16_x25;
use psadiag_proto::hexutil::{hex_to_bytes, bytes_to_hex, hex_to_u16, normalize_hex};
use psadiag_proto::srec::{parse_srec_file, SRecord};
use psadiag_transport::{EcuTarget, ProtocolKind, BusKind, Transport};
use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};
use tokio::time::sleep;

fn protocol_of(s: &str) -> ProtocolKind {
    s.parse().unwrap_or(ProtocolKind::Uds)
}

fn bus_of(s: &str) -> BusKind {
    s.parse().unwrap_or(BusKind::Diag)
}

async fn poll_erase(session: &mut crate::session::DiagSession<'_>, cmd: &str, poll: &str, deadline: Instant) -> Result<String> {
    let mut reply = session.exchange(cmd, 0)?;
    loop {
        if deadline <= Instant::now() {
            return Err(CoreError::Validation("erase timeout".into()));
        }
        if reply.len() >= 10 {
            let status = &reply[8..10];
            if status == "02" || status == "03" {
                return Ok(reply);
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
        reply = session.exchange(poll, 0)?;
    }
}

async fn actuate(
    transport: &mut dyn Transport,
    target: EcuTarget,
    def: &ActuatorDef,
    duration_secs: u64,
    confirmed: bool,
) -> Result<ActuatorResult> {
    if !confirmed {
        return Err(CoreError::SafetyConfirmationRequired(def.safety_note.clone()));
    }
    let start = Instant::now();
    let timeout_ms = transport.default_timeout();
    let mut session = crate::session::DiagSession::new(transport, timeout_ms);
    session.select_ecu(&target)?;
    session.start_keep_alive(target.protocol)?;
    let (activate_cmd, return_cmd) = match target.protocol {
        ProtocolKind::Uds => (
            format!("2F{}03{}", def.did_hex, def.adjust_data_hex),
            format!("2F{}00", def.did_hex),
        ),
        _ => (
            format!("30{}07{}", def.did_hex, def.adjust_data_hex),
            format!("30{}00", def.did_hex),
        ),
    };
    let activate_resp = session.exchange(&activate_cmd, 0).unwrap_or_default();
    if duration_secs > 0 {
        sleep(Duration::from_secs(duration_secs)).await;
    }
    let return_resp = session.exchange(&return_cmd, 0).unwrap_or_default();
    let _ = session.stop_keep_alive();
    let _ = session.close_diag_session(target.protocol);
    let activated = (activate_resp.starts_with("6F") || activate_resp.starts_with("7B")) && !activate_resp.starts_with("7F");
    let returned = (return_resp.starts_with("6F") || return_resp.starts_with("7B")) && !return_resp.starts_with("7F");
    Ok(ActuatorResult {
        actuator_id: def.id.clone(),
        did_hex: def.did_hex.clone(),
        activated,
        returned_to_ecu: returned,
        activate_response: activate_resp,
        return_response: return_resp,
        duration_ms: start.elapsed().as_millis() as u64,
    })
}

pub async fn read_live_samples_filtered(
    transport: &mut dyn Transport,
    timeout_ms: u64,
    param_ids: &[String],
) -> Result<Vec<LiveSample>> {
    let params = psadiag_db::builtin_live_params();
    let filtered_params: Vec<&LiveParamDef> = if param_ids.is_empty() {
        params.iter().collect()
    } else {
        params.iter().filter(|p| param_ids.iter().any(|id| id == &p.id)).collect()
    };

    let mut groups: HashMap<(String, String, ProtocolKind), Vec<&LiveParamDef>> = HashMap::new();
    for p in &filtered_params {
        let key = (p.tx_id.clone(), p.rx_id.clone(), protocol_of(&p.protocol));
        groups.entry(key).or_default().push(p);
    }
    let mut out = Vec::new();
    for ((tx, rx, proto), params) in groups {
        let target = EcuTarget::new(&tx, &rx, proto, BusKind::Diag);
        let mut session = crate::session::DiagSession::new(transport, timeout_ms);
        session.select_ecu(&target)?;
        for p in params {
            let cmd = normalize_hex(&p.command_hex);
            let prefix = normalize_hex(&p.response_prefix);
            let reply = session.exchange(&cmd, 0)?;
            if let Some(idx) = reply.find(&prefix) {
                let data_start = idx + prefix.len();
                if data_start + p.byte_len * 2 <= reply.len() {
                    let hex = &reply[data_start..data_start + p.byte_len * 2];
                    if let Ok(bytes) = hex_to_bytes(hex) {
                        let mut raw = 0u32;
                        for b in &bytes {
                            raw = (raw << 8) | *b as u32;
                        }
                        if p.signed && (raw & (1 << (p.byte_len * 8 - 1))) != 0 {
                            raw |= 0xFFFF_FFFF << (p.byte_len * 8);
                        }
                        let value = p.offset + (raw as f64) * p.scale;
                        out.push(LiveSample {
                            id: p.id.clone(),
                            name: p.name.clone(),
                            category: p.category.clone(),
                            value,
                            unit: p.unit.clone(),
                            raw_hex: bytes_to_hex(&bytes),
                            timestamp_ms: SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64,
                        });
                    }
                }
            }
        }
    }
    Ok(out)
}

pub async fn read_live_samples(
    transport: &mut dyn Transport,
    timeout_ms: u64,
) -> Result<Vec<LiveSample>> {
    read_live_samples_filtered(transport, timeout_ms, &[]).await
}

pub async fn run_actuator(
    transport: &mut dyn Transport,
    actuator_id: &str,
    duration_secs: Option<u64>,
    confirmed: bool,
) -> Result<ActuatorResult> {
    let def = psadiag_db::find_actuator(actuator_id).ok_or_else(|| CoreError::Validation(format!("actuator not found: {}", actuator_id)))?;
    let target = EcuTarget::new(&def.tx_id, &def.rx_id, protocol_of(&def.protocol), bus_of("DIAG"));
    actuate(transport, target, &def, duration_secs.unwrap_or(def.default_duration_secs), confirmed).await
}

pub async fn run_routine(
    transport: &mut dyn Transport,
    routine_id: &str,
    key: Option<&str>,
    arg_override: Option<&str>,
    confirmed: bool,
) -> Result<RoutineResult> {
    let def = psadiag_db::find_routine(routine_id).ok_or_else(|| CoreError::Validation(format!("routine not found: {}", routine_id)))?;
    if !confirmed {
        return Err(CoreError::SafetyConfirmationRequired(def.description.clone()));
    }
    let start = Instant::now();
    let timeout_ms = transport.default_timeout();
    let mut session = crate::session::DiagSession::new(transport, timeout_ms);
    let target = EcuTarget::new(&def.tx_id, &def.rx_id, protocol_of(&def.protocol), bus_of(&def.bus));
    session.select_ecu(&target)?;
    session.start_keep_alive(target.protocol)?;
    session.open_diag_session(target.protocol)?;
    if def.requires_security {
        if let Some(k) = key.map(str::trim).filter(|s| !s.is_empty()) {
            let key_u16 = u16::from_str_radix(k.trim_start_matches("0x").trim_start_matches("0X"), 16)
                .map_err(|_| CoreError::Validation("invalid security key format".into()))?;
            session.unlock_security(target.protocol, 2, key_u16)?;
        }
    }
    let start_arg = arg_override.filter(|s| !s.trim().is_empty()).unwrap_or(&def.start_arg_hex);
    let start_cmd = if start_arg.is_empty() {
        format!("3101{}", def.rid_hex)
    } else {
        format!("3101{}{}", def.rid_hex, start_arg)
    };
    let _start_resp = session.exchange(&start_cmd, 0)?;
    let mut steps = Vec::new();
    let poll_cmd = format!("3103{}", def.rid_hex);
    let deadline = Instant::now() + Duration::from_secs(def.timeout_secs);
    let mut poll_num = 0;
    let mut ok = false;
    let outcome;
    loop {
        if Instant::now() >= deadline {
            outcome = "timeout".into();
            break;
        }
        let reply = session.exchange(&poll_cmd, 0)?;
        poll_num += 1;
        let status = if reply.len() >= 10 { &reply[8..10] } else { "??" };
        let (finished, step_ok) = match status {
            "01" => (false, false),
            "02" => (true, true),
            "03" | "04" => (true, false),
            _ => (false, false),
        };
        let msg = format!("status {}", status);
        steps.push(RoutineStep { poll: poll_num, status_hex: status.into(), message: msg, finished, ok: step_ok });
        if finished {
            ok = step_ok;
            outcome = if step_ok { "ok" } else { "failed" }.into();
            break;
        }
        sleep(Duration::from_millis(def.poll_interval_ms)).await;
    }
    let _ = session.stop_keep_alive();
    let _ = session.close_diag_session(target.protocol);
    Ok(RoutineResult {
        routine_id: def.id.clone(),
        rid_hex: def.rid_hex.clone(),
        ok,
        outcome,
        elapsed_ms: start.elapsed().as_millis() as u64,
        steps,
    })
}

pub async fn inspect_flash_file(path: &str, db: &DiagnosticDb) -> Result<FlashInspection> {
    let content = std::fs::read_to_string(path)?;
    let records = parse_srec_file(&content)?;
    let mut errors = Vec::new();
    let mut family_mux = String::new();
    let mut cal_type = String::new();
    let mut unlock_key = String::new();
    let mut supplier_code = String::new();
    let mut cal_number = String::new();
    let s0 = records.iter().find(|r| r.record_type == '0');
    let s1 = records.iter().find(|r| r.record_type == '1');
    if let Some(r) = s0 {
        if r.data.len() >= 2 { family_mux = bytes_to_hex(&r.data[0..2]); }
        if r.data.len() >= 7 { cal_type = bytes_to_hex(&r.data[6..7]); }
    } else {
        errors.push("missing S0 record".into());
    }
    if let Some(r) = s1 {
        if r.data.len() >= 4 { unlock_key = bytes_to_hex(&r.data[2..4]); }
        if r.data.len() >= 5 { supplier_code = bytes_to_hex(&r.data[4..5]); }
        if r.data.len() >= 13 { cal_number = bytes_to_hex(&r.data[10..13]); }
    } else {
        errors.push("missing S1 record".into());
    }
    let family_name = db.ecu_families.get(&family_mux).cloned().unwrap_or_default();
    let supplier_name = db.ecu_suppliers.get(&supplier_code).cloned().unwrap_or_default();
    Ok(FlashInspection {
        path: path.into(),
        valid: errors.is_empty(),
        family_mux,
        family_name,
        cal_type,
        unlock_key,
        supplier_code,
        supplier_name,
        cal_number,
        data_records: records.iter().filter(|r| matches!(r.record_type, '1' | '2' | '3')).count(),
        errors,
    })
}

async fn do_flash(
    transport: &mut dyn Transport,
    target: EcuTarget,
    records: &[SRecord],
    s0_data: &[u8],
    cal_type: &str,
    unlock_key_u16: u16,
    dry_run: bool,
) -> Result<FlashResult> {
    let start = Instant::now();
    let mut frames_sent = 0;
    let mut zi_written = false;
    let timeout_ms = transport.default_timeout();
    let mut session = crate::session::DiagSession::new(transport, timeout_ms);
    session.select_ecu(&target)?;
    session.start_keep_alive(target.protocol)?;
    session.open_download_session()?;
    session.unlock_security(target.protocol, 1, unlock_key_u16)?;
    session.stop_keep_alive()?;
    let erase_cmd = format!("3101FF00{}F05A", cal_type);
    let poll_cmd = "3103FF00";
    let deadline = Instant::now() + Duration::from_secs(60);
    poll_erase(&mut session, &erase_cmd, poll_cmd, deadline).await?;
    let prep_cmd = format!("34{}110000", cal_type);
    let prep_resp = session.exchange(&prep_cmd, 0)?;
    crate::session::DiagSession::check_nrc(&prep_resp)?;
    let mut seq = 1u8;
    for rec in records {
        let data = rec.data.clone();
        for chunk in data.chunks(256) {
            if dry_run {
                frames_sent += 1;
                continue;
            }
            let mut frame = Vec::with_capacity(262);
            frame.push(0x36);
            frame.push(seq);
            let addr_len = if rec.record_type == '2' { 3 } else { 4 };
            frame.extend_from_slice(&rec.address.to_be_bytes()[4 - addr_len..]);
            frame.push(chunk.len() as u8);
            frame.extend_from_slice(chunk);
            let crc = crc16_x25(&frame);
            frame.extend_from_slice(&crc);
            let frame_hex = bytes_to_hex(&frame);
            let frame_resp = session.exchange(&frame_hex, 0)?;
            crate::session::DiagSession::check_nrc(&frame_resp)?;
            frames_sent += 1;
            seq = seq.wrapping_add(1);
        }
    }
    let exit_hex = "37";
    if !dry_run {
        let exit_resp = session.exchange(exit_hex, 0)?;
        crate::session::DiagSession::check_nrc(&exit_resp)?;
    }
    let zi_erase = "3101FF04";
    let zi_poll = "3103FF04";
    let deadline2 = Instant::now() + Duration::from_secs(60);
    poll_erase(&mut session, zi_erase, zi_poll, deadline2).await?;
    let zi_prep = "3483110000";
    let zi_prep_resp = session.exchange(zi_prep, 0)?;
    crate::session::DiagSession::check_nrc(&zi_prep_resp)?;
    let mut zi_data = s0_data.to_vec();
    let crc1 = crc16_x25(&zi_data);
    zi_data.extend_from_slice(&crc1);
    let crc2 = crc16_x25(&zi_data);
    let mut zi_frame = vec![0x36, 0x01];
    zi_frame.extend_from_slice(&zi_data);
    zi_frame.extend_from_slice(&crc2);
    let zi_hex = bytes_to_hex(&zi_frame);
    if !dry_run {
        let zi_write_resp = session.exchange(&zi_hex, 0)?;
        crate::session::DiagSession::check_nrc(&zi_write_resp)?;
        zi_written = true;
    }
    if !dry_run {
        let zi_exit_resp = session.exchange("37", 0)?;
        crate::session::DiagSession::check_nrc(&zi_exit_resp)?;
    }
    session.close_diag_session(target.protocol)?;
    Ok(FlashResult {
        path: String::new(),
        dry_run,
        ok: true,
        frames_sent,
        total_frames: frames_sent,
        zi_written,
        elapsed_ms: start.elapsed().as_millis() as u64,
        message: String::new(),
    })
}

pub async fn flash_ecu(
    transport: &mut dyn Transport,
    target: &EcuTarget,
    path: &str,
    dry_run: bool,
    confirmed: bool,
) -> Result<FlashResult> {
    if !dry_run && !confirmed {
        return Err(CoreError::SafetyConfirmationRequired("Flashing an ECU is high-risk; pass --i-know-what-i-am-doing / confirmed=true".into()));
    }
    let content = std::fs::read_to_string(path)?;
    let records = parse_srec_file(&content)?;
    if dry_run {
        let total_frames: usize = records
            .iter()
            .filter(|r| matches!(r.record_type, '1' | '2' | '3'))
            .map(|r| r.data.chunks(256).count())
            .sum();
        let zi_written = records.iter().any(|r| r.record_type == '0');
        return Ok(FlashResult {
            path: path.into(),
            dry_run: true,
            ok: true,
            frames_sent: 0,
            total_frames,
            zi_written,
            elapsed_ms: 0,
            message: "Dry-run: no frames sent".into(),
        });
    }
    let s0 = records.iter().find(|r| r.record_type == '0');
    let s1 = records.iter().find(|r| r.record_type == '1');
    let s0_data = s0.map(|r| r.data.clone()).unwrap_or_default();
    let cal_type = s0.as_ref().and_then(|r| r.data.get(6..7)).map(bytes_to_hex).unwrap_or_default();
    let unlock_key_hex = s1.as_ref().and_then(|r| r.data.get(2..4)).map(bytes_to_hex).unwrap_or_default();
    let unlock_key_u16 = hex_to_u16(&unlock_key_hex).unwrap_or(0);
    let mut result = do_flash(transport, target.clone(), &records, &s0_data, &cal_type, unlock_key_u16, dry_run).await?;
    result.path = path.into();
    Ok(result)
}