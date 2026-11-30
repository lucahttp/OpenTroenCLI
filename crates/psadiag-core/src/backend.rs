use crate::error::{CoreError, Result};
use crate::ops::{flash_ecu, inspect_flash_file, read_live_samples_filtered, run_actuator, run_routine};
use crate::rpc_types::{Req, Resp};
use crate::scan_dtc::{clear_all_dtcs, clear_dtcs, global_scan, read_dtcs, read_vehicle_info, read_bsi_fault_log, read_dtc_snapshot, read_ecu_ident};
use crate::security::{capture_and_recover_pin, find_ecu_access_key, is_destructive_raw_command, send_raw_command, sniff_can_bus};
use crate::session::DiagSession;
use crate::zones::{read_zones, write_zones};
use psadiag_db::catalog::DiagnosticDb;
use psadiag_transport::{BusKind, Transport, discovery::discover_devices, create_transport};
use crossbeam_channel::{unbounded, Receiver, Sender};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::Mutex as AsyncMutex;

pub struct RuntimeHolder(StdMutex<Option<Runtime>>);

impl Drop for RuntimeHolder {
    fn drop(&mut self) {
        if let Some(rt) = self.0.lock().unwrap().take() {
            std::thread::spawn(move || {
                rt.shutdown_timeout(Duration::from_secs(1));
            });
        }
    }
}

pub struct BackendContext {
    transport: Option<Arc<AsyncMutex<Box<dyn Transport + Send>>>>,
    db: DiagnosticDb,
    cancel_registry: Arc<StdMutex<HashMap<String, Arc<AtomicBool>>>>,
    event_tx: Sender<Resp>,
    wake_callback: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl BackendContext {
    pub fn new(
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
        event_tx: Sender<Resp>,
        cancel_registry: Arc<StdMutex<HashMap<String, Arc<AtomicBool>>>>,
    ) -> Result<Self> {
        let db = DiagnosticDb::load_from_assets(None)?;
        Ok(Self {
            transport: None,
            db,
            cancel_registry,
            event_tx,
            wake_callback: wake,
        })
    }

    fn emit(&self, resp: Resp) {
        let _ = self.event_tx.send(resp);
        if let Some(wake) = &self.wake_callback {
            wake();
        }
    }

    fn get_transport(&self) -> Result<Arc<AsyncMutex<Box<dyn Transport + Send>>>> {
        self.transport.clone().ok_or(CoreError::NotConnected)
    }

    async fn unregister_cancel(&self, op_id: &str) {
        let mut registry = self.cancel_registry.lock().unwrap();
        registry.remove(op_id);
    }

    async fn _is_cancelled(&self, op_id: &str) -> bool {
        let registry = self.cancel_registry.lock().unwrap();
        registry.get(op_id).map(|f| f.load(Ordering::Relaxed)).unwrap_or(false)
    }
}

#[derive(Clone)]
pub struct BackendHandle {
    runtime: Arc<RuntimeHolder>,
    context: Arc<AsyncMutex<BackendContext>>,
    event_rx: Receiver<Resp>,
    event_tx: Sender<Resp>,
    cancel_registry: Arc<StdMutex<HashMap<String, Arc<AtomicBool>>>>,
    op_counter: Arc<AtomicUsize>,
    wake_callback: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl BackendHandle {
    pub fn new(wake: Option<Arc<dyn Fn() + Send + Sync>>) -> Result<Self> {
        let runtime = Arc::new(RuntimeHolder(StdMutex::new(Some(Runtime::new()?))));
        let (event_tx, event_rx) = unbounded();
        let cancel_registry: Arc<StdMutex<HashMap<String, Arc<AtomicBool>>>> = Arc::new(StdMutex::new(HashMap::new()));
        let op_counter = Arc::new(AtomicUsize::new(0));

        let context = Arc::new(AsyncMutex::new(BackendContext::new(
            wake.clone(),
            event_tx.clone(),
            cancel_registry.clone(),
        )?));

        Ok(Self {
            runtime,
            context,
            event_rx,
            event_tx,
            cancel_registry,
            op_counter,
            wake_callback: wake,
        })
    }

    pub fn submit(&self, req: Req) -> Result<String> {
        let op_id = {
            let n = self.op_counter.fetch_add(1, Ordering::Relaxed);
            format!("op-{}", n)
        };

        match &req {
            Req::Ping => {
                let _ = self.event_tx.send(Resp::Pong);
                if let Some(wake) = &self.wake_callback {
                    wake();
                }
                return Ok(op_id);
            }
            Req::Cancel { op_id: target_id } => {
                {
                    let registry = self.cancel_registry.lock().unwrap();
                    if let Some(flag) = registry.get(target_id) {
                        flag.store(true, Ordering::Relaxed);
                    }
                }
                let _ = self.event_tx.send(Resp::Cancelled { op_id: target_id.clone() });
                if let Some(wake) = &self.wake_callback {
                    wake();
                }
                return Ok(op_id);
            }
            _ => {}
        }

        let cancel_flag = {
            let mut registry = self.cancel_registry.lock().unwrap();
            let flag = Arc::new(AtomicBool::new(false));
            registry.insert(op_id.clone(), flag.clone());
            flag
        };

        let context = self.context.clone();
        let runtime = self.runtime.clone();
        let op_id_for_spawn = op_id.clone();
        let req_for_spawn = req;

        let rt_guard = runtime.0.lock().unwrap();
        if let Some(rt) = rt_guard.as_ref() {
            rt.spawn(async move {
                let mut ctx = context.lock().await;
                if let Err(e) = dispatch(req_for_spawn, &mut ctx, op_id_for_spawn.clone(), cancel_flag).await {
                    ctx.emit(Resp::Error {
                        op_id: Some(op_id_for_spawn.clone()),
                        code: e.exit_code(),
                        message: e.to_string(),
                    });
                }
                ctx.unregister_cancel(&op_id_for_spawn).await;
            });
        }

        Ok(op_id)
    }

    pub fn events(&self) -> Receiver<Resp> {
        self.event_rx.clone()
    }

    pub fn cancel(&self, op_id: &str) -> bool {
        let registry = self.cancel_registry.lock().unwrap();
        if let Some(flag) = registry.get(op_id) {
            flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    pub fn shutdown(&self) {
        let rt = {
            let mut rt_guard = self.runtime.0.lock().unwrap();
            rt_guard.take()
        };
        if let Some(rt) = rt {
            rt.shutdown_timeout(Duration::from_secs(1));
        }
        let mut registry = self.cancel_registry.lock().unwrap();
        registry.clear();
    }

    pub fn is_running(&self, op_id: &str) -> bool {
        let registry = self.cancel_registry.lock().unwrap();
        registry.contains_key(op_id)
    }
}

async fn dispatch(
    req: Req,
    ctx: &mut BackendContext,
    op_id: String,
    cancel: Arc<AtomicBool>,
) -> Result<()> {
    match req {
        Req::Ping => {
            ctx.emit(Resp::Pong);
        }

        Req::DiscoverDevices { awroot } => {
            let devices = discover_devices(awroot.as_deref());
            ctx.emit(Resp::Devices(devices));
        }

        Req::Connect(config) => {
            if let Some(t) = ctx.transport.take() {
                let _ = t.lock().await.close();
            }
            let mut transport = create_transport(&config)?;
            transport.open()?;
            let info = transport.adapter_info();
            ctx.emit(Resp::Connected(info.clone()));
            ctx.transport = Some(Arc::new(AsyncMutex::new(transport)));
        }

        Req::Disconnect => {
            if let Some(t) = ctx.transport.take() {
                let _ = t.lock().await.close();
            }
            ctx.emit(Resp::Disconnected);
        }

        Req::AdapterInfo => {
            let transport = ctx.transport.clone();
            if let Some(t) = transport {
                let info = t.lock().await.adapter_info();
                ctx.emit(Resp::AdapterInfo(Some(info)));
            } else {
                ctx.emit(Resp::AdapterInfo(None));
            }
        }

        Req::ListEcus => {
            let profiles = ctx.db.list_ecu_profiles(None)?;
            ctx.emit(Resp::EcuList(profiles));
        }

        Req::VehicleInfo { opr } => {
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let info = read_vehicle_info(&mut **guard, &ctx.db, opr.as_deref())?;
            drop(guard);
            ctx.emit(Resp::VehicleInfo(info));
        }

        Req::GlobalScan { bus } => {
            let bus_filter = bus.and_then(|s| s.parse::<BusKind>().ok());
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let report = global_scan(&mut **guard, &ctx.db, bus_filter, &cancel, |current, total, ecu| {
                ctx.emit(Resp::ScanProgress {
                    op_id: op_id.clone(),
                    current,
                    total,
                    ecu: ecu.to_string(),
                });
            })?;
            drop(guard);
            ctx.emit(Resp::ScanComplete { op_id, report });
        }

        Req::ReadDtcs { target, dtc_family } => {
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let report = read_dtcs(&mut **guard, &ctx.db, &target, dtc_family.as_deref())?;
            drop(guard);
            ctx.emit(Resp::Dtcs(report));
        }

        Req::ClearDtcs { target, confirmed } => {
            if !confirmed {
                return Err(CoreError::SafetyConfirmationRequired("Clearing DTCs requires confirmed=true / --yes".into()));
            }
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let ok = clear_dtcs(&mut **guard, &target, confirmed)?;
            drop(guard);
            ctx.emit(Resp::DtcsCleared { ok });
        }

        Req::ReadZones { ecu_profile, zones, bus } => {
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let profile = ctx.db.load_ecu_profile(&ecu_profile, None)?;
            let bus_override = bus.and_then(|s| s.parse::<BusKind>().ok());
            let zone_filter = zones.as_ref().map(|v| v.as_slice());
            let zones_vec = read_zones(&mut **guard, &ctx.db, &profile, zone_filter, bus_override, &cancel, |current, total, zone_id| {
                ctx.emit(Resp::ZoneProgress {
                    op_id: op_id.clone(),
                    current,
                    total,
                    zone_id: zone_id.to_string(),
                });
            })?;
            drop(guard);
            ctx.emit(Resp::ZonesRead { op_id, zones: zones_vec });
        }

        Req::WriteZones { ecu_profile, items, key, write_traceability, dry_run, confirmed, bus } => {
            if !dry_run && !confirmed {
                return Err(CoreError::SafetyConfirmationRequired("Writing zones requires confirmed=true / --yes".into()));
            }
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let profile = ctx.db.load_ecu_profile(&ecu_profile, None)?;
            let bus_override = bus.and_then(|s| s.parse::<BusKind>().ok());
            let report = write_zones(&mut **guard, &ctx.db, &profile, &items, key.as_deref(), write_traceability, dry_run, confirmed, bus_override, |current, total, zone_id| {
                ctx.emit(Resp::ZoneProgress {
                    op_id: op_id.clone(),
                    current,
                    total,
                    zone_id: zone_id.to_string(),
                });
            })?;
            drop(guard);
            ctx.emit(Resp::ZonesWritten { op_id, report });
        }

        Req::ReadLiveOnce { param_ids } => {
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let samples = read_live_samples_filtered(&mut **guard, 5000, &param_ids).await?;
            drop(guard);
            ctx.emit(Resp::LiveSamples { op_id, samples });
        }

        Req::StartLiveWatch { param_ids, interval_ms, max_samples } => {
            let transport = ctx.get_transport()?;
            let mut sample_count = 0usize;
            let interval = std::cmp::max(interval_ms, 50);
            loop {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let mut samples = {
                    let mut guard = transport.lock().await;
                    let samples = read_live_samples_filtered(&mut **guard, 5000, &param_ids).await?;
                    drop(guard);
                    samples
                };
                if let Some(max) = max_samples {
                    let remaining = max.saturating_sub(sample_count);
                    if samples.len() > remaining {
                        samples.truncate(remaining);
                    }
                }
                sample_count += samples.len();
                ctx.emit(Resp::LiveSamples { op_id: op_id.clone(), samples: samples.clone() });
                if let Some(max) = max_samples {
                    if sample_count >= max {
                        break;
                    }
                }
                tokio::time::sleep(Duration::from_millis(interval)).await;
            }
            ctx.emit(Resp::LiveDone { op_id, count: sample_count });
        }

        Req::RunActuator { actuator_id, duration_secs, confirmed } => {
            if !confirmed {
                return Err(CoreError::SafetyConfirmationRequired("Running actuator requires confirmed=true / --yes".into()));
            }
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let result = run_actuator(&mut **guard, &actuator_id, duration_secs, confirmed).await?;
            drop(guard);
            ctx.emit(Resp::ActuatorDone(result));
        }

        Req::RunRoutine { routine_id, key, arg_hex, confirmed } => {
            if !confirmed {
                return Err(CoreError::SafetyConfirmationRequired("Running routine requires confirmed=true / --yes".into()));
            }
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let result = run_routine(&mut **guard, &routine_id, key.as_deref(), arg_hex.as_deref(), confirmed).await?;
            drop(guard);
            ctx.emit(Resp::RoutineDone { op_id, result });
        }

        Req::ResetEcu { target, reset_type, ecu_name: _, confirmed } => {
            if !confirmed {
                return Err(CoreError::SafetyConfirmationRequired("ECU reset requires confirmed=true / --yes".into()));
            }
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let timeout_ms = guard.default_timeout();
            let mut session = DiagSession::new(&mut **guard, timeout_ms);
            session.select_ecu(&target)?;
            session.start_keep_alive(target.protocol)?;
            let reset_cmd = match reset_type.as_str() {
                "hard" | "01" => "1101",
                "key" | "02" => "1102",
                _ => "1103",
            };
            let resp = session.exchange(reset_cmd, 0)?;
            let ok = resp.starts_with('5') || resp.starts_with('7');
            let _ = session.stop_keep_alive();
            let _ = session.close_diag_session(target.protocol);
            drop(guard);
            ctx.emit(Resp::EcuResetDone { ok, response: resp });
        }

            Req::ReadEcuIdent { target } => {
                let transport = ctx.get_transport()?;
                let mut guard = transport.lock().await;
                let info = read_ecu_ident(&mut **guard, &ctx.db, &target)?;
                drop(guard);
                ctx.emit(Resp::EcuIdent(info));
            }

            Req::ClearAllDtcs { bus, confirmed } => {
                if !confirmed {
                    return Err(CoreError::SafetyConfirmationRequired("Clearing all DTCs requires confirmed=true / --yes".into()));
                }
                let bus_filter = bus.and_then(|s| s.parse::<BusKind>().ok());
                let transport = ctx.get_transport()?;
                let mut guard = transport.lock().await;
                let report = clear_all_dtcs(&mut **guard, &ctx.db, bus_filter, confirmed, &cancel, |current, total, ecu| {
                    ctx.emit(Resp::ScanProgress {
                        op_id: op_id.clone(),
                        current,
                        total,
                        ecu: ecu.to_string(),
                    });
                })?;
                drop(guard);
                ctx.emit(Resp::AllDtcsCleared { op_id, report });
            }

            Req::ReadDtcSnapshot { target, dtc_code } => {
                let transport = ctx.get_transport()?;
                let mut guard = transport.lock().await;
                let snap = read_dtc_snapshot(&mut **guard, &target, &dtc_code)?;
                drop(guard);
                ctx.emit(Resp::DtcSnapshot(snap));
            }

            Req::ReadBsiFaultLog => {
                let transport = ctx.get_transport()?;
                let mut guard = transport.lock().await;
                let log = read_bsi_fault_log(&mut **guard)?;
                drop(guard);
                ctx.emit(Resp::BsiFaultLog(log));
            }

        Req::InspectFlash { path } => {
            let inspection = inspect_flash_file(&path, &ctx.db).await?;
            ctx.emit(Resp::FlashInspected(inspection));
        }

        Req::FlashEcu { target, path, dry_run, confirmed } => {
            if !dry_run && !confirmed {
                return Err(CoreError::SafetyConfirmationRequired("Flashing an ECU is high-risk; pass --i-know-what-i-am-doing / confirmed=true".into()));
            }
            if dry_run {
                use psadiag_proto::srec::parse_srec_file;
                let content = std::fs::read_to_string(&path)?;
                let records = parse_srec_file(&content)?;
                let data_records: usize = records
                    .iter()
                    .filter(|r| matches!(r.record_type, '1' | '2' | '3'))
                    .map(|r| r.data.chunks(256).count())
                    .sum();
                let s0_data = records
                    .iter()
                    .find(|r| r.record_type == '0')
                    .map(|r| r.data.clone())
                    .unwrap_or_default();
                let zi_written = !s0_data.is_empty();
                let result = crate::model::FlashResult {
                    path: path.clone(),
                    dry_run: true,
                    ok: true,
                    frames_sent: 0,
                    total_frames: data_records,
                    zi_written,
                    elapsed_ms: 0,
                    message: "Dry-run: no frames sent".into(),
                };
                ctx.emit(Resp::FlashDone { op_id, result });
            } else {
                let transport = ctx.get_transport()?;
                let mut guard = transport.lock().await;
                let result = flash_ecu(&mut **guard, &target, &path, dry_run, confirmed).await?;
                drop(guard);
                ctx.emit(Resp::FlashDone { op_id, result });
            }
        }

        Req::RecoverKey { target, start_key, end_key, max_rounds } => {
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let result = find_ecu_access_key(&mut **guard, &target, start_key.unwrap_or(0), end_key.unwrap_or(0xFFFF), max_rounds.unwrap_or(100), &cancel, |round, remaining| {
                ctx.emit(Resp::KeyProgress { op_id: op_id.clone(), round, remaining });
            })?;
            drop(guard);
            ctx.emit(Resp::KeyDone { op_id, result });
        }

        Req::SniffPin { duration_ms } => {
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let result = capture_and_recover_pin(&mut **guard, duration_ms, &cancel, |frame| {
                ctx.emit(Resp::CanFrame { op_id: op_id.clone(), frame: frame.clone() });
            })?;
            drop(guard);
            ctx.emit(Resp::PinDone { op_id, result });
        }

        Req::SniffCan { filter_ids, duration_ms } => {
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let filter_u32: Vec<u16> = filter_ids;
            let summary = sniff_can_bus(&mut **guard, &filter_u32, duration_ms, &cancel, |frame| {
                ctx.emit(Resp::CanFrame { op_id: op_id.clone(), frame: frame.clone() });
            })?;
            drop(guard);
            ctx.emit(Resp::SniffDone { op_id, summary });
        }

        Req::RawCommand { target, command_hex } => {
            let norm_cmd = normalize_raw_hex_for_check(&command_hex);
            if is_destructive_raw_command(&norm_cmd) {
                return Err(CoreError::SafetyConfirmationRequired(
                    format!("Raw command '{}' is a destructive operation; use the specific guarded command (ClearDtcs, WriteZones, RunRoutine, ResetEcu, FlashEcu, RunActuator) with confirmed=true / --yes", command_hex),
                ));
            }
            let transport = ctx.get_transport()?;
            let mut guard = transport.lock().await;
            let result = send_raw_command(&mut **guard, target.as_ref(), &command_hex)?;
            drop(guard);
            ctx.emit(Resp::RawResult(result));
        }

        Req::Cancel { op_id: cancel_op_id } => {
            let cancelled = ctx.cancel_registry.lock().unwrap().get(&cancel_op_id).map(|f| {
                f.store(true, Ordering::Relaxed);
                true
            }).unwrap_or(false);
            let op_id_clone = cancel_op_id.clone();
            ctx.emit(Resp::Cancelled { op_id: op_id_clone.clone() });
            if cancelled {
                ctx.emit(Resp::Error {
                    op_id: Some(op_id_clone),
                    code: 4,
                    message: "Operation cancelled".into(),
                });
            }
        }

        Req::Shutdown => {
            if let Some(t) = ctx.transport.take() {
                let _ = t.lock().await.close();
            }
            ctx.emit(Resp::Log { level: "info".into(), message: "Shutdown requested".into() });
        }
    }
    Ok(())
}

fn normalize_raw_hex_for_check(cmd: &str) -> String {
    let mut s = String::with_capacity(cmd.len());
    for ch in cmd.chars() {
        if ch.is_ascii_hexdigit() {
            s.push(ch.to_ascii_uppercase());
        }
    }
    if s.starts_with("0X") {
        s = s[2..].to_string();
    }
    while s.starts_with('0') && s.len() > 2 {
        s.remove(0);
    }
    s
}