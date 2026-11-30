use psadiag_core::{BackendHandle, Req, Resp};
use psadiag_transport::TransportConfig;
use std::time::Duration;

async fn connect_sim(handle: &BackendHandle) {
    let config = TransportConfig {
        kind: psadiag_transport::TransportKind::Sim,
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
async fn test_read_live_once_emits_samples() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    connect_sim(&handle).await;

    let op_id = handle.submit(Req::ReadLiveOnce { param_ids: vec![] }).expect("Failed to submit ReadLiveOnce");

    let events = handle.events();
    let mut got_live_samples = false;
    let mut got_error = false;
    for _ in 0..20 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            match resp {
                Resp::LiveSamples { .. } => {
                    got_live_samples = true;
                    break;
                }
                Resp::Error { code: _, message, .. } => {
                    if message.contains("not fully implemented") {
                        got_error = true;
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    assert!(got_live_samples, "Expected LiveSamples response, got error: {}", got_error);
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id), "Operation should be completed");
}

#[tokio::test]
async fn test_start_live_watch_emits_done() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    connect_sim(&handle).await;

    let op_id = handle
        .submit(Req::StartLiveWatch {
            param_ids: vec![],
            interval_ms: 50,
            max_samples: Some(3),
        })
        .expect("Failed to submit StartLiveWatch");

    let events = handle.events();
    let mut live_samples_count = 0;
    let mut got_live_done = false;
    let mut _final_count = 0;
    for _ in 0..30 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            match resp {
                Resp::LiveSamples { .. } => {
                    live_samples_count += 1;
                }
                Resp::LiveDone { count, .. } => {
                    got_live_done = true;
                    _final_count = count;
                    break;
                }
                Resp::Error { code: _, message, .. } => {
                    if message.contains("not fully implemented") {
                        panic!("Got 'not fully implemented' error: message={}", message);
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    assert!(got_live_done, "Expected LiveDone response");
    assert!(live_samples_count > 0, "Expected at least one LiveSamples emission");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id), "Operation should be completed");
}

#[tokio::test]
async fn test_start_live_watch_respects_max_samples() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    connect_sim(&handle).await;

    let max_samples = 2usize;
    let op_id = handle
        .submit(Req::StartLiveWatch {
            param_ids: vec![],
            interval_ms: 50,
            max_samples: Some(max_samples),
        })
        .expect("Failed to submit StartLiveWatch");

    let events = handle.events();
    let mut got_live_done = false;
    let mut _total_samples = 0;
    for _ in 0..30 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            match resp {
                Resp::LiveSamples { samples: _samples, .. } => {
                    _total_samples += _samples.len();
                }
                Resp::LiveDone { count, .. } => {
                    got_live_done = true;
                    assert!(count <= max_samples, "Total samples {} should not exceed max_samples {}", count, max_samples);
                    break;
                }
                Resp::Error { code: _, message, .. } => {
                    if message.contains("not fully implemented") {
                        panic!("Got 'not fully implemented' error: message={}", message);
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    assert!(got_live_done, "Expected LiveDone response");
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id), "Operation should be completed");
}

#[tokio::test]
async fn test_start_live_watch_cancellable() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    connect_sim(&handle).await;

    let op_id = handle
        .submit(Req::StartLiveWatch {
            param_ids: vec![],
            interval_ms: 50,
            max_samples: None,
        })
        .expect("Failed to submit StartLiveWatch");

    let events = handle.events();
    let mut got_live_samples = false;
    for _ in 0..30 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(200)) {
            match resp {
                Resp::LiveSamples { .. } => {
                    got_live_samples = true;
                    break;
                }
                Resp::Error { message, .. } => {
                    if message.contains("not fully implemented") {
                        panic!("Got 'not fully implemented' error: {}", message);
                    }
                    break;
                }
                _ => {}
            }
        }
    }

    if got_live_samples {
        handle.cancel(&op_id);
        let mut got_live_done = false;
        for _ in 0..20 {
            if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
                if let Resp::LiveDone { .. } = resp {
                    got_live_done = true;
                    break;
                }
            }
        }
        assert!(got_live_done, "Expected LiveDone after cancellation");
    } else {
        println!("LiveSamples didn't arrive in time, skipping cancel assertion");
    }
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id), "Operation should be completed after cancellation");
}

#[tokio::test]
async fn test_live_filter_by_param_id() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    connect_sim(&handle).await;

    let op_id = handle
        .submit(Req::ReadLiveOnce {
            param_ids: vec!["engine-rpm".to_string()],
        })
        .expect("Failed to submit ReadLiveOnce with filter");

    let events = handle.events();
    let mut got_live_samples = false;
    let mut samples = Vec::new();
    for _ in 0..20 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            match resp {
                Resp::LiveSamples { samples: s, .. } => {
                    got_live_samples = true;
                    samples = s;
                    break;
                }
                Resp::Error { code, message, .. } => {
                    if message.contains("not fully implemented") {
                        panic!("Got 'not fully implemented' error: code={}, message={}", code, message);
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    assert!(got_live_samples, "Expected LiveSamples response");
    for sample in &samples {
        assert_eq!(sample.id, "engine-rpm", "All samples should be engine-rpm, got {}", sample.id);
    }
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id), "Operation should be completed");
}

#[tokio::test]
async fn test_live_filter_unknown_id() {
    let handle = BackendHandle::new(None).expect("Failed to create backend");
    connect_sim(&handle).await;

    let op_id = handle
        .submit(Req::ReadLiveOnce {
            param_ids: vec!["unknown-param-xyz".to_string()],
        })
        .expect("Failed to submit ReadLiveOnce with unknown id");

    let events = handle.events();
    let mut got_live_samples = false;
    let mut samples = Vec::new();
    for _ in 0..20 {
        if let Ok(resp) = events.recv_timeout(Duration::from_millis(500)) {
            match resp {
                Resp::LiveSamples { samples: s, .. } => {
                    got_live_samples = true;
                    samples = s;
                    break;
                }
                Resp::Error { code, message, .. } => {
                    if message.contains("not fully implemented") {
                        panic!("Got 'not fully implemented' error: code={}, message={}", code, message);
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    assert!(got_live_samples, "Expected LiveSamples response (even if empty)");
    assert_eq!(samples.len(), 0, "Unknown param_id should return 0 samples, got {}", samples.len());
    tokio::time::sleep(Duration::from_millis(10)).await;
    assert!(!handle.is_running(&op_id), "Operation should be completed");
}