from __future__ import annotations

from contextlib import contextmanager
from pathlib import Path
from typing import Any, Dict, Generator, List, Optional, Union

from .daemon import DaemonClient, daemon_client
from .errors import (
    BinaryNotFoundError,
    EcuError,
    InternalError,
    PsadiagError,
    SafetyConfirmationRequired,
    TransportError,
    UsageError,
)
from .models import (
    ActuatorResult,
    AdapterInfo,
    BsiFaultLogReport,
    DecodedZone,
    DetectedDevice,
    DtcOutput,
    DtcReport,
    DtcSnapshot,
    EcuIdentInfo,
    EcuTarget,
    FlashInspection,
    FlashResult,
    GlobalClearReport,
    GlobalScanReport,
    KeyRecoveryResult,
    LiveSample,
    RawCommandResult,
    RoutineResult,
    TransportConfig,
    VehicleInfo,
    ZoneOutput,
    ZoneWriteReport,
)
from .oneshot import find_binary, run_oneshot, run_doctor_oneshot, build_doctor_report, run_rpc_sequence
from .protocol import RequestBuilder


class Psadiag:
    """
    High-level Python API for PSA diagnostic operations.

    Supports two modes:
    - One-shot: runs `psadiag` binary per command (simpler, no streaming)
    - Daemon: runs `psadiag rpc` for streaming operations (live watch, scan progress, etc.)

    Example:
        >>> with Psadiag(transport="sim") as psa:
        ...     print(psa.doctor())
        ...     print(psa.list_ecus())
        ...     ecu = psa.vehicle_info()
        ...     scan = psa.scan()
    """

    def __init__(
        self,
        binary: Optional[Union[str, Path]] = None,
        transport: str = "sim",
        port: Optional[str] = None,
        baud: int = 115200,
        bus: Optional[str] = None,
        protocol: Optional[str] = None,
        timeout: int = 30,
        use_daemon: bool = False,
        assets_dir: Optional[str] = None,
    ):
        """
        Initialize the Psadiag client.

        Args:
            binary: Explicit path to psadiag binary. If None, auto-discovered.
            transport: Transport backend (sim, vci, serial/arduino, elm327, slcan, websocket)
            port: Serial port (e.g., COM3, /dev/ttyUSB0)
            baud: Baud rate (default 115200)
            bus: Bus to use (DIAG, IS, KLINE, AUTO)
            protocol: Protocol (uds, kwp_is, kwp_hab, psa2000, fiat_kwp)
            timeout: Timeout in seconds (default 30)
            use_daemon: Use RPC daemon mode for streaming operations
            assets_dir: Path to assets directory (required for simulator)
        """
        self.binary = find_binary(str(binary) if binary else None)
        self.transport = transport
        self.port = port
        self.baud = baud
        self.bus = bus
        self.protocol = protocol
        self.timeout = timeout
        self.use_daemon = use_daemon
        self.assets_dir = assets_dir
        self._daemon: Optional[DaemonClient] = None
        self._connected = False

    def _get_daemon(self) -> DaemonClient:
        if self._daemon is None:
            self._daemon = DaemonClient(
                binary=self.binary,
                transport=self.transport,
                port=self.port,
                baud=self.baud,
                bus=self.bus,
                protocol=self.protocol,
                timeout=self.timeout,
                assets_dir=self.assets_dir,
            )
            self._daemon.start()
        return self._daemon

    def _ensure_connected(self) -> None:
        """Ensure the transport is open (daemon mode only)."""
        if not self.use_daemon or self._connected:
            return
        self._get_daemon().ensure_connected()
        self._connected = True

    def close(self) -> None:
        """Close daemon connection if open."""
        if self._daemon:
            self._daemon.stop()
            self._daemon = None
        self._connected = False

    def __enter__(self) -> Psadiag:
        if self.use_daemon:
            self._get_daemon()
        return self

    def __exit__(self, exc_type, exc_val, exc_tb) -> None:
        self.close()

    # --- Connection & Discovery ---

    def doctor(self) -> Dict[str, Any]:
        """Check environment, adapters, and simulator."""
        if self.use_daemon:
            daemon = self._get_daemon()
            devices = daemon.discover_devices()
            has_usable = any(getattr(d, "available", True) for d in devices)
            return build_doctor_report(devices, exit_code=0 if has_usable else 3)
        return run_doctor_oneshot(
            self.binary, transport=self.transport, port=self.port,
            baud=self.baud, bus=self.bus, protocol=self.protocol,
            timeout=self.timeout, assets_dir=self.assets_dir,
        )

    def discover_devices(self) -> List[DetectedDevice]:
        """List detected devices."""
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.discover_devices()
        result = run_oneshot(
            self.binary, "devices", transport=self.transport, port=self.port,
            baud=self.baud, bus=self.bus, protocol=self.protocol,
            timeout=self.timeout,
        )
        return [DetectedDevice.from_dict(d) if isinstance(d, dict) else d for d in (result or [])]

    def connect(self) -> AdapterInfo:
        """Connect to vehicle/adapter."""
        config = TransportConfig(
            kind=self.transport,
            port=self.port,
            baud=self.baud,
        )
        if self.use_daemon:
            daemon = self._get_daemon()
            result = daemon.connect(config)
            self._connected = True
            return result
        # One-shot connect is fire-and-forget; real connection happens per-command
        run_oneshot(
            self.binary, "connect", transport=self.transport, port=self.port,
            baud=self.baud, bus=self.bus, protocol=self.protocol,
            timeout=self.timeout,
        )
        self._connected = True
        return AdapterInfo(name="", kind=self.transport, connected=True, configured=True)

    def disconnect(self) -> None:
        """Disconnect from vehicle/adapter."""
        if self.use_daemon:
            daemon = self._get_daemon()
            daemon.disconnect()
        # One-shot mode: no persistent connection to disconnect
        self._connected = False

    def adapter_info(self) -> AdapterInfo:
        """Get adapter information."""
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.adapter_info()
        return run_oneshot(
            self.binary, "adapter-info", transport=self.transport, port=self.port,
            baud=self.baud, bus=self.bus, protocol=self.protocol,
            timeout=self.timeout,
        )

    def ping(self) -> None:
        """Send a ping request (daemon mode only)."""
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.ping()
        raise NotImplementedError("ping requires use_daemon=True")

    # --- ECU & Vehicle Info ---

    def list_ecus(self) -> List[str]:
        """List available ECU profiles."""
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.list_ecus()
        result = run_oneshot(
            self.binary, "ecu", "list", transport=self.transport, port=self.port,
            baud=self.baud, bus=self.bus, protocol=self.protocol,
            timeout=self.timeout,
        )
        names = []
        for entry in result or []:
            if isinstance(entry, dict):
                names.append(entry.get("name", ""))
            else:
                names.append(str(entry))
        return names

    def vehicle_info(self, opr: Optional[str] = None) -> VehicleInfo:
        """Get vehicle information (VIN, mileage, etc.)."""
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.vehicle_info(opr)
        return run_oneshot(
            self.binary, "vehicle", extra_args=["--opr", opr] if opr else None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )

    # --- Scanning ---

    def scan(self, bus: Optional[str] = None) -> Union[GlobalScanReport, Generator[Any, None, GlobalScanReport]]:
        """
        Global DTC scan across all ECUs.

        In daemon mode, returns a generator yielding scan_progress events
        and finally the GlobalScanReport.
        """
        scan_bus = bus or self.bus
        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.global_scan(scan_bus)
        result = run_oneshot(
            self.binary, "scan", extra_args=["--bus", scan_bus] if scan_bus else None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return GlobalScanReport.from_dict(result)

    # --- DTC Operations ---

    def read_dtcs(self, target: Union[EcuTarget, str], family: Optional[str] = None) -> DtcReport:
        """
        Read DTCs from ECU.

        Args:
            target: EcuTarget or ECU profile name (string)
            family: Optional DTC family override

        Both daemon and one-shot modes return the full `DtcReport`. In one-shot
        mode the RPC path (Connect + ReadDtcs) is used to obtain the complete
        report including raw_hex, failure_type and status_flags.
        """
        # Resolve the target to an EcuTarget for the RPC request
        if isinstance(target, EcuTarget):
            ecu_target = target
        else:
            # Need the profile's tx_id/rx_id/protocol/dtc_lookup for the RPC target.
            info = run_oneshot(
                self.binary, "ecu", "info", extra_args=[target],
                transport=self.transport, port=self.port, baud=self.baud,
                bus=self.bus, protocol=self.protocol, timeout=self.timeout,
                assets_dir=self.assets_dir,
            )
            if not info:
                raise EcuError(f"ECU profile not found: {target}")
            ecu_target = EcuTarget(
                tx_id=info.get("tx_id", "7E0"),
                rx_id=info.get("rx_id", "7E8"),
                protocol=info.get("protocol", "uds"),
                bus=self.bus or "DIAG",
                lin_id=info.get("lin_id"),
            )

        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.read_dtcs(ecu_target, family)

        # One-shot: use the RPC sequence (Connect + ReadDtcs)
        connect_req = RequestBuilder.connect(TransportConfig(
            kind=self.transport,
            port=self.port,
            baud=self.baud,
            assets_dir=self.assets_dir,
            timeout_ms=self.timeout * 1000,
        ))
        read_req = RequestBuilder.read_dtcs(ecu_target, family)
        responses = run_rpc_sequence(
            self.binary, [connect_req, read_req],
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
            assets_dir=self.assets_dir,
        )
        return responses[read_req.id]

    def clear_dtcs(self, target: Union[EcuTarget, str], confirmed: bool = False) -> bool:
        """
        Clear DTCs from ECU.

        SAFETY: Requires confirmed=True. Without it, raises SafetyConfirmationRequired.
        """
        if not confirmed:
            raise SafetyConfirmationRequired("Clearing DTCs requires confirmed=True")

        if isinstance(target, EcuTarget):
            ecu_target = target
        else:
            info = run_oneshot(
                self.binary, "ecu", "info", extra_args=[target],
                transport=self.transport, port=self.port, baud=self.baud,
                bus=self.bus, protocol=self.protocol, timeout=self.timeout,
                assets_dir=self.assets_dir,
            )
            if not info:
                raise EcuError(f"ECU profile not found: {target}")
            ecu_target = EcuTarget(
                tx_id=info.get("tx_id", "7E0"),
                rx_id=info.get("rx_id", "7E8"),
                protocol=info.get("protocol", "uds"),
                bus=self.bus or "DIAG",
                lin_id=info.get("lin_id"),
            )

        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.clear_dtcs(ecu_target, confirmed=True)

        # One-shot: if target is a string profile, use the CLI (text output).
        # If target is an EcuTarget, use the RPC sequence for parity.
        if isinstance(target, str):
            extra = ["--ecu", target, "--yes"]
            run_oneshot(
                self.binary, "dtc", "clear", extra_args=extra,
                transport=self.transport, port=self.port, baud=self.baud,
                bus=self.bus, protocol=self.protocol, timeout=self.timeout,
                output_json=False,
            )
            return True
        else:
            # EcuTarget: use RPC sequence (Connect + ClearDtcs)
            connect_req = RequestBuilder.connect(TransportConfig(
                kind=self.transport,
                port=self.port,
                baud=self.baud,
                assets_dir=self.assets_dir,
                timeout_ms=self.timeout * 1000,
            ))
            clear_req = RequestBuilder.clear_dtcs(ecu_target, confirmed=True)
            responses = run_rpc_sequence(
                self.binary, [connect_req, clear_req],
                transport=self.transport, port=self.port, baud=self.baud,
                bus=self.bus, protocol=self.protocol, timeout=self.timeout,
                assets_dir=self.assets_dir,
            )
            return responses[clear_req.id]

    # --- Zone Operations ---

    def read_zones(
        self,
        profile: str,
        zones: Optional[List[str]] = None,
        bus: Optional[str] = None,
    ) -> List[DecodedZone]:
        """Read zones from ECU.

        Daemon mode returns full `DecodedZone` objects. One-shot mode returns
        the flattened rows the CLI prints (Rust `ZoneOutput`).
        """
        scan_bus = bus or self.bus
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.read_zones(profile, zones, scan_bus)
        extra = ["--ecu", profile]
        if zones:
            for z in zones:
                extra.extend(["--zone", z])
        if scan_bus:
            extra.extend(["--bus", scan_bus])
        if zones is not None and not zones:
            extra.append("--all")
        result = run_oneshot(
            self.binary, "zones", "read", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        if isinstance(result, dict):
            result = result.get("zones", [])
        return [ZoneOutput.from_dict(z) for z in (result or [])]

    def write_zones(
        self,
        profile: str,
        items: List[tuple],
        key: Optional[str] = None,
        write_traceability: bool = True,
        dry_run: bool = False,
        confirmed: bool = False,
    ) -> ZoneWriteReport:
        """
        Write zones to ECU.

        SAFETY: Requires confirmed=True. Without it, raises SafetyConfirmationRequired.
        """
        if not confirmed:
            raise SafetyConfirmationRequired("Writing zones requires confirmed=True")
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.write_zones(
                profile, items, key, write_traceability, dry_run, confirmed
            )
        extra = ["--ecu", profile]
        for zone_id, value in items:
            extra.extend(["--set", f"{zone_id}={value}"])
        if key:
            extra.extend(["--key", key])
        if not write_traceability:
            extra.append("--no-traceability")
        if dry_run:
            extra.append("--dry-run")
        if confirmed:
            extra.append("--yes")
        result = run_oneshot(
            self.binary, "zones", "write", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return ZoneWriteReport.from_dict(result)

    # --- Live Parameters ---

    def read_live_once(self, param_ids: List[str]) -> List[LiveSample]:
        """Read live parameters once."""
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.read_live_once(param_ids)
        extra = ["--ecu", "", "--param", ",".join(param_ids)]
        result = run_oneshot(
            self.binary, "live", "once", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return [LiveSample.from_dict(s) for s in result]

    def live_watch(
        self,
        param_ids: List[str],
        interval_ms: int = 250,
        max_samples: Optional[int] = None,
    ) -> Generator[LiveSample, None, None]:
        """
        Start live parameter watch (streaming).

        Yields LiveSample objects. Only available in daemon mode.
        In one-shot mode, raises NotImplementedError.
        """
        if not self.use_daemon:
            raise NotImplementedError("live_watch requires use_daemon=True")
        self._ensure_connected()
        daemon = self._get_daemon()
        for item in daemon.live_watch(param_ids, interval_ms, max_samples):
            if isinstance(item, list):
                for sample in item:
                    yield sample
            else:
                yield item

    # --- Actuator & Routine ---

    def run_actuator(
        self,
        actuator_id: str,
        duration_secs: Optional[int] = None,
        confirmed: bool = False,
    ) -> ActuatorResult:
        """
        Run an actuator test.

        SAFETY: Requires confirmed=True. Without it, raises SafetyConfirmationRequired.
        """
        if not confirmed:
            raise SafetyConfirmationRequired("Actuator test requires confirmed=True")
        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.run_actuator(actuator_id, duration_secs, confirmed=True)
        extra = ["--id", actuator_id, "--yes"]
        if duration_secs:
            extra.extend(["--duration", str(duration_secs)])
        result = run_oneshot(
            self.binary, "actuator", "run", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return ActuatorResult.from_dict(result)

    def run_routine(
        self,
        routine_id: str,
        key: Optional[str] = None,
        arg_hex: Optional[str] = None,
        confirmed: bool = False,
    ) -> RoutineResult:
        """
        Run a service routine.

        SAFETY: Requires confirmed=True. Without it, raises SafetyConfirmationRequired.
        """
        if not confirmed:
            raise SafetyConfirmationRequired("Routine execution requires confirmed=True")
        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.run_routine(routine_id, key, arg_hex, confirmed=True)
        extra = ["--id", routine_id, "--yes"]
        if key:
            extra.extend(["--key", key])
        if arg_hex:
            extra.extend(["--arg", arg_hex])
        result = run_oneshot(
            self.binary, "routine", "run", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return RoutineResult.from_dict(result)

    # --- ECU Reset ---

    def reset_ecu(
        self,
        target: Union[EcuTarget, str],
        reset_type: str = "soft",
        ecu_name: Optional[str] = None,
        confirmed: bool = False,
    ) -> bool:
        """
        Reset ECU.

        SAFETY: Requires confirmed=True. Without it, raises SafetyConfirmationRequired.
        """
        if not confirmed:
            raise SafetyConfirmationRequired("ECU reset requires confirmed=True")
        ecu_target = target if isinstance(target, EcuTarget) else self._profile_to_target(target)
        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.reset_ecu(ecu_target, reset_type, ecu_name, confirmed=True)
        extra = ["--ecu", target if isinstance(target, str) else ecu_name or "", "--type", reset_type, "--yes"]
        result = run_oneshot(
            self.binary, "reset", "ecu", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return result.get("ok", False) if isinstance(result, dict) else bool(result)

    # --- ECU Identification, Global Clear, Freeze Frame, BSI Log ---

    def read_ecu_ident(self, target: Union[EcuTarget, str]) -> EcuIdentInfo:
        """
        Read ECU identification data (VIN, part number, supplier, traceability).

        Args:
            target: EcuTarget or ECU profile name (string)
        """
        ecu_target = target if isinstance(target, EcuTarget) else self._profile_to_target(target)
        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.read_ecu_ident(ecu_target)
        extra = ["--ecu", target if isinstance(target, str) else ""]
        if isinstance(target, EcuTarget):
            extra.extend(["--tx", target.tx_id, "--rx", target.rx_id])
        result = run_oneshot(
            self.binary, "ecu", "ident", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return EcuIdentInfo.from_dict(result)

    def clear_all_dtcs(
        self,
        bus: Optional[str] = None,
        confirmed: bool = False,
    ) -> GlobalClearReport:
        """
        Clear DTCs on every ECU in the database.

        SAFETY: Requires confirmed=True. Without it, raises SafetyConfirmationRequired.
        """
        if not confirmed:
            raise SafetyConfirmationRequired("Clearing all DTCs requires confirmed=True")
        scan_bus = bus or self.bus
        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.clear_all_dtcs(scan_bus, confirmed=True)
        extra = ["--yes"]
        if scan_bus:
            extra.extend(["--bus", scan_bus])
        result = run_oneshot(
            self.binary, "dtc", "clear-all", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return GlobalClearReport.from_dict(result)

    def read_dtc_snapshot(
        self,
        target: Union[EcuTarget, str],
        dtc_code: str,
    ) -> DtcSnapshot:
        """
        Read the freeze frame / snapshot for one DTC.

        Args:
            target: EcuTarget or ECU profile name (string)
            dtc_code: DTC code (e.g. P0100, B1003, 900300)
        """
        ecu_target = target if isinstance(target, EcuTarget) else self._profile_to_target(target)
        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.read_dtc_snapshot(ecu_target, dtc_code)
        extra = ["--ecu", target if isinstance(target, str) else "", "--code", dtc_code]
        if isinstance(target, EcuTarget):
            extra.extend(["--tx", target.tx_id, "--rx", target.rx_id])
        result = run_oneshot(
            self.binary, "dtc", "freeze-frame", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return DtcSnapshot.from_dict(result)

    def read_bsi_fault_log(self) -> BsiFaultLogReport:
        """Read the BSI fault log."""
        if self.use_daemon:
            self._ensure_connected()
            daemon = self._get_daemon()
            return daemon.read_bsi_fault_log()
        result = run_oneshot(
            self.binary, "dtc", "bsi-log",
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return BsiFaultLogReport.from_dict(result)

    # --- Flash Operations ---

    def inspect_flash(self, path: str) -> FlashInspection:
        """Inspect a flash file."""
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.inspect_flash(path)
        result = run_oneshot(
            self.binary, "flash", "inspect", extra_args=["--file", path],
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return FlashInspection.from_dict(result)

    def flash_ecu(
        self,
        target: Union[EcuTarget, str],
        path: str,
        dry_run: bool = False,
        confirmed: bool = False,
        i_know_what_i_am_doing: bool = False,
    ) -> FlashResult:
        """
        Flash ECU with a firmware file.

        SAFETY: Requires BOTH confirmed=True AND i_know_what_i_am_doing=True.
        Without them, raises SafetyConfirmationRequired.
        """
        if not confirmed:
            raise SafetyConfirmationRequired("Flashing ECU requires confirmed=True")
        if not i_know_what_i_am_doing:
            raise SafetyConfirmationRequired("Flashing ECU requires i_know_what_i_am_doing=True")
        ecu_target = target if isinstance(target, EcuTarget) else self._profile_to_target(target)
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.flash_ecu(ecu_target, path, dry_run, confirmed=True)
        extra = ["--ecu", target if isinstance(target, str) else ecu_target.tx_id, "--file", path]
        if dry_run:
            extra.append("--dry-run")
        if confirmed:
            extra.append("--yes")
        if i_know_what_i_am_doing:
            extra.append("--i-know-what-i-am-doing")
        result = run_oneshot(
            self.binary, "flash", "write", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout * 10,  # Flash takes longer
        )
        return FlashResult.from_dict(result)

    # --- Key Recovery ---

    def recover_key(
        self,
        target: Union[EcuTarget, str],
        start_key: Optional[int] = None,
        end_key: Optional[int] = None,
        max_rounds: Optional[int] = None,
    ) -> KeyRecoveryResult:
        """Recover security key by bruteforce."""
        ecu_target = target if isinstance(target, EcuTarget) else self._profile_to_target(target)
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.recover_key(ecu_target, start_key, end_key, max_rounds)
        extra = ["--ecu", target if isinstance(target, str) else ""]
        if start_key is not None:
            extra.extend(["--start", hex(start_key)])
        if end_key is not None:
            extra.extend(["--end", hex(end_key)])
        result = run_oneshot(
            self.binary, "key", "recover", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout * 10,
        )
        return KeyRecoveryResult.from_dict(result)

    # --- Raw Commands ---

    def raw_command(self, command_hex: str, target: Optional[EcuTarget] = None) -> RawCommandResult:
        """Send raw hex command to ECU."""
        if self.use_daemon:
            daemon = self._get_daemon()
            return daemon.raw_command(command_hex, target)
        extra = ["--command", command_hex]
        if target:
            extra.extend(["--tx", target.tx_id, "--rx", target.rx_id])
        result = run_oneshot(
            self.binary, "raw", extra_args=extra or None,
            transport=self.transport, port=self.port, baud=self.baud,
            bus=self.bus, protocol=self.protocol, timeout=self.timeout,
        )
        return RawCommandResult.from_dict(result)

    # --- Cancellation ---

    def cancel(self, op_id: str) -> None:
        """Cancel an in-progress operation (daemon mode only)."""
        if self.use_daemon and self._daemon:
            self._daemon.cancel(op_id)
        else:
            raise NotImplementedError("cancel requires use_daemon=True")

    # --- Helpers ---

    def _profile_to_target(self, profile: str) -> EcuTarget:
        """Convert ECU profile name to EcuTarget (placeholder - would need DB lookup)."""
        # This is a stub - real implementation would look up the profile in the database
        return EcuTarget(
            tx_id="7E0",
            rx_id="7E8",
            protocol=self.protocol or "uds",
            bus=self.bus or "DIAG",
        )


@contextmanager
def create_client(*args, **kwargs) -> Generator[Psadiag, None, None]:
    """Context manager for Psadiag client."""
    client = Psadiag(*args, **kwargs)
    try:
        yield client
    finally:
        client.close()