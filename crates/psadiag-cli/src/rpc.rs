use anyhow::{Context, Result};
use psadiag_core::{BackendHandle, Req, Resp, RpcRequest, RpcResponse};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{stdin, stdout, BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

pub struct RpcDaemon {
    backend: BackendHandle,
    pretty: bool,
    op_id_to_req_id: Arc<Mutex<HashMap<String, Option<String>>>>,
    simple_req_ids: Arc<Mutex<VecDeque<Option<String>>>>,
    one_shot_ops: Arc<Mutex<HashSet<String>>>,
    in_flight: Arc<AtomicUsize>,
}

impl RpcDaemon {
    pub fn new(pretty: bool) -> Result<Self> {
        let backend = BackendHandle::new(None)?;
        Ok(Self {
            backend,
            pretty,
            op_id_to_req_id: Arc::new(Mutex::new(HashMap::new())),
            simple_req_ids: Arc::new(Mutex::new(VecDeque::new())),
            one_shot_ops: Arc::new(Mutex::new(HashSet::new())),
            in_flight: Arc::new(AtomicUsize::new(0)),
        })
    }

    pub async fn run(&mut self) -> Result<i32> {
        let event_rx = self.backend.events();
        let op_id_map = self.op_id_to_req_id.clone();
        let simple_queue = self.simple_req_ids.clone();
        let one_shot_ops = self.one_shot_ops.clone();
        let in_flight = self.in_flight.clone();
        let pretty = self.pretty;

        let writer: Arc<Mutex<Box<dyn Write + Send>>> = Arc::new(Mutex::new(Box::new(stdout())));

        let event_writer = writer.clone();
        let event_op_id_map = op_id_map.clone();
        let event_simple_queue = simple_queue.clone();
        let event_one_shot_ops = one_shot_ops.clone();
        let event_in_flight = in_flight.clone();

        std::thread::spawn(move || {
            while let Ok(resp) = event_rx.recv() {
                let req_id = match &resp {
                    Resp::ScanProgress { op_id, .. }
                    | Resp::ZoneProgress { op_id, .. }
                    | Resp::RoutineStep { op_id, .. }
                    | Resp::FlashProgress { op_id, .. }
                    | Resp::KeyProgress { op_id, .. }
                    | Resp::CanFrame { op_id, .. } => {
                        event_op_id_map.lock().unwrap().get(op_id).cloned().flatten()
                    }
                    Resp::LiveSamples { op_id, .. } => {
                        if event_one_shot_ops.lock().unwrap().remove(op_id) {
                            event_in_flight.fetch_sub(1, Ordering::SeqCst);
                            event_op_id_map.lock().unwrap().remove(op_id).flatten()
                        } else {
                            event_op_id_map.lock().unwrap().get(op_id).cloned().flatten()
                        }
                    }
                    Resp::ScanComplete { op_id, .. }
                    | Resp::ZonesRead { op_id, .. }
                    | Resp::ZonesWritten { op_id, .. }
                    | Resp::LiveDone { op_id, .. }
                    | Resp::RoutineDone { op_id, .. }
                    | Resp::FlashDone { op_id, .. }
                    | Resp::KeyDone { op_id, .. }
                    | Resp::PinDone { op_id, .. }
                    | Resp::SniffDone { op_id, .. }
                    | Resp::Cancelled { op_id }
                    | Resp::Error { op_id: Some(op_id), .. }
                    | Resp::AllDtcsCleared { op_id, .. } => {
                        let removed = event_op_id_map.lock().unwrap().remove(op_id);
                        event_in_flight.fetch_sub(1, Ordering::SeqCst);
                        removed.flatten()
                    }
                    Resp::Pong
                    | Resp::Devices(_)
                    | Resp::Connected(_)
                    | Resp::Disconnected
                    | Resp::AdapterInfo(_)
                    | Resp::EcuList(_)
                    | Resp::VehicleInfo(_)
                    | Resp::Dtcs(_)
                    | Resp::DtcsCleared { .. }
                    | Resp::ActuatorDone(_)
                    | Resp::EcuResetDone { .. }
                    | Resp::FlashInspected(_)
                    | Resp::RawResult(_)
                    | Resp::EcuIdent(_)
                    | Resp::DtcSnapshot(_)
                    | Resp::BsiFaultLog(_)
                    | Resp::Error { op_id: None, .. }
                    | Resp::Log { .. } => event_simple_queue.lock().unwrap().pop_front().flatten(),
                };

                let response = RpcResponse {
                    id: req_id,
                    resp,
                };

                if let Err(e) = write_response(&event_writer, &response, pretty) {
                    eprintln!("Failed to write response: {}", e);
                }
            }
        });

        let mut reader = BufReader::new(stdin());
        let mut line = String::new();

        loop {
            line.clear();
            let bytes = reader.read_line(&mut line).context("Failed to read stdin")?;
            if bytes == 0 {
                break;
            }

            let line = line.trim();
            if line.is_empty() {
                continue;
            }

            let request: RpcRequest = match serde_json::from_str(line) {
                Ok(req) => req,
                Err(e) => {
                    let error_resp = RpcResponse {
                        id: None,
                        resp: Resp::Error {
                            op_id: None,
                            code: 2,
                            message: format!("Invalid JSON: {}", e),
                        },
                    };
                    write_response(&writer, &error_resp, pretty)?;
                    continue;
                }
            };

            let req_id = request.id.clone();
            let is_shutdown = matches!(&request.req, Req::Shutdown);
            let is_read_live_once = matches!(&request.req, Req::ReadLiveOnce { .. });
            let is_cancel = matches!(&request.req, Req::Cancel { .. });

            let cancel_target = if let Req::Cancel { op_id } = &request.req {
                Some(op_id.clone())
            } else {
                None
            };

            let is_simple = matches!(
                &request.req,
                Req::Ping
                    | Req::DiscoverDevices { .. }
                    | Req::Connect(_)
                    | Req::Disconnect
                    | Req::AdapterInfo
                    | Req::ListEcus
                    | Req::VehicleInfo { .. }
                    | Req::ReadDtcs { .. }
                    | Req::ClearDtcs { .. }
                    | Req::RunActuator { .. }
                    | Req::ResetEcu { .. }
                    | Req::InspectFlash { .. }
                    | Req::RawCommand { .. }
                    | Req::Shutdown
                    | Req::ReadEcuIdent { .. }
                    | Req::ReadDtcSnapshot { .. }
                    | Req::ReadBsiFaultLog
            );

            if is_simple {
                simple_queue.lock().unwrap().push_back(req_id.clone());
                in_flight.fetch_add(1, Ordering::SeqCst);
            } else if is_read_live_once {
                in_flight.fetch_add(1, Ordering::SeqCst);
            } else if is_cancel {
                if let Some(target_op_id) = &cancel_target {
                    let mut map = op_id_map.lock().unwrap();
                    if !map.contains_key(target_op_id) {
                        map.insert(target_op_id.clone(), req_id.clone());
                    }
                }
                in_flight.fetch_add(1, Ordering::SeqCst);
            } else {
                in_flight.fetch_add(1, Ordering::SeqCst);
            }

            let req = request.req;
            let op_id = match self.backend.submit(req) {
                Ok(id) => id,
                Err(e) => {
                    if is_simple {
                        simple_queue.lock().unwrap().pop_back();
                        in_flight.fetch_sub(1, Ordering::SeqCst);
                    } else if is_read_live_once {
                        in_flight.fetch_sub(1, Ordering::SeqCst);
                    } else if is_cancel {
                        in_flight.fetch_sub(1, Ordering::SeqCst);
                    } else {
                        in_flight.fetch_sub(1, Ordering::SeqCst);
                    }

                    let error_resp = RpcResponse {
                        id: req_id,
                        resp: Resp::Error {
                            op_id: None,
                            code: 1,
                            message: e.to_string(),
                        },
                    };
                    write_response(&writer, &error_resp, pretty)?;
                    continue;
                }
            };

            if is_read_live_once {
                one_shot_ops.lock().unwrap().insert(op_id.clone());
                op_id_map.lock().unwrap().insert(op_id, req_id);
            } else if is_cancel {
                if let Some(target_op_id) = cancel_target {
                    op_id_map.lock().unwrap().entry(target_op_id).or_insert(req_id);
                }
            } else if !is_simple {
                op_id_map.lock().unwrap().insert(op_id, req_id);
            }

            if is_shutdown {
                self.backend.shutdown();
                break;
            }
        }

        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while in_flight.load(Ordering::SeqCst) > 0 {
            if std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }

        Ok(0)
    }
}

fn write_response(
    writer: &Arc<Mutex<Box<dyn Write + Send>>>,
    response: &RpcResponse,
    pretty: bool,
) -> Result<()> {
    let json = if pretty {
        serde_json::to_string_pretty(response)?
    } else {
        serde_json::to_string(response)?
    };
    let mut w = writer.lock().unwrap();
    writeln!(w, "{}", json)?;
    w.flush()?;
    Ok(())
}