from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path
from typing import Any, Dict, List, Optional

from .client import Psadiag
from .errors import (
    BinaryNotFoundError,
    PsadiagError,
    SafetyConfirmationRequired,
    exception_from_exit_code,
)
from .oneshot import find_binary, run_oneshot


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="psadiag-py",
        description="Python API for PSA (Citroen/Peugeot) Lexia3/PP2000/Diagbox diagnostic stack",
    )
    parser.add_argument(
        "--binary",
        help="Path to psadiag binary (auto-discovered if not set)",
    )
    parser.add_argument(
        "--transport",
        choices=["sim", "vci", "serial", "arduino", "elm327", "slcan", "websocket"],
        default="sim",
        help="Transport backend",
    )
    parser.add_argument("--port", help="Serial port (e.g., COM3)")
    parser.add_argument("--baud", type=int, default=115200, help="Baud rate")
    parser.add_argument("--bus", choices=["DIAG", "IS", "KLINE", "AUTO"], help="Bus to use")
    parser.add_argument("--protocol", choices=["uds", "kwp_is", "kwp_hab", "psa2000", "fiat_kwp"], help="Protocol")
    parser.add_argument("--timeout", type=int, default=30, help="Timeout in seconds")
    parser.add_argument("--daemon", action="store_true", help="Use RPC daemon mode")
    parser.add_argument("-v", "--verbose", action="store_true", help="Verbose output")

    subparsers = parser.add_subparsers(dest="command", required=True)

    # doctor
    subparsers.add_parser("doctor", help="Check environment and adapters")

    # devices
    devices_p = subparsers.add_parser("devices", help="List detected devices")
    devices_p.add_argument("--awroot", help="AWRoot path for VCI")

    # connect
    connect_p = subparsers.add_parser("connect", help="Connect to vehicle/adapter")
    connect_p.add_argument("--awroot", help="AWRoot path for VCI")
    connect_p.add_argument("--vci-dll", help="VCI DLL path")
    connect_p.add_argument("--vci-bridge", help="VCI bridge binary")
    connect_p.add_argument("--assets-dir", help="Assets directory")

    # ecu list
    ecu_p = subparsers.add_parser("ecu", help="ECU management")
    ecu_sub = ecu_p.add_subparsers(dest="ecu_command", required=True)
    ecu_sub.add_parser("list", help="List available ECU profiles")
    ecu_ident = ecu_sub.add_parser("ident", help="Read ECU identification")
    ecu_ident.add_argument("--ecu", required=True, help="ECU profile name")

    # scan
    scan_p = subparsers.add_parser("scan", help="Global DTC scan")
    scan_p.add_argument("--bus", choices=["DIAG", "IS", "KLINE", "AUTO"], help="Bus to scan")

    # dtc
    dtc_p = subparsers.add_parser("dtc", help="DTC operations")
    dtc_sub = dtc_p.add_subparsers(dest="dtc_command", required=True)
    dtc_read = dtc_sub.add_parser("read", help="Read DTCs")
    dtc_read.add_argument("--ecu", required=True, help="ECU profile name")
    dtc_read.add_argument("--family", help="DTC family override")
    dtc_clear = dtc_sub.add_parser("clear", help="Clear DTCs")
    dtc_clear.add_argument("--ecu", required=True, help="ECU profile name")
    dtc_clear.add_argument("--yes", action="store_true", required=True, help="Confirm clearing DTCs")
    dtc_clear_all = dtc_sub.add_parser("clear-all", help="Clear DTCs on all ECUs")
    dtc_clear_all.add_argument("--bus", choices=["DIAG", "IS", "KLINE", "AUTO"], default=argparse.SUPPRESS, help="Bus to use")
    dtc_clear_all.add_argument("--yes", action="store_true", required=True, help="Confirm clearing DTCs")
    dtc_ff = dtc_sub.add_parser("freeze-frame", help="Read freeze frame for a DTC")
    dtc_ff.add_argument("--ecu", required=True, help="ECU profile name")
    dtc_ff.add_argument("--code", required=True, help="DTC code (e.g. P0100 or 900300)")
    dtc_sub.add_parser("bsi-log", help="Read BSI fault log")

    # zones
    zones_p = subparsers.add_parser("zones", help="Zone operations")
    zones_sub = zones_p.add_subparsers(dest="zones_command", required=True)
    zones_read = zones_sub.add_parser("read", help="Read zones")
    zones_read.add_argument("--ecu", required=True, help="ECU profile name")
    zones_read.add_argument("--zone", action="append", help="Specific zone ID to read")
    zones_read.add_argument("--all", action="store_true", help="Read all zones")
    zones_read.add_argument("--bus", choices=["DIAG", "IS", "KLINE", "AUTO"], default=argparse.SUPPRESS, help="Bus to use")
    zones_write = zones_sub.add_parser("write", help="Write zones")
    zones_write.add_argument("--ecu", required=True, help="ECU profile name")
    zones_write.add_argument("--set", action="append", nargs=2, metavar=("ZID", "VALUE"), help="Zone value to set")
    zones_write.add_argument("--key", help="Security key (hex)")
    zones_write.add_argument("--no-traceability", action="store_true", help="Don't write traceability data")
    zones_write.add_argument("--dry-run", action="store_true", help="Dry run mode")
    zones_write.add_argument("--yes", action="store_true", required=True, help="Confirm write operation")
    zones_write.add_argument("--bus", choices=["DIAG", "IS", "KLINE", "AUTO"], default=argparse.SUPPRESS, help="Bus to use")

    # live
    live_p = subparsers.add_parser("live", help="Live parameter monitoring")
    live_sub = live_p.add_subparsers(dest="live_command", required=True)
    live_once = live_sub.add_parser("once", help="Read live parameters once")
    live_once.add_argument("--ecu", required=True, help="ECU profile name")
    live_once.add_argument("--param", required=True, help="Parameter IDs (comma-separated)")
    live_watch = live_sub.add_parser("watch", help="Start live parameter watch")
    live_watch.add_argument("--ecu", required=True, help="ECU profile name")
    live_watch.add_argument("--param", required=True, help="Parameter IDs (comma-separated)")
    live_watch.add_argument("--interval", type=int, default=250, help="Polling interval (ms)")
    live_watch.add_argument("--count", type=int, help="Maximum samples")

    # routine
    routine_p = subparsers.add_parser("routine", help="Run a service routine")
    routine_sub = routine_p.add_subparsers(dest="routine_command", required=True)
    routine_run = routine_sub.add_parser("run", help="Run a routine")
    routine_run.add_argument("--id", required=True, help="Routine ID")
    routine_run.add_argument("--key", help="Security key (hex)")
    routine_run.add_argument("--arg", dest="arg_hex", help="Routine argument override (hex)")
    routine_run.add_argument("--yes", action="store_true", required=True, help="Confirm routine execution")

    # actuator
    actuator_p = subparsers.add_parser("actuator", help="Run an actuator test")
    actuator_sub = actuator_p.add_subparsers(dest="actuator_command", required=True)
    actuator_run = actuator_sub.add_parser("run", help="Run actuator test")
    actuator_run.add_argument("--id", required=True, help="Actuator ID")
    actuator_run.add_argument("--duration", type=int, help="Duration in seconds")
    actuator_run.add_argument("--yes", action="store_true", required=True, help="Confirm actuator test")

    # reset
    reset_p = subparsers.add_parser("reset", help="Reset ECU")
    reset_sub = reset_p.add_subparsers(dest="reset_command", required=True)
    reset_ecu = reset_sub.add_parser("ecu", help="Reset ECU")
    reset_ecu.add_argument("--ecu", required=True, help="ECU profile name")
    reset_ecu.add_argument("--type", choices=["hard", "soft", "keyoffon"], default="soft", help="Reset type")
    reset_ecu.add_argument("--yes", action="store_true", required=True, help="Confirm reset")

    # flash
    flash_p = subparsers.add_parser("flash", help="Flash operations")
    flash_sub = flash_p.add_subparsers(dest="flash_command", required=True)
    flash_inspect = flash_sub.add_parser("inspect", help="Inspect flash file")
    flash_inspect.add_argument("--file", required=True, help="Path to flash file")
    flash_write = flash_sub.add_parser("write", help="Write flash to ECU")
    flash_write.add_argument("--ecu", required=True, help="ECU profile name")
    flash_write.add_argument("--file", required=True, help="Path to flash file")
    flash_write.add_argument("--i-know-what-i-am-doing", action="store_true", required=True, help="Confirm risk")
    flash_write.add_argument("--yes", action="store_true", required=True, help="Confirm flash write")

    # key
    key_p = subparsers.add_parser("key", help="Key recovery")
    key_sub = key_p.add_subparsers(dest="key_command", required=True)
    key_recover = key_sub.add_parser("recover", help="Recover key")
    key_recover.add_argument("--ecu", required=True, help="ECU profile name")
    key_recover.add_argument("--start", help="Start key (hex)")
    key_recover.add_argument("--end", help="End key (hex)")

    # raw
    raw_p = subparsers.add_parser("raw", help="Send raw command")
    raw_p.add_argument("--ecu", help="ECU profile name")
    raw_p.add_argument("command", help="Hex command to send")

    # daemon mode
    daemon_p = subparsers.add_parser("daemon", help="Run RPC daemon (stdin/stdout)")
    daemon_p.add_argument("--pretty", action="store_true", help="Pretty print JSON")

    return parser


def main(args: Optional[List[str]] = None) -> int:
    parser = build_parser()
    parsed = parser.parse_args(args)

    binary = find_binary(parsed.binary)

    common_kwargs = dict(
        binary=binary,
        transport=parsed.transport,
        port=parsed.port,
        baud=parsed.baud,
        bus=parsed.bus,
        protocol=parsed.protocol,
        timeout=parsed.timeout,
        use_daemon=parsed.daemon,
    )

    if parsed.command == "daemon":
        # Run the Rust binary's RPC daemon directly
        cmd = [
            str(binary),
            "--transport", parsed.transport,
            "--baud", str(parsed.baud),
            "--timeout", str(parsed.timeout),
        ]
        if parsed.port:
            cmd.extend(["--port", parsed.port])
        if parsed.bus:
            cmd.extend(["--bus", parsed.bus])
        if parsed.protocol:
            cmd.extend(["--protocol", parsed.protocol])
        cmd.append("rpc")
        if parsed.pretty:
            cmd.append("--pretty")

        try:
            proc = subprocess.Popen(cmd, stdin=sys.stdin, stdout=sys.stdout, stderr=sys.stderr, text=True)
            return proc.wait()
        except KeyboardInterrupt:
            return 130
        except Exception as e:
            print(f"Error: {e}", file=sys.stderr)
            return 1

    try:
        with Psadiag(**common_kwargs) as psa:
            result = dispatch_command(psa, parsed)
            if result is not None:
                print(json.dumps(result, default=str, indent=2))
            return 0
    except PsadiagError as e:
        print(f"Error: {e}", file=sys.stderr)
        return e.exit_code
    except KeyboardInterrupt:
        return 130
    except Exception as e:
        print(f"Unexpected error: {e}", file=sys.stderr)
        if parsed.verbose:
            import traceback
            traceback.print_exc()
        return 1


import subprocess


def dispatch_command(psa: Psadiag, parsed: argparse.Namespace) -> Any:
    cmd = parsed.command

    if cmd == "doctor":
        return psa.doctor()

    elif cmd == "devices":
        return psa.discover_devices()

    elif cmd == "connect":
        return psa.connect()

    elif cmd == "ecu":
        if parsed.ecu_command == "list":
            return psa.list_ecus()
        elif parsed.ecu_command == "ident":
            return psa.read_ecu_ident(parsed.ecu)

    elif cmd == "scan":
        return psa.scan(parsed.bus)

    elif cmd == "dtc":
        if parsed.dtc_command == "read":
            return psa.read_dtcs(parsed.ecu, parsed.family)
        elif parsed.dtc_command == "clear":
            return psa.clear_dtcs(parsed.ecu, confirmed=parsed.yes)
        elif parsed.dtc_command == "clear-all":
            return psa.clear_all_dtcs(parsed.bus, confirmed=parsed.yes)
        elif parsed.dtc_command == "freeze-frame":
            return psa.read_dtc_snapshot(parsed.ecu, parsed.code)
        elif parsed.dtc_command == "bsi-log":
            return psa.read_bsi_fault_log()

    elif cmd == "zones":
        if parsed.zones_command == "read":
            return psa.read_zones(parsed.ecu, parsed.zone, parsed.bus)
        elif parsed.zones_command == "write":
            items = [(zid, val) for zid, val in (parsed.set or [])]
            return psa.write_zones(
                parsed.ecu,
                items,
                parsed.key,
                not parsed.no_traceability,
                parsed.dry_run,
                parsed.yes,
            )

    elif cmd == "live":
        if parsed.live_command == "once":
            return psa.read_live_once(parsed.param.split(","))
        elif parsed.live_command == "watch":
            if not psa.use_daemon:
                raise PsadiagError("live watch requires --daemon mode")
            for sample in psa.live_watch(parsed.param.split(","), parsed.interval, parsed.count):
                print(json.dumps(sample, default=str))

    elif cmd == "routine":
        if parsed.routine_command == "run":
            return psa.run_routine(parsed.id, parsed.key, parsed.arg_hex, parsed.yes)

    elif cmd == "actuator":
        if parsed.actuator_command == "run":
            return psa.run_actuator(parsed.id, parsed.duration, parsed.yes)

    elif cmd == "reset":
        if parsed.reset_command == "ecu":
            return psa.reset_ecu(parsed.ecu, parsed.type, confirmed=parsed.yes)

    elif cmd == "flash":
        if parsed.flash_command == "inspect":
            return psa.inspect_flash(parsed.file)
        elif parsed.flash_command == "write":
            return psa.flash_ecu(parsed.ecu, parsed.file, False, parsed.yes, parsed.i_know_what_i_am_doing)

    elif cmd == "key":
        if parsed.key_command == "recover":
            start = int(parsed.start, 16) if parsed.start else None
            end = int(parsed.end, 16) if parsed.end else None
            return psa.recover_key(parsed.ecu, start, end)

    elif cmd == "raw":
        return psa.raw_command(parsed.command)

    return None


if __name__ == "__main__":
    sys.exit(main())