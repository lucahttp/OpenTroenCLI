pub mod doctor;
pub mod devices;
pub mod connect;
pub mod ecu;
pub mod scan;
pub mod dtc;
pub mod zones;
pub mod live;
pub mod routine;
pub mod actuator;
pub mod reset;
pub mod flash;
pub mod key;
pub mod raw;
pub mod vehicle;
pub mod pin;
pub mod sniff;
pub mod vin;
pub mod report;
pub mod lexia;
pub mod sb;
pub mod actia_probe;

use crate::cli::{Cli, Commands};
use crate::rpc::RpcDaemon;
use crate::repl::Repl;
use psadiag_core::{BackendHandle, Req, Resp};
use anyhow::{Context, Result};
use psadiag_db::DiagnosticDb;
use psadiag_i18n::Locale;
use psadiag_transport::{BusKind, ProtocolKind, TransportConfig, TransportKind, set_usb_trace};

pub struct AppContext {
    pub cli: Cli,
    pub db: DiagnosticDb,
    pub backend: BackendHandle,
    pub connected: bool,
}

impl AppContext {
    pub fn new(cli: Cli) -> Result<Self> {
        // Honour `--assets-dir` / `PSADIAG_DB` instead of relying on the CWD.
        let assets = cli.assets_dir.as_deref().map(std::path::Path::new);
        // `BackendContext` resolves the asset directory through `AssetLocator`,
        // which also honours `PSADIAG_DB`. Export it so the backend resolves the
        // same directory as the CLI instead of failing with `AssetDirNotFound`.
        if let Some(dir) = assets {
            // SAFETY: single-threaded CLI start-up, before any worker thread
            // reads the environment.
            unsafe { std::env::set_var("PSADIAG_DB", dir) };
        }
        let db = DiagnosticDb::load_from_assets(assets).context("Failed to load diagnostic database")?;
        let backend = BackendHandle::new(None).context("Failed to create backend")?;
        Ok(Self {
            cli,
            db,
            backend,
            connected: false,
        })
    }

    pub fn i18n(&self) -> &crate::I18n {
        crate::i18n()
    }

    pub fn locale(&self) -> Locale {
        self.cli.lang.into()
    }

    pub fn output_format(&self) -> crate::cli::OutputFormat {
        self.cli.output
    }

    pub fn verbose(&self) -> bool {
        self.cli.verbose
    }

    pub fn timeout_ms(&self) -> u64 {
        self.cli.timeout * 1000
    }

    pub fn dry_run(&self) -> bool {
        self.cli.dry_run
    }

    pub fn confirmed(&self) -> bool {
        self.cli.yes
    }

    pub async fn ensure_connected(&mut self) -> Result<()> {
        if !self.connected {
            let kind = self.cli.transport.unwrap_or(TransportKind::Sim);
            let config = TransportConfig {
                kind,
                port: self.cli.port.clone(),
                baud: self.cli.baud,
                url: self.cli.url.clone(),
                awroot: self.cli.awroot.clone(),
                vci_dll: self.cli.vci_dll.clone(),
                vci_bridge_bin: self.cli.vci_bridge.clone(),
                assets_dir: self.cli.assets_dir.clone(),
                isotp_mode: None,
                timeout_ms: self.timeout_ms(),
            };
            let resp = self.submit_and_wait(Req::Connect(config)).await?;
            match resp {
                Resp::Connected(_) => {
                    self.connected = true;
                    Ok(())
                }
                Resp::Error { message, .. } => Err(anyhow::anyhow!(message)),
                _ => Err(anyhow::anyhow!("Unexpected response from Connect")),
            }
        } else {
            Ok(())
        }
    }

    pub async fn submit_and_wait(&self, req: Req) -> Result<Resp> {
        let expect_single_live = matches!(&req, Req::ReadLiveOnce { .. });
        let op_id = self.backend.submit(req)?;
        let event_rx = self.backend.events();

        while let Ok(resp) = event_rx.recv() {
            match &resp {
                Resp::ScanProgress { op_id: pid, .. }
                | Resp::ScanComplete { op_id: pid, .. }
                | Resp::ZoneProgress { op_id: pid, .. }
                | Resp::ZonesRead { op_id: pid, .. }
                | Resp::ZonesWritten { op_id: pid, .. }
                | Resp::LiveSamples { op_id: pid, .. }
                | Resp::LiveDone { op_id: pid, .. }
                | Resp::RoutineStep { op_id: pid, .. }
                | Resp::RoutineDone { op_id: pid, .. }
                | Resp::FlashProgress { op_id: pid, .. }
                | Resp::FlashDone { op_id: pid, .. }
                | Resp::KeyProgress { op_id: pid, .. }
                | Resp::KeyDone { op_id: pid, .. }
                | Resp::CanFrame { op_id: pid, .. }
                | Resp::PinDone { op_id: pid, .. }
                | Resp::SniffDone { op_id: pid, .. }
                | Resp::Cancelled { op_id: pid }
                | Resp::AllDtcsCleared { op_id: pid, .. } => {
                    if pid == &op_id {
                        if resp.is_final() || (expect_single_live && matches!(&resp, Resp::LiveSamples { .. })) {
                            return Ok(resp);
                        }
                    }
                }
                Resp::Error { op_id: Some(pid), .. } => {
                    if pid == &op_id {
                        return Ok(resp);
                    }
                }
                Resp::Log { .. } => {
                    continue;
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
                | Resp::Error { op_id: None, .. } => {
                    return Ok(resp);
                }
            }
        }
        Err(anyhow::anyhow!("Backend channel closed unexpectedly"))
    }
}

pub async fn run(cli: Cli) -> Result<i32> {
    let locale: Locale = cli.lang.into();
    crate::init_i18n(locale);

    set_usb_trace(cli.usb_trace);

    let mut ctx = AppContext::new(cli)?;

    let command = ctx.cli.command.clone();
    match command {
        Commands::Doctor => doctor::run(&mut ctx).await,
        Commands::Devices { json } => devices::run(&mut ctx, json).await,
        Commands::ActiaProbe { trace } => actia_probe::run(&mut ctx, trace).await,
        Commands::Connect => connect::run(&mut ctx).await,
        Commands::Ecu(cmd) => ecu::run(&mut ctx, cmd).await,
        Commands::Scan => scan::run(&mut ctx).await,
        Commands::Vehicle { opr } => vehicle::run(&mut ctx, opr).await,
        Commands::Vin { vin, opr } => vin::run(&mut ctx, &vin, opr).await,
        Commands::Dtc(cmd) => dtc::run(&mut ctx, cmd).await,
        Commands::Zones(cmd) => zones::run(&mut ctx, cmd).await,
        Commands::Live(cmd) => live::run(&mut ctx, cmd).await,
        Commands::Routine(cmd) => routine::run(&mut ctx, cmd).await,
        Commands::Actuator(cmd) => actuator::run(&mut ctx, cmd).await,
        Commands::Reset(cmd) => reset::run(&mut ctx, cmd).await,
        Commands::Flash(cmd) => flash::run(&mut ctx, cmd).await,
        Commands::Key(cmd) => key::run(&mut ctx, cmd).await,
        Commands::Pin(cmd) => pin::run(&mut ctx, cmd).await,
        Commands::Sniff { filter, duration_ms } => sniff::run(&mut ctx, filter, duration_ms).await,
        Commands::Raw { ecu, command } => raw::run(&mut ctx, &ecu, &command).await,
        Commands::Rpc { pretty } => {
            let mut daemon = RpcDaemon::new(pretty)?;
            daemon.run().await
        }
        Commands::Repl => {
            let mut repl = Repl::new(ctx.db, ctx.backend.clone());
            repl.run().await
        }
        Commands::Report { opr, out } => report::run(&mut ctx, opr, out).await,
        Commands::Lexia(cmd) => lexia::run(&mut ctx, cmd).await,
        Commands::Sb(cmd) => sb::run(&mut ctx, cmd).await,
    }
}

pub fn build_ecu_target(
    profile: &psadiag_db::EcuProfile,
    bus: Option<BusKind>,
    protocol: Option<ProtocolKind>,
) -> Result<psadiag_transport::EcuTarget> {
    let proto = protocol.unwrap_or_else(|| {
        profile.protocol.parse().unwrap_or(ProtocolKind::Uds)
    });
    let bus = bus.unwrap_or(BusKind::Diag);

    Ok(psadiag_transport::EcuTarget {
        tx_id: profile.tx_id.clone(),
        rx_id: profile.rx_id.clone(),
        protocol: proto,
        bus,
        lin_id: profile.lin_id.clone(),
        target: None,
        dialog_type: None,
    })
}

pub fn exit_code_from_error(code: i32) -> Result<i32> {
    match code {
        3 => Ok(3),
        4 => Ok(4),
        5 => Ok(5),
        _ => Ok(1),
    }
}

trait RespExt {
    fn is_final(&self) -> bool;
}

impl RespExt for Resp {
    fn is_final(&self) -> bool {
        matches!(
            self,
            Resp::ScanComplete { .. }
                | Resp::ZonesRead { .. }
                | Resp::ZonesWritten { .. }
                | Resp::LiveDone { .. }
                | Resp::RoutineDone { .. }
                | Resp::FlashDone { .. }
                | Resp::KeyDone { .. }
                | Resp::PinDone { .. }
                | Resp::SniffDone { .. }
                | Resp::Cancelled { .. }
                | Resp::Error { .. }
                | Resp::AllDtcsCleared { .. }
                | Resp::EcuIdent(_)
                | Resp::DtcSnapshot(_)
                | Resp::BsiFaultLog(_)
        )
    }
}