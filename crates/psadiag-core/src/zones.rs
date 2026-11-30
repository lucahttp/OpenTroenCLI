use crate::error::{CoreError, Result};
use crate::model::{ZoneWriteItemResult, ZoneWriteReport};
use crate::session::DiagSession;
use psadiag_db::catalog::DiagnosticDb;
use psadiag_db::ecu::EcuProfile;
use psadiag_db::zone_decode::{decode_zone, DecodedZone};
use psadiag_proto::crc::crc16_x25;
use psadiag_proto::hexutil::hex_to_bytes;
use psadiag_transport::{BusKind, EcuTarget, ProtocolKind, Transport};
use std::sync::atomic::{AtomicBool, Ordering};

pub fn target_from_profile(profile: &EcuProfile, bus_override: Option<BusKind>) -> Result<EcuTarget> {
    let protocol: ProtocolKind = profile
        .protocol
        .parse()
        .map_err(|_| CoreError::Validation(format!("unknown protocol '{}' in ECU profile '{}'", profile.protocol, profile.name)))?;
    Ok(EcuTarget {
        tx_id: profile.tx_id.clone(),
        rx_id: profile.rx_id.clone(),
        protocol,
        bus: bus_override.unwrap_or(BusKind::Auto),
        lin_id: profile.lin_id.clone(),
        target: None,
        dialog_type: None,
    })
}

pub fn read_zones(
    transport: &mut dyn Transport,
    db: &DiagnosticDb,
    profile: &EcuProfile,
    zone_filter: Option<&[String]>,
    bus_override: Option<BusKind>,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(usize, usize, &str),
) -> Result<Vec<DecodedZone>> {
    let target = target_from_profile(profile, bus_override)?;
    let zones: Vec<&psadiag_db::ecu::ZoneDef> = profile
        .zones
        .iter()
        .filter(|z| {
            zone_filter.map_or(true, |f| {
                f.iter().any(|want| want.eq_ignore_ascii_case(&z.zone_id))
            })
        })
        .collect();
    let total = zones.len();
    let (read_tag, ok_prefix) = match target.protocol {
        ProtocolKind::Uds => ("22", "62"),
        _ => ("21", "61"),
    };
    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    let result = (|| -> Result<Vec<DecodedZone>> {
        session.select_ecu(&target)?;
        session.start_keep_alive(target.protocol)?;
        session.open_diag_session(target.protocol)?;
        let mut out = Vec::with_capacity(total);
        for (i, z) in zones.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Err(CoreError::Cancelled);
            }
            on_progress(i + 1, total, &z.zone_id);
            let zid = z.zone_id.to_uppercase();
            let cmd = format!("{}{}", read_tag, zid);
            let reply = session.exchange(&cmd, 2)?;
            let payload = if reply.starts_with("7F") || reply.is_empty() {
                format!("Error:{}", reply)
            } else if let Some(rest) = reply.strip_prefix(&format!("{}{}", ok_prefix, zid)) {
                rest.to_string()
            } else {
                format!("Error:{}", reply)
            };
            out.push(decode_zone(z, &payload, Some(db)));
        }
        Ok(out)
    })();
    let close_res = session.close_diag_session(target.protocol);
    match result {
        Ok(zones) => {
            let _ = close_res;
            Ok(zones)
        }
        Err(e) => {
            let _ = close_res;
            Err(e)
        }
    }
}

pub fn write_zones(
    transport: &mut dyn Transport,
    _db: &DiagnosticDb,
    profile: &EcuProfile,
    items: &[(String, String)],
    key_hex: Option<&str>,
    write_traceability: bool,
    dry_run: bool,
    confirmed: bool,
    bus_override: Option<BusKind>,
    mut on_progress: impl FnMut(usize, usize, &str),
) -> Result<ZoneWriteReport> {
    if !dry_run && !confirmed {
        return Err(CoreError::SafetyConfirmationRequired(
            "Writing ECU zones requires confirmed=true / --yes (or use --dry-run)".into(),
        ));
    }
    for (zid, val) in items {
        if profile.find_zone(zid).is_none() {
            return Err(CoreError::Validation(format!("unknown zone '{}' for ECU {}", zid, profile.name)));
        }
        hex_to_bytes(val).map_err(|e| CoreError::Validation(format!("invalid hex value for zone '{}': {}", zid, e)))?;
    }
    if dry_run {
        let items_out = items
            .iter()
            .map(|(zid, val)| ZoneWriteItemResult {
                zone_id: zid.clone(),
                before_hex: None,
                requested_hex: val.clone(),
                after_hex: None,
                ok: true,
                verified: false,
                dry_run: true,
                message: "DRY RUN - would write".to_string(),
            })
            .collect();
        return Ok(ZoneWriteReport {
            ecu_name: profile.name.clone(),
            dry_run: true,
            total: items.len(),
            succeeded: items.len(),
            failed: 0,
            traceability_written: false,
            traceability_message: "DRY RUN - traceability not written".to_string(),
            cleanup_ok: true,
            items: items_out,
        });
    }
    let target = target_from_profile(profile, bus_override)?;
    let recovery = transport.supports_zone_write_recovery();
    let timeout_ms = transport.default_timeout();
    let mut session = DiagSession::new(transport, timeout_ms);
    let result = (|| -> Result<ZoneWriteReport> {
        session.select_ecu(&target)?;
        session.start_keep_alive(target.protocol)?;
        session.open_diag_session(target.protocol)?;
        if let Some(k) = key_hex.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).or_else(|| {
            profile.default_key().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
        }) {
            let key_u16 = u16::from_str_radix(&k, 16).map_err(|_| CoreError::Validation(format!("invalid security key: {}", k)))?;
            session.unlock_security(target.protocol, 2, key_u16)?;
            let _ = session.stop_keep_alive();
        }
        let (read_tag, ok_prefix) = match target.protocol {
            ProtocolKind::Uds => ("22", "62"),
            _ => ("21", "61"),
        };
        let total = items.len();
        let mut succeeded = 0usize;
        let mut failed = 0usize;
        let mut trace_written = false;
        let mut trace_msg = String::new();
        let mut items_out = Vec::with_capacity(total);
        for (i, (zid_in, new_hex_in)) in items.iter().enumerate() {
            on_progress(i + 1, total, zid_in);
            let zid = zid_in.to_uppercase();
            let new_hex = new_hex_in.to_uppercase();
            let before_hex = {
                let cmd = format!("{}{}", read_tag, zid);
                match session.exchange(&cmd, 2) {
                    Ok(reply) if reply.starts_with(&format!("{}{}", ok_prefix, zid)) => {
                        Some(reply[ok_prefix.len() + zid.len()..].to_string())
                    }
                    _ => None,
                }
            };
            let write_cmd = build_write_command(target.protocol, &zid, &new_hex);
            let reply = session.exchange(&write_cmd, 0)?;
            let ack_ok = match target.protocol {
                ProtocolKind::Uds => reply == format!("6E{}", zid),
                ProtocolKind::KwpIs => reply.starts_with("7402"),
                _ => reply.starts_with("7B"),
            };
            let after_hex = {
                let cmd = format!("{}{}", read_tag, zid);
                match session.exchange(&cmd, 2) {
                    Ok(reply) if reply.starts_with(&format!("{}{}", ok_prefix, zid)) => {
                        Some(reply[ok_prefix.len() + zid.len()..].to_string())
                    }
                    _ => None,
                }
            };
            let verified = after_hex.as_deref().map(|a| a.eq_ignore_ascii_case(&new_hex)).unwrap_or(false);
            let recovered = !ack_ok && recovery && verified && before_hex.as_deref().map(|b| !b.eq_ignore_ascii_case(&new_hex)).unwrap_or(false);
            let ok = ack_ok || recovered;
            if ok {
                succeeded += 1;
            } else {
                failed += 1;
            }
            let msg = if ok && !ack_ok {
                "ACK lost, value change verified by read-back".to_string()
            } else if !ok && !ack_ok {
                format!("write refused: {}", reply)
            } else if !ok {
                format!("read-back mismatch: expected {}, got {:?}", new_hex, after_hex)
            } else {
                "acknowledged and verified".to_string()
            };
            items_out.push(ZoneWriteItemResult {
                zone_id: zid.clone(),
                before_hex,
                requested_hex: new_hex,
                after_hex,
                ok,
                verified,
                dry_run: false,
                message: msg,
            });
        }
        if target.protocol == ProtocolKind::Uds && write_traceability {
            let trace_cmd = "2E2901FD000000010101".to_string();
            let trace_reply = session.exchange(&trace_cmd, 0)?;
            trace_written = trace_reply == "6E2901";
            trace_msg = if trace_written {
                "acknowledged".to_string()
            } else {
                format!("write refused: {}", trace_reply)
            };
            if !trace_written {
                failed += 1;
            }
        }
        Ok(ZoneWriteReport {
            ecu_name: profile.name.clone(),
            dry_run: false,
            total,
            succeeded,
            failed,
            traceability_written: trace_written,
            traceability_message: trace_msg,
            cleanup_ok: true,
            items: items_out,
        })
    })();
    let close_res = session.close_diag_session(target.protocol);
    match result {
        Ok(mut report) => {
            report.cleanup_ok = close_res.is_ok();
            if !report.cleanup_ok {
                report.traceability_message = format!("{}; session close failed", report.traceability_message);
            }
            Ok(report)
        }
        Err(e) => {
            let _ = close_res;
            Err(e)
        }
    }
}

fn build_write_command(protocol: ProtocolKind, zid: &str, new_hex: &str) -> String {
    match protocol {
        ProtocolKind::Uds => format!("2E{}{}", zid, new_hex),
        ProtocolKind::KwpIs => {
            let data = new_hex;
            let index = data.get(0..2).unwrap_or("00");
            let byte = data.get(4..6).unwrap_or("00");
            let sub = format!("{}{}FD000000", index, byte);
            let size = format!("{:02X}", sub.len() / 2);
            let base = format!("34{}{}{}{}", zid, "000000", size, sub);
            let crc_bytes = crc16_x25(&hex_to_bytes(&base).unwrap_or_default());
            let crc_lo = format!("{:02X}", crc_bytes[1]);
            let crc_hi = format!("{:02X}", crc_bytes[0]);
            format!("{}{}{}", base, crc_lo, crc_hi)
        }
        _ => format!("3B{}{}", zid, new_hex),
    }
}