use crate::error::{CoreError, Result};
use crate::model::{KeyRecoveryResult, PinRecoveryResult, RawCommandResult, SniffSummary};
use crate::session::DiagSession;
use psadiag_proto::hexutil::bytes_to_hex;
use psadiag_proto::nrc::nrc_from_code;
use psadiag_proto::pin::{compute_pin_response, Pin, ALPHABET};
use psadiag_proto::seedkey::compute_response;
use psadiag_transport::{CanFrame, EcuTarget, ProtocolKind, Transport};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

pub fn find_ecu_access_key(
    transport: &mut dyn Transport,
    target: &EcuTarget,
    start_key: u16,
    end_key: u16,
    max_rounds: usize,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(usize, usize),
) -> Result<KeyRecoveryResult> {
    let start_time = Instant::now();
    let mut candidates: Vec<u16> = (start_key..=end_key).collect();
    let mut rounds = 0;
    let mut confirmed_keys: Vec<String> = Vec::new();
    let protocol = match target.protocol {
        ProtocolKind::Uds => "uds",
        ProtocolKind::KwpIs => "kwp_is",
        ProtocolKind::KwpHab => "kwp_hab",
        ProtocolKind::Psa2000 => "psa2000",
        ProtocolKind::FiatKwp => "fiat_kwp",
    };

    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    session.select_ecu(target)?;

    let combos: Vec<(&str, u8)> = match target.protocol {
        ProtocolKind::Uds => vec![("1003", 2), ("1003", 1), ("1002", 1)],
        ProtocolKind::KwpIs | ProtocolKind::Psa2000 => vec![("81", 2), ("10C0", 2)],
        ProtocolKind::KwpHab | ProtocolKind::FiatKwp => vec![("10C0", 2), ("81", 2)],
    };

    let mut working_session = "1003";
    let mut working_level = 2;

    'outer: for (session_cmd, level) in combos {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        let reply = sess_exchange(&mut session, session_cmd, 1)?;
        let ok = match target.protocol {
            ProtocolKind::Uds => reply.starts_with("50"),
            _ => reply.starts_with("C1") || reply.starts_with("50C0"),
        };
        if ok {
            working_session = session_cmd;
            working_level = level;
            break 'outer;
        }
    }

    let (seed_sub, key_sub) = match target.protocol {
        ProtocolKind::Uds => (2 * working_level - 1, 2 * working_level),
        _ => (0x80 + 2 * working_level - 1, 0x80 + 2 * working_level),
    };
    let seed_sub_hex = format!("{:02X}", seed_sub);
    let key_sub_hex = format!("{:02X}", key_sub);
    let seed_cmd = format!("27{}", seed_sub_hex);
    let key_cmd_prefix = format!("27{}", key_sub_hex);
    let seed_pos_prefix = format!("67{}", seed_sub_hex);
    let key_pos = format!("67{}", key_sub_hex);

    while candidates.len() > 4 && rounds < max_rounds {
        if cancel.load(Ordering::Relaxed) {
            return Err(CoreError::Cancelled);
        }
        rounds += 1;

        let _ = sess_exchange(&mut session, working_session, 1)?;

        let seed_reply = sess_exchange(&mut session, &seed_cmd, 1)?;
        if !seed_reply.starts_with(&seed_pos_prefix) || seed_reply.len() < 12 {
            let _ = sess_exchange(&mut session, "1001", 1)?;
            on_progress(rounds, candidates.len());
            continue;
        }
        let seed = u32::from_str_radix(&seed_reply[4..12], 16).map_err(|_| CoreError::Internal("invalid seed hex".into()))?;

        let p = candidates[0];
        let target_resp = compute_response(p, seed);
        let key_cmd = format!("{}{:08X}", key_cmd_prefix, target_resp);
        let key_reply = sess_exchange(&mut session, &key_cmd, 1)?;

        if key_reply == key_pos {
            candidates.retain(|&q| compute_response(q, seed) == target_resp);
        } else if key_reply.starts_with("7F") && key_reply.get(4..6) == Some("35") {
            candidates.retain(|&q| compute_response(q, seed) != target_resp);
        }

        let _ = sess_exchange(&mut session, "1001", 1)?;
        on_progress(rounds, candidates.len());
    }

    let mut remaining_candidates: Vec<String> = Vec::new();
    for c in candidates.iter().take(4) {
        let mut verified = true;
        for _ in 0..2 {
            let _ = sess_exchange(&mut session, working_session, 1)?;
            let seed_reply = sess_exchange(&mut session, &seed_cmd, 1)?;
            if !seed_reply.starts_with(&seed_pos_prefix) || seed_reply.len() < 12 {
                verified = false;
                let _ = sess_exchange(&mut session, "1001", 1)?;
                break;
            }
            let seed = u32::from_str_radix(&seed_reply[4..12], 16).unwrap_or(0);
            let resp = compute_response(*c, seed);
            let key_cmd = format!("{}{:08X}", key_cmd_prefix, resp);
            let key_reply = sess_exchange(&mut session, &key_cmd, 1)?;
            if key_reply != key_pos {
                verified = false;
                let _ = sess_exchange(&mut session, "1001", 1)?;
                break;
            }
            let _ = sess_exchange(&mut session, "1001", 1)?;
        }
        if verified {
            confirmed_keys.push(format!("{:04X}", c));
        } else {
            remaining_candidates.push(format!("{:04X}", c));
        }
    }

    let elapsed_ms = start_time.elapsed().as_millis() as u64;
    Ok(KeyRecoveryResult {
        tx_id: target.tx_id.clone(),
        rx_id: target.rx_id.clone(),
        protocol: protocol.to_string(),
        session_hex: working_session.to_string(),
        sa_level: working_level,
        rounds,
        elapsed_ms,
        confirmed_keys,
        remaining_candidates,
    })
}

fn sess_exchange(sess: &mut DiagSession, cmd: &str, retries: u8) -> Result<String> {
    let reply = sess.exchange(cmd, retries)?;
    if reply.starts_with("7F") && reply.len() >= 6 {
        let sid = u8::from_str_radix(&reply[2..4], 16).unwrap_or(0);
        let nrc = u8::from_str_radix(&reply[4..6], 16).unwrap_or(0);
        let desc = nrc_from_code(nrc).description();
        return Err(CoreError::NegativeResponse { sid, nrc, description: desc.to_string() });
    }
    Ok(reply)
}

pub fn capture_and_recover_pin(
    transport: &mut dyn Transport,
    duration_ms: u64,
    cancel: &AtomicBool,
    mut on_frame: impl FnMut(&CanFrame),
) -> Result<PinRecoveryResult> {
    let start_time = Instant::now();
    let mut captured: Vec<CanFrame> = Vec::new();
    let filter = [0x072, 0x0A8];

    let count = transport.sniff_frames(&filter, duration_ms, cancel, &mut |frame| {
        on_frame(&frame);
        if frame.can_id == 0x072 || frame.can_id == 0x0A8 {
            captured.push(frame);
        }
    })?;

    let mut pairs: Vec<(Vec<u8>, u32)> = Vec::new();
    let mut challenge_frames: Vec<&CanFrame> = Vec::new();

    for f in &captured {
        if f.can_id == 0x072 && f.payload.len() >= 5 && f.payload[0] == 0x00 {
            challenge_frames.push(f);
        }
    }

    let mut used_challenges = vec![false; challenge_frames.len()];

    for f in &captured {
        if f.can_id == 0x0A8 && f.payload.len() >= 5 && f.payload[0] == 0x04 {
            let response = u32::from_be_bytes([f.payload[1], f.payload[2], f.payload[3], f.payload[4]]);
            let mut best_idx = None;
            let mut best_dt = f64::MAX;
            for (idx, ch) in challenge_frames.iter().enumerate() {
                if used_challenges[idx] {
                    continue;
                }
                let dt = f.timestamp_ms - ch.timestamp_ms;
                if (0.0..=50.0).contains(&dt) && dt < best_dt {
                    best_dt = dt;
                    best_idx = Some(idx);
                }
            }
            if let Some(idx) = best_idx {
                pairs.push((challenge_frames[idx].payload.clone(), response));
                used_challenges[idx] = true;
            }
        }
    }

    let mut candidates: Vec<String> = Vec::new();
    if !pairs.is_empty() {
        let _total = 36_u32.pow(4);
        let mut _checked = 0_u64;

        'outer: for c0 in ALPHABET {
            for c1 in ALPHABET {
                for c2 in ALPHABET {
                    for c3 in ALPHABET {
                        if cancel.load(Ordering::Relaxed) {
                            break 'outer;
                        }
                        let pin = Pin([*c0, *c1, *c2, *c3]);
                        let mut ok = true;
                        for (challenge_bytes, expected_response) in &pairs {
                            let mut buf = [0u8; 6];
                            buf[0] = 0x00;
                            let n = challenge_bytes.len().min(5);
                            buf[1..1+n].copy_from_slice(&challenge_bytes[1..1+n]);
                            let computed = compute_pin_response(&pin, &buf);
                            if u32::from_be_bytes(computed) != *expected_response {
                                ok = false;
                                break;
                            }
                        }
                        if ok {
                            candidates.push(pin.as_str().to_string());
                        }
                        _checked += 1;
                    }
                }
            }
        }
    }

    let elapsed_ms = start_time.elapsed().as_millis() as u64;
    Ok(PinRecoveryResult {
        frames_captured: count,
        pairs_matched: pairs.len(),
        pairs_hex: pairs
            .iter()
            .map(|(ch, r)| (bytes_to_hex(&ch[1..]), format!("{:08X}", r)))
            .collect(),
        candidates,
        elapsed_ms,
    })
}

pub fn sniff_can_bus(
    transport: &mut dyn Transport,
    filter_ids: &[u16],
    duration_ms: u64,
    cancel: &AtomicBool,
    mut on_frame: impl FnMut(&CanFrame),
) -> Result<SniffSummary> {
    let start_time = Instant::now();
    let mut unique_ids = BTreeSet::new();
    let mut sample_frames: Vec<CanFrame> = Vec::new();

    transport.sniff_frames(filter_ids, duration_ms, cancel, &mut |frame| {
        on_frame(&frame);
        unique_ids.insert(frame.can_id);
        if sample_frames.len() < 200 {
            sample_frames.push(frame.clone());
        }
    })?;

    let elapsed_ms = start_time.elapsed().as_millis() as u64;
    Ok(SniffSummary {
        total_frames: sample_frames.len(),
        unique_ids: unique_ids.into_iter().collect(),
        elapsed_ms,
        sample_frames,
    })
}

fn normalize_raw_hex(cmd: &str) -> String {
    let mut s = String::with_capacity(cmd.len());
    for ch in cmd.chars() {
        if ch.is_ascii_hexdigit() {
            s.push(ch.to_ascii_uppercase());
        }
    }
    if s.starts_with("0X") {
        s = s[2..].to_string();
    }
    s
}

pub fn is_destructive_raw_command(cmd_hex: &str) -> bool {
    let norm = normalize_raw_hex(cmd_hex);
    if norm.len() < 2 {
        return false;
    }
    let sid = &norm[0..2];
    matches!(
        sid,
        "11" |  // ECUReset
        "14" |  // ClearDiagnosticInformation
        "17" |  // KWP ClearDTC
        "2D" |  // WriteDataByIdentifier (UDS legacy)
        "2E" |  // WriteDataByIdentifier
        "2F" |  // InputOutputControlByIdentifier (actuator)
        "30" |  // KWP InputOutputControlByIdentifier
        "31" |  // RoutineControl
        "32" |  // KWP RoutineControl
        "33" |  // KWP RoutineControl
        "34" |  // RequestDownload
        "35" |  // RequestUpload
        "36" |  // TransferData
        "37" |  // RequestTransferExit
        "38" |  // KWP file transfer
        "39" |  // KWP file transfer
        "3B" |  // WriteMemoryByAddress
        "3D" |  // WriteDataByIdentifier (KWP)
        "3F"    // KWP write memory
    )
}

pub fn send_raw_command(
    transport: &mut dyn Transport,
    target: Option<&EcuTarget>,
    command_hex: &str,
) -> Result<RawCommandResult> {
    if is_destructive_raw_command(command_hex) {
        return Err(CoreError::SafetyConfirmationRequired(
            format!(
                "Raw command '{}' is a destructive operation; use the specific guarded command (ClearDtcs, WriteZones, RunRoutine, ResetEcu, FlashEcu, RunActuator) with confirmed=true / --yes",
                command_hex
            ),
        ));
    }
    let start_time = Instant::now();
    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    if let Some(t) = target {
        session.select_ecu(t)?;
    }
    let sent = command_hex.to_uppercase();
    let received = session.exchange(&sent, 1)?;
    let nrc = if received.starts_with("7F") && received.len() >= 6 {
        let code = u8::from_str_radix(&received[4..6], 16).unwrap_or(0);
        let desc = nrc_from_code(code).description();
        Some((code, desc.to_string()))
    } else {
        None
    };
    let elapsed_ms = start_time.elapsed().as_millis() as u64;
    Ok(RawCommandResult { sent, received, elapsed_ms, nrc })
}