//! PSA diagnostic transport layer.
//!
//! The crate exposes one [`Transport`] trait implemented by every adapter
//! (simulator, ACTIA VCI bridge, Arduino/serial bridge, ELM327, SLCAN and
//! WebSocket) plus the helpers used to discover the hardware that is
//! currently attached to the machine.

pub mod actia_usb;
pub mod actia_usb_wire;
pub mod arduino;
pub mod discovery;
pub mod elm327;
pub mod elm327_parse;
pub mod error;
pub mod sim;
pub mod sim_data;
pub mod slcan;
pub mod traits;
pub mod usb_pnp;
pub mod vci;
pub mod websocket;

pub use actia_usb::{ActiaProbeReport, ActiaUsbTransport, probe_actia_usb};
pub use actia_usb_wire::{is_usb_trace_enabled, set_usb_trace};
pub use arduino::ArduinoSerialTransport;
pub use discovery::{check_vci_installation, discover_devices, VciInstallStatus};
pub use elm327::{Elm327Transport, IsotpMode};
pub use error::{Result, TransportError};
pub use sim::SimTransport;
pub use slcan::SlcanTransport;
pub use traits::{
    AdapterInfo, BusKind, CanFrame, DetectedDevice, EcuTarget, ProtocolKind, Transport,
    TransportConfig, TransportKind,
};
pub use usb_pnp::{PnpUsbDevice, find_actia_usb_device, list_actia_usb_devices};
pub use vci::VciTransport;
pub use websocket::WebSocketTransport;

use std::path::PathBuf;

/// Builds the transport described by `cfg`.
///
/// The adapter is only instantiated: opening the underlying hardware stays the
/// caller's responsibility so that a configuration error is reported before
/// any device is claimed.
pub fn create_transport(cfg: &TransportConfig) -> Result<Box<dyn Transport>> {
    match cfg.kind {
        TransportKind::Sim => Ok(Box::new(SimTransport::with_timeout(
            cfg.assets_dir.as_ref().map(PathBuf::from),
            cfg.timeout_ms,
        ))),
        TransportKind::ActiaUsb => Ok(Box::new(ActiaUsbTransport::with_timeout(cfg.timeout_ms))),
        TransportKind::Vci => {
            // The bridge is only available on Windows: on the other systems
            // the adapter is driven with the native USB protocol.
            let native = cfg.vci_dll.is_none()
                && cfg.vci_bridge_bin.is_none()
                && !cfg!(target_os = "windows");
            if native {
                Ok(Box::new(ActiaUsbTransport::with_timeout(cfg.timeout_ms)))
            } else {
                Ok(Box::new(VciTransport::with_timeout(
                    cfg.awroot.clone(),
                    cfg.vci_dll.clone(),
                    cfg.vci_bridge_bin.clone(),
                    cfg.timeout_ms,
                )))
            }
        }
        TransportKind::Serial => {
            let port = require_port(cfg, "Serial")?;
            Ok(Box::new(ArduinoSerialTransport::new(
                port,
                cfg.baud,
                cfg.timeout_ms,
            )))
        }
        TransportKind::Elm327 => {
            let port = require_port(cfg, "ELM327")?;
            Ok(Box::new(Elm327Transport::new(
                port,
                cfg.baud,
                cfg.isotp_mode.as_deref(),
                cfg.timeout_ms,
            )))
        }
        TransportKind::Slcan => {
            let port = require_port(cfg, "SLCAN")?;
            Ok(Box::new(SlcanTransport::new(port, cfg.baud, cfg.timeout_ms)))
        }
        TransportKind::WebSocket => {
            let url = cfg
                .url
                .as_ref()
                .map(|u| u.trim())
                .filter(|u| !u.is_empty())
                .ok_or_else(|| {
                    TransportError::InvalidConfig("WebSocket transport requires a 'url'".into())
                })?;
            Ok(Box::new(WebSocketTransport::new(
                url.to_string(),
                cfg.timeout_ms,
            )))
        }
    }
}

fn require_port(cfg: &TransportConfig, kind: &str) -> Result<String> {
    cfg.port
        .as_ref()
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .map(|p| p.to_string())
        .ok_or_else(|| {
            TransportError::InvalidConfig(format!("{kind} transport requires a 'port'"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elm327_parse::{
        compute_can_filter_mask, detect_elm_error, parse_flow_control_hex, parse_monitor_can_line,
        parse_native_response, parse_voltage,
    };
    use crate::sim::{PIN_CHALLENGE_CAN_ID, PIN_RESPONSE_CAN_ID, SIM_PIN};
    use psadiag_proto::pin::{compute_pin_response, Pin};
    use psadiag_proto::seedkey::compute_response;
    use std::sync::atomic::AtomicBool;

    const BSI_TX: &str = "752";
    const BSI_RX: &str = "652";

    fn bsi_target() -> EcuTarget {
        EcuTarget {
            tx_id: BSI_TX.to_string(),
            rx_id: BSI_RX.to_string(),
            protocol: ProtocolKind::Uds,
            bus: BusKind::Diag,
            lin_id: None,
            target: Some("752:652".to_string()),
            dialog_type: None,
        }
    }

    fn opened_sim() -> SimTransport {
        let mut transport = SimTransport::new(None);
        transport.open().expect("the simulator opens");
        transport.configure(&bsi_target()).expect("the BSI is known");
        transport
    }

    #[test]
    fn simulator_refuses_to_send_while_closed() {
        let mut transport = SimTransport::new(None);
        assert!(!transport.is_open());
        let error = transport.send_receive("1003", 100).unwrap_err();
        assert!(matches!(error, TransportError::NotOpen));
    }

    #[test]
    fn simulator_opens_and_closes() {
        let mut transport = SimTransport::new(None);
        transport.open().unwrap();
        assert!(transport.is_open());
        transport.close().unwrap();
        assert!(!transport.is_open());
    }

    #[test]
    fn simulator_rejects_unknown_ecu_target() {
        let mut transport = SimTransport::new(None);
        transport.open().unwrap();
        let mut target = bsi_target();
        target.target = Some("111:222".to_string());
        let error = transport.configure(&target).unwrap_err();
        assert!(matches!(error, TransportError::InvalidConfig(_)));
    }

    #[test]
    fn simulator_starts_a_diagnostic_session() {
        let mut transport = opened_sim();
        assert_eq!(transport.send_receive("1003", 1000).unwrap(), "500300C80014");
    }

    #[test]
    fn simulator_reads_the_vin() {
        let mut transport = opened_sim();
        let response = transport.send_receive("22F190", 1000).unwrap();
        assert_eq!(
            response,
            "62F1905646375334463553304557353132333435"
        );

        let bytes: Vec<u8> = response[6..]
            .as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect();
        let vin = String::from_utf8(bytes).unwrap();
        assert_eq!(vin, "VF7S4F5S0EW512345");
        assert_eq!(vin.len(), 17);
    }

    #[test]
    fn simulator_reads_the_mileage() {
        let mut transport = opened_sim();
        assert_eq!(transport.send_receive("22DBA2", 1000).unwrap(), "62DBA2013880");
    }

    #[test]
    fn simulator_reads_and_clears_the_diagnostics() {
        let mut transport = opened_sim();

        let dtcs = transport.send_receive("190209", 1000).unwrap();
        assert!(dtcs.starts_with("590209"));
        assert!(dtcs.contains("90030009"));
        assert!(dtcs.contains("DF548709"));

        assert_eq!(transport.send_receive("14FFFFFF", 1000).unwrap(), "54FFFFFF");

        let cleared = transport.send_receive("190209", 1000).unwrap();
        assert_eq!(cleared, "590209");
    }

    #[test]
    fn simulator_performs_the_seed_and_key_exchange() {
        let mut transport = opened_sim();

        let seed_response = transport.send_receive("2703", 1000).unwrap();
        assert!(seed_response.starts_with("6703"));
        let challenge = u32::from_str_radix(&seed_response[4..], 16).unwrap();

        // Wrong key (garbage) must be rejected
        assert_eq!(transport.send_receive("2704DEADBEEF", 1000).unwrap(), "7F2735");

        // Correct key computed as compute_response(pin, challenge) must be accepted
        let pin = 0xB4E0; // BSI security_key from sim_data.rs
        let key = compute_response(pin, challenge);
        assert_eq!(
            transport.send_receive(&format!("2704{key:08X}"), 1000).unwrap(),
            "6704"
        );

        // Verify a second exchange works independently
        let mut other = opened_sim();
        let seed_response = other.send_receive("2703", 1000).unwrap();
        let challenge = u32::from_str_radix(&seed_response[4..], 16).unwrap();
        let key = compute_response(pin, challenge);
        assert_eq!(
            other.send_receive(&format!("2704{key:08X}"), 1000).unwrap(),
            "6704"
        );
    }

    #[test]
    fn simulator_writes_and_reads_back_a_zone() {
        let mut transport = opened_sim();
        let seed_response = transport.send_receive("2703", 1000).unwrap();
        let challenge = u32::from_str_radix(&seed_response[4..], 16).unwrap();
        let pin = 0xB4E0;
        let key = compute_response(pin, challenge);
        transport.send_receive(&format!("2704{key:08X}"), 1000).unwrap();

        assert_eq!(
            transport.send_receive("2E29010102", 1000).unwrap(),
            "6E2901"
        );
        assert_eq!(transport.send_receive("222901", 1000).unwrap(), "6229010102");
    }

    #[test]
    fn simulator_drives_an_actuator() {
        let mut transport = opened_sim();

        let write = transport.send_receive("2FE1010301", 1000).unwrap();
        assert_eq!(write, "6FE1010301");

        let read_back = transport.send_receive("2FE10100", 1000).unwrap();
        assert_eq!(read_back, "6FE10100");
    }

    #[test]
    fn simulator_runs_a_routine() {
        let mut transport = opened_sim();

        let start = transport.send_receive("3101DF0A3C", 1000).unwrap();
        assert_eq!(start, "7101DF0A01");

        let poll = transport.send_receive("3103DF0A", 1000).unwrap();
        assert_eq!(poll, "7103DF0A02");
    }

    #[test]
    fn simulator_runs_the_visiopark_routine() {
        let mut transport = opened_sim();

        let start = transport.send_receive("3101DF0C", 1000).unwrap();
        assert_eq!(start, "7101DF0C0101");

        assert_eq!(transport.send_receive("3103DF0C", 1000).unwrap(), "7103DF0C0102");
        assert_eq!(transport.send_receive("3103DF0C", 1000).unwrap(), "7103DF0C0103");
        assert_eq!(transport.send_receive("3103DF0C", 1000).unwrap(), "7103DF0C0200");
    }

    #[test]
    fn simulator_reports_an_unsupported_request() {
        let mut transport = opened_sim();
        assert_eq!(transport.send_receive("99", 1000).unwrap(), "7F9931");
    }

    #[test]
    fn simulator_measures_the_battery_voltage() {
        let mut transport = opened_sim();
        let voltage = transport.read_analog_voltage(0).unwrap();
        assert_eq!(voltage, Some(12.64));
    }

    #[test]
    fn simulator_describes_itself() {
        let transport = opened_sim();
        let info = transport.adapter_info();
        assert_eq!(info.kind, TransportKind::Sim);
        assert!(info.connected);
        assert!(info.features.contains(&"sniff".to_string()));
    }

    #[test]
    fn simulator_sniffs_the_pin_exchange() {
        let mut transport = opened_sim();
        let mut frames: Vec<CanFrame> = Vec::new();
        let cancel = AtomicBool::new(false);

        let count = {
            let mut collector = |frame: CanFrame| frames.push(frame);
            transport.sniff_frames(
                &[PIN_CHALLENGE_CAN_ID, PIN_RESPONSE_CAN_ID],
                1000,
                &cancel,
                &mut collector,
            )
        }
        .unwrap();

        assert_eq!(count, 6);
        assert_eq!(frames.len(), 6);

        for (index, frame) in frames.iter().enumerate() {
            let expected_id = if index % 2 == 0 {
                u32::from(PIN_CHALLENGE_CAN_ID)
            } else {
                u32::from(PIN_RESPONSE_CAN_ID)
            };
            assert_eq!(frame.can_id, expected_id);
            assert!(frame.timestamp_ms >= 0.0);
        }

        for window in frames.windows(2) {
            assert!(window[1].timestamp_ms > window[0].timestamp_ms);
        }

        let pin = Pin::from_str(SIM_PIN).unwrap();
        for (index, frame) in frames.iter().enumerate() {
            if index % 2 == 0 {
                assert_eq!(frame.payload[0], 0x00);
                assert_eq!(frame.payload.len(), 6);
            } else {
                assert_eq!(frame.payload[0], 0x04);
                assert_eq!(frame.payload.len(), 5);
                let challenge = &frames[index - 1].payload;
                let expected = compute_pin_response(&pin, challenge);
                assert_eq!(&frame.payload[1..], &expected[..]);
            }
        }
    }

    #[test]
    fn simulator_stops_sniffing_when_cancelled() {
        let mut transport = opened_sim();
        let cancel = AtomicBool::new(true);
        let mut frames: Vec<CanFrame> = Vec::new();
        let count = {
            let mut collector = |frame: CanFrame| frames.push(frame);
            transport.sniff_frames(&[], 1000, &cancel, &mut collector)
        }
        .unwrap();
        assert_eq!(count, 0);
        assert!(frames.is_empty());
    }

    #[test]
    fn discovery_lists_the_simulator_and_the_vci() {
        let devices = discover_devices(None);
        assert!(devices
            .iter()
            .any(|device| device.kind_hint == TransportKind::Sim));
        assert!(devices
            .iter()
            .any(|device| device.kind_hint == TransportKind::Vci));

        let simulator = devices
            .iter()
            .find(|device| device.kind_hint == TransportKind::Sim)
            .unwrap();
        assert_eq!(simulator.port, "sim");
        assert!(simulator.available);
    }

    #[test]
    fn discovery_reports_the_vci_installation() {
        let status = check_vci_installation(None);
        assert!(status.dll_path.contains("VCIAccess.dll"));
        assert!(!status.awroot.is_empty());
        // dll_exists depends on the actual filesystem; just verify the field exists
        let _ = status.dll_exists;
        let _ = status.dtrd_exists;
    }

    #[test]
    fn discovery_reports_the_actia_adapter() {
        let devices = discover_devices(None);
        let actia: Vec<&DetectedDevice> = devices
            .iter()
            .filter(|device| device.kind_hint == TransportKind::ActiaUsb)
            .collect();

        let pnp = list_actia_usb_devices();
        if pnp.is_empty() {
            // No adapter plugged in: nothing has to be reported.
            return;
        }

        assert_eq!(actia.len(), pnp.len());
        for device in &actia {
            assert_eq!(device.vid, Some(0x103A));
            assert!(device.pid.is_some());
            // The adapter is reported whether or not a driver is bound.
            // If driver is bound, it should be available; otherwise not.
            let expected_available = pnp.iter().any(|p| p.driver_bound && p.pid == device.pid.unwrap());
            assert_eq!(device.available, expected_available);
            // Description should indicate the adapter state: connected, driver bound, or native USB protocol
            assert!(
                device.description.contains("connected") 
                    || device.description.contains("driver bound")
                    || device.description.contains("native USB protocol"),
                "the description has to indicate the adapter state: {}",
                device.description
            );
        }
    }

    #[test]
    fn the_actia_adapter_of_the_machine_is_detected() {
        let pnp = list_actia_usb_devices();
        for device in &pnp {
            assert_eq!(device.vid, 0x103A);
            assert!(device.instance_id.contains("VID_103A"));
            // The device should be detected regardless of driver state.
            // If driver is bound, it's healthy; otherwise it has a problem.
            if device.driver_bound {
                assert!(device.is_healthy());
                assert_eq!(device.problem_description(), None);
            } else {
                assert!(!device.is_healthy());
                assert!(device.problem_description().is_some());
            }
        }
    }

    #[test]
    fn can_filter_mask_covers_the_requested_identifiers() {
        assert_eq!(compute_can_filter_mask(&[0x072, 0x0A8]), (0x020, 0x725));
        assert_eq!(compute_can_filter_mask(&[]), (0x000, 0x000));
        assert_eq!(compute_can_filter_mask(&[0x072]), (0x072, 0x7FF));
    }

    #[test]
    fn native_responses_are_extracted() {
        assert_eq!(parse_native_response("62F1905646"), "62F1905646");
        assert_eq!(parse_native_response("SEARCHING...\n62F1905646"), "62F1905646");
        assert_eq!(parse_native_response(""), "");
    }

    #[test]
    fn elm_errors_are_detected() {
        assert!(detect_elm_error("NO DATA").is_some());
        assert!(detect_elm_error("CAN ERROR").is_some());
        assert!(detect_elm_error("?").is_some());
        assert!(detect_elm_error("62F1905646").is_none());
    }

    #[test]
    fn flow_control_frames_are_decoded() {
        let (bs, stmin) = parse_flow_control_hex("30 00 00").unwrap();
        assert_eq!(bs, 0);
        assert_eq!(stmin, 0);

        let (bs, stmin) = parse_flow_control_hex("300000").unwrap();
        assert_eq!(bs, 0);
        assert_eq!(stmin, 0);

        assert!(parse_flow_control_hex("garbage").is_err());
    }

    #[test]
    fn monitored_can_lines_are_decoded() {
        let (can_id, payload) = parse_monitor_can_line("072 8 01 02 03 04 05 06 07").unwrap();
        assert_eq!(can_id, 0x072);
        assert_eq!(payload, vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07]);

        assert!(parse_monitor_can_line("").is_none());
        assert!(parse_monitor_can_line("ZZZ 1 2").is_none());
    }

    #[test]
    fn adapter_voltage_is_parsed() {
        assert_eq!(parse_voltage("13.5V"), Some(13.5));
        assert_eq!(parse_voltage("12.64 V"), Some(12.64));
        assert_eq!(parse_voltage("nonsense"), None);
    }

    #[test]
    fn factory_builds_a_simulator() {
        let mut cfg = TransportConfig::default();
        cfg.kind = TransportKind::Sim;
        let transport = create_transport(&cfg).unwrap();
        assert_eq!(transport.adapter_info().kind, TransportKind::Sim);
    }

    #[test]
    fn factory_builds_every_hardware_adapter() {
        let mut cfg = TransportConfig::default();
        cfg.port = Some("COM3".to_string());
        cfg.url = Some("ws://127.0.0.1:9000".to_string());

        for kind in [
            TransportKind::Serial,
            TransportKind::Elm327,
            TransportKind::Slcan,
            TransportKind::WebSocket,
            TransportKind::ActiaUsb,
        ] {
            cfg.kind = kind;
            let transport = create_transport(&cfg).unwrap();
            assert_eq!(transport.adapter_info().kind, kind);
        }

        cfg.kind = TransportKind::Vci;
        let transport = create_transport(&cfg).unwrap();
        assert!(matches!(
            transport.adapter_info().kind,
            TransportKind::Vci | TransportKind::ActiaUsb
        ));
    }

    #[test]
    fn factory_reports_missing_configuration() {
        let mut cfg = TransportConfig::default();

        cfg.kind = TransportKind::Serial;
        assert!(matches!(create_transport(&cfg), Err(TransportError::InvalidConfig(_))));

        cfg.kind = TransportKind::Elm327;
        assert!(matches!(create_transport(&cfg), Err(TransportError::InvalidConfig(_))));

        cfg.kind = TransportKind::Slcan;
        assert!(matches!(create_transport(&cfg), Err(TransportError::InvalidConfig(_))));

        cfg.kind = TransportKind::WebSocket;
        assert!(matches!(create_transport(&cfg), Err(TransportError::InvalidConfig(_))));
    }

    #[test]
    fn transport_kinds_are_parsed_from_strings() {
        assert_eq!("sim".parse::<TransportKind>().unwrap(), TransportKind::Sim);
        assert_eq!("ELM327".parse::<TransportKind>().unwrap(), TransportKind::Elm327);
        assert_eq!("websocket".parse::<TransportKind>().unwrap(), TransportKind::WebSocket);
        assert!("nope".parse::<TransportKind>().is_err());
    }
}
