use psadiag_core::{BackendHandle, Req, Resp};
use psadiag_transport::{EcuTarget, ProtocolKind, BusKind, TransportKind, TransportConfig};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

async fn connect_sim(handle: &BackendHandle) {
    let config = TransportConfig {
        kind: TransportKind::Sim,
        ..Default::default()
    };
    let op_id = handle.submit(Req::Connect(config)).expect("Failed to submit connect");
    wait_for(handle, |r| matches!(r, Resp::Connected(_)), Duration::from_secs(2)).await;
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id));
}

async fn wait_for(handle: &BackendHandle, predicate: impl Fn(&Resp) -> bool, timeout: Duration) -> Option<Resp> {
    let events = handle.events();
    let start = std::time::Instant::now();
    while start.elapsed() < timeout {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(100)) {
            if predicate(&resp) {
                return Some(resp);
            }
        }
    }
    None
}

#[tokio::test]
async fn test_ping_pong() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    let op_id = handle.submit(Req::Ping).expect("Failed to submit ping");

    let events = handle.events();
    let mut got_pong = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Pong = resp {
                got_pong = true;
                break;
            }
        }
    }
    assert!(got_pong, "Expected Pong response for Ping request");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id), "Operation should be completed");
}

#[tokio::test]
async fn test_clear_dtcs_requires_confirmation() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");

    let config = TransportConfig {
        kind: TransportKind::Sim,
        ..Default::default()
    };
    let connect_op = handle.submit(Req::Connect(config)).expect("Failed to submit connect");

    let events = handle.events();
    let mut connected = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Connected(_) = resp {
                connected = true;
                break;
            }
        }
    }
    assert!(connected, "Should connect to simulator");
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(!handle.is_running(&connect_op), "Connect operation should complete");

    let target = EcuTarget::new("752", "652", ProtocolKind::Uds, BusKind::Diag);
    let op_id = handle.submit(Req::ClearDtcs { target, confirmed: false }).expect("Failed to submit clear dtcs");

    let mut got_error = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Error { code, message, .. } = resp {
                assert_eq!(code, 5, "Expected safety confirmation error code 5, got {}", code);
                assert!(message.contains("confirm"), "Error message should mention confirmation: {}", message);
                got_error = true;
                break;
            }
        }
    }
    assert!(got_error, "Expected Error response with code 5 for unconfirmed ClearDtcs");
    assert!(!handle.is_running(&op_id), "Operation should be completed");
}

#[tokio::test]
async fn test_cancel_operation() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");

    let op_id = handle.submit(Req::GlobalScan { bus: None }).expect("Failed to submit global scan");

    let events = handle.events();
    let mut scan_started = false;
    for _ in 0..20 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(200)) {
            match resp {
                Resp::ScanProgress { .. } => {
                    scan_started = true;
                    break;
                }
                Resp::Error { .. } => {
                    break;
                }
                _ => {}
            }
        }
    }

    if scan_started {
        handle.cancel(&op_id);
        let mut got_cancelled = false;
        for _ in 0..10 {
            if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
                if let Resp::Cancelled { op_id: cancelled_id } = resp {
                    assert_eq!(cancelled_id, op_id);
                    got_cancelled = true;
                    break;
                }
            }
        }
        assert!(got_cancelled, "Expected Cancelled response after cancel()");
    } else {
        println!("GlobalScan didn't start in time, skipping cancel assertion");
    }
}

#[tokio::test]
async fn test_connect_disconnect_simulator() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");

    let config = TransportConfig {
        kind: TransportKind::Sim,
        ..Default::default()
    };
    let op_id = handle.submit(Req::Connect(config)).expect("Failed to submit connect");

    let events = handle.events();
    let mut got_connected = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Connected(_) = resp {
                got_connected = true;
                break;
            }
        }
    }
    assert!(got_connected, "Expected Connected response");

    let op_id2 = handle.submit(Req::Disconnect).expect("Failed to submit disconnect");
    let mut got_disconnected = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Disconnected = resp {
                got_disconnected = true;
                break;
            }
        }
    }
    assert!(got_disconnected, "Expected Disconnected response");
    tokio::time::sleep(Duration::from_millis(10)).await;

    assert!(!handle.is_running(&op_id));
    assert!(!handle.is_running(&op_id2));
}

#[tokio::test]
async fn test_list_ecus() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");

    let config = TransportConfig {
        kind: TransportKind::Sim,
        ..Default::default()
    };
    let _ = handle.submit(Req::Connect(config)).expect("Failed to connect");
    let _ = wait_for(&handle, |r| matches!(r, Resp::Connected(_)), Duration::from_secs(2)).await;

    let op_id = handle.submit(Req::ListEcus).expect("Failed to submit list ecus");
    let events = handle.events();
    let mut got_list = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::EcuList(ecus) = resp {
                assert!(!ecus.is_empty(), "ECU list should not be empty");
                got_list = true;
                break;
            }
        }
    }
    assert!(got_list, "Expected EcuList response");
    assert!(!handle.is_running(&op_id));
}

#[tokio::test]
async fn test_submit_async_context_safety() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");

    let op_id = handle.submit(Req::Ping).expect("Failed to submit ping from async context");

    tokio::time::sleep(Duration::from_millis(10)).await;

    let events = handle.events();
    let mut got_pong = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Pong = resp {
                got_pong = true;
                break;
            }
        }
    }
    assert!(got_pong, "Expected Pong response for Ping request");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id), "Operation should be completed after async sleep");
}

#[tokio::test]
async fn test_wake_callback_invoked() {
    let counter = Arc::new(AtomicUsize::new(0));
    let counter_clone = counter.clone();
    let handle = BackendHandle::new(Some(Arc::new(move || {
        counter_clone.fetch_add(1, Ordering::SeqCst);
    }))).expect("Failed to create backend");

    let op_id = handle.submit(Req::Ping).expect("Failed to submit ping");

    let events = handle.events();
    let mut got_pong = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Pong = resp {
                got_pong = true;
                break;
            }
        }
    }
    assert!(got_pong, "Expected Pong response");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(counter.load(Ordering::SeqCst) >= 1, "Wake callback should have been invoked");
    assert!(!handle.is_running(&op_id), "Operation should be completed");
}

#[tokio::test]
async fn test_transport_preserved_after_error() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    connect_sim(&handle).await;

    let target = EcuTarget::new("752", "652", ProtocolKind::Uds, BusKind::Diag);
    let op_id = handle.submit(Req::ClearDtcs { target, confirmed: false }).expect("Failed to submit clear dtcs");

    let events = handle.events();
    let mut got_error = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Error { code, .. } = resp {
                assert_eq!(code, 5, "Expected safety confirmation error code 5");
                got_error = true;
                break;
            }
        }
    }
    assert!(got_error, "Expected Error response with code 5");
    assert!(!handle.is_running(&op_id), "Operation should be completed");

    let op_id2 = handle.submit(Req::GlobalScan { bus: None }).expect("Failed to submit global scan");
    let mut got_scan_complete = false;
    for _ in 0..30 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::ScanComplete { report, .. } = resp {
                assert!(report.present_count > 0, "Scan should find ECUs");
                got_scan_complete = true;
                break;
            }
        }
    }
    assert!(got_scan_complete, "Expected ScanComplete response with present ECUs");
    assert!(!handle.is_running(&op_id2), "Operation should be completed");
}

#[tokio::test]
async fn test_sniff_pin_recovers_a7k2() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    connect_sim(&handle).await;

    let op_id = handle.submit(Req::SniffPin { duration_ms: 500 }).expect("Failed to submit sniff pin");

    let events = handle.events();
    let mut got_pin_done = false;
    for _ in 0..20 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::PinDone { result, .. } = resp {
                assert!(!result.candidates.is_empty(), "PIN candidates should not be empty");
                assert!(result.candidates.iter().any(|c| c == "A7K2"), "PIN A7K2 should be in candidates: {:?}", result.candidates);
                got_pin_done = true;
                break;
            }
        }
    }
    assert!(got_pin_done, "Expected PinDone response with A7K2");
    assert!(!handle.is_running(&op_id), "Operation should be completed");
}

#[tokio::test]
async fn test_reset_ecu_safety_gate_and_success() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    connect_sim(&handle).await;

    let target = EcuTarget::new("752", "652", ProtocolKind::Uds, BusKind::Diag);
    let op_id = handle.submit(Req::ResetEcu {
        target: target.clone(),
        reset_type: "soft".into(),
        ecu_name: Some("BSI2010".into()),
        confirmed: false,
    }).expect("Failed to submit reset ecu");

    let events = handle.events();
    let mut got_error = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Error { code, .. } = resp {
                assert_eq!(code, 5, "Expected safety confirmation error code 5, got {}", code);
                got_error = true;
                break;
            }
        }
    }
    assert!(got_error, "Expected Error response with code 5 for unconfirmed ResetEcu");
    assert!(!handle.is_running(&op_id), "Operation should be completed");

    let op_id2 = handle.submit(Req::ResetEcu {
        target,
        reset_type: "soft".into(),
        ecu_name: Some("BSI2010".into()),
        confirmed: true,
    }).expect("Failed to submit reset ecu confirmed");

    let mut got_reset_done = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::EcuResetDone { ok, .. } = resp {
                assert!(ok, "ECU reset should succeed");
                got_reset_done = true;
                break;
            }
        }
}
assert!(got_reset_done, "Expected EcuResetDone response with ok=true");
    assert!(!handle.is_running(&op_id2), "Operation should be completed");
}

#[tokio::test]
async fn test_read_ecu_ident_and_bsi_log() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");

    let config = TransportConfig {
        kind: TransportKind::Sim,
        ..Default::default()
    };
    let connect_op_id = handle.submit(Req::Connect(config)).expect("Failed to submit connect");

    let events = handle.events();
    let mut got_connected = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Connected(_) = resp {
                got_connected = true;
                break;
            }
        }
    }
    assert!(got_connected, "Expected Connected response");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&connect_op_id));

    let target = EcuTarget {
        tx_id: "752".into(),
        rx_id: "652".into(),
        protocol: ProtocolKind::Uds,
        bus: BusKind::Diag,
        target: Some("752:652".into()),
        lin_id: None,
        dialog_type: None,
    };

    let op_id = handle
        .submit(Req::ReadEcuIdent { target: target.clone() })
        .expect("Failed to submit ReadEcuIdent");

    let mut got_ident = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::EcuIdent(info) = resp {
                assert!(info.vin.is_some(), "VIN should be present");
                got_ident = true;
                break;
            }
        }
    }
    assert!(got_ident, "Expected EcuIdent response");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id));

    let op_id2 = handle
        .submit(Req::ReadBsiFaultLog)
        .expect("Failed to submit ReadBsiFaultLog");

    let mut got_fault_log = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::BsiFaultLog(report) = resp {
                assert!(!report.entries.is_empty(), "Fault log should have entries");
                got_fault_log = true;
                break;
            }
        }
    }
    assert!(got_fault_log, "Expected BsiFaultLog response");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id2));
}

#[tokio::test]
async fn test_clear_all_dtcs_safety_and_success() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");

    let config = TransportConfig {
        kind: TransportKind::Sim,
        ..Default::default()
    };
    let connect_op_id = handle.submit(Req::Connect(config)).expect("Failed to submit connect");

    let events = handle.events();
    let mut got_connected = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Connected(_) = resp {
                got_connected = true;
                break;
            }
        }
    }
    assert!(got_connected, "Expected Connected response");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&connect_op_id));

    let op_id = handle
        .submit(Req::ClearAllDtcs { bus: Some("can".into()), confirmed: false })
        .expect("Failed to submit ClearAllDtcs unconfirmed");

    let mut got_safety_error = false;
    for _ in 0..10 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            if let Resp::Error { code, .. } = resp {
                assert_eq!(code, 5, "Expected safety confirmation error code 5, got {}", code);
                got_safety_error = true;
                break;
            }
        }
    }
    assert!(got_safety_error, "Expected Error response with code 5 for unconfirmed ClearAllDtcs");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id));

    let op_id2 = handle
        .submit(Req::ClearAllDtcs { bus: Some("can".into()), confirmed: true })
        .expect("Failed to submit ClearAllDtcs confirmed");

    let mut got_global_clear = false;
    for _ in 0..60 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(1000)) {
            if let Resp::AllDtcsCleared { report, .. } = resp {
                let bsi_result = report.results.iter().find(|r| r.id == "BSI2010");
                let engine_result = report.results.iter().find(|r| r.id == "INJ_CMM");
                assert!(bsi_result.is_some(), "Should have result for BSI2010");
                assert!(engine_result.is_some(), "Should have result for INJ_CMM");
                assert!(bsi_result.unwrap().ok, "BSI2010 should be cleared");
                assert!(engine_result.unwrap().ok, "INJ_CMM should be cleared");
                got_global_clear = true;
                break;
            }
        }
    }
    assert!(got_global_clear, "Expected AllDtcsCleared response with success");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id2));
}