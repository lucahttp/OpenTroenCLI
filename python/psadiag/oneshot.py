from __future__ import annotations

import json
import os
import re
import shlex
import subprocess
import sys
from pathlib import Path
from typing import Any, Dict, List, Optional

from .errors import (
    BinaryNotFoundError,
    EcuError,
    InternalError,
    PsadiagError,
    SafetyConfirmationRequired,
    TransportError,
    UsageError,
    exception_from_exit_code,
)
from .models import DetectedDevice, EcuTarget, TransportConfig
from .protocol import RequestBuilder, ResponseParser, RpcRequest, RpcResponse


def find_binary(explicit: Optional[str] = None) -> Path:
    """Locate the psadiag binary."""
    if explicit:
        path = Path(explicit)
        if path.exists():
            return path
        raise BinaryNotFoundError(f"Explicit binary not found: {explicit}")

    env_bin = os.environ.get("PSADIAG_BIN")
    if env_bin:
        path = Path(env_bin)
        if path.exists():
            return path

    workspace_root = Path(__file__).parent.parent.parent
    candidates = [
        workspace_root / "target" / "debug" / "psadiag.exe",
        workspace_root / "target" / "release" / "psadiag.exe",
        workspace_root / "target" / "debug" / "psadiag",
        workspace_root / "target" / "release" / "psadiag",
    ]
    for c in candidates:
        if c.exists():
            return c

    which = shutil_which("psadiag")
    if which:
        return Path(which)

    raise BinaryNotFoundError(
        "psadiag binary not found. "
        "Build it with: cargo build --manifest-path D:\\CITROEN\\psadiag\\Cargo.toml "
        "or set PSADIAG_BIN environment variable."
    )


def shutil_which(cmd: str) -> Optional[str]:
    """Cross-platform which implementation."""
    path_env = os.environ.get("PATH", "")
    for p in path_env.split(os.pathsep):
        full = Path(p) / cmd
        if full.exists() and os.access(full, os.X_OK):
            return str(full)
        if sys.platform == "win32":
            for ext in [".exe", ".bat", ".cmd"]:
                full_ext = full.with_suffix(ext)
                if full_ext.exists():
                    return str(full_ext)
    return None


def build_cli_args(
    transport: str = "sim",
    port: Optional[str] = None,
    baud: int = 115200,
    bus: Optional[str] = None,
    protocol: Optional[str] = None,
    dry_run: bool = False,
    confirmed: bool = False,
    timeout: int = 30,
    verbose: bool = False,
    extra_args: Optional[List[str]] = None,
    output_json: bool = True,
    assets_dir: Optional[str] = None,
) -> List[str]:
    """Build common CLI arguments."""
    args = ["--timeout", str(timeout)]
    if output_json:
        args.extend(["--output", "json"])
    if transport:
        args.extend(["--transport", transport])
    if port:
        args.extend(["--port", port])
    if baud:
        args.extend(["--baud", str(baud)])
    if bus:
        args.extend(["--bus", bus])
    if protocol:
        args.extend(["--protocol", protocol])
    if dry_run:
        args.append("--dry-run")
    if confirmed:
        args.append("-y")
    if verbose:
        args.append("-v")
    if assets_dir:
        args.extend(["--assets-dir", assets_dir])
    if extra_args:
        args.extend(extra_args)
    return args


def run_oneshot(
    binary: Path,
    command: str,
    subcommand: Optional[str] = None,
    extra_args: Optional[List[str]] = None,
    transport: str = "sim",
    port: Optional[str] = None,
    baud: int = 115200,
    bus: Optional[str] = None,
    protocol: Optional[str] = None,
    dry_run: bool = False,
    confirmed: bool = False,
    timeout: int = 30,
    verbose: bool = False,
    input_json: Optional[Dict[str, Any]] = None,
    output_json: bool = True,
    assets_dir: Optional[str] = None,
) -> Any:
    """Run a one-shot psadiag command.

    With ``output_json=True`` the command's JSON payload is parsed and
    returned. With ``output_json=False`` the raw stdout text is returned
    (or ``None`` when the command printed nothing).

    The ``doctor`` command is special-cased: the Rust CLI always prints a
    human-readable report for it, so a structured dict is returned instead.
    """
    if command == "doctor" and subcommand is None:
        return run_doctor_oneshot(
            binary,
            transport=transport,
            port=port,
            baud=baud,
            bus=bus,
            protocol=protocol,
            timeout=timeout,
            verbose=verbose,
            assets_dir=assets_dir,
        )

    common = build_cli_args(
        transport=transport,
        port=port,
        baud=baud,
        bus=bus,
        protocol=protocol,
        dry_run=dry_run,
        confirmed=confirmed,
        timeout=timeout,
        verbose=verbose,
        output_json=output_json,
        assets_dir=assets_dir,
    )

    cmd = [str(binary)] + common + [command]
    if subcommand:
        cmd.append(subcommand)
    if extra_args:
        cmd.extend(extra_args)

    proc = subprocess.run(
        cmd,
        capture_output=True,
        text=True,
        input=json.dumps(input_json) if input_json else None,
    )

    if proc.returncode != 0:
        stderr = proc.stderr.strip()
        stdout = proc.stdout.strip()
        msg = stderr or stdout or f"Command failed with exit code {proc.returncode}"
        raise exception_from_exit_code(proc.returncode, msg)

    stdout = proc.stdout.strip()
    if not stdout:
        return None

    if not output_json:
        return stdout

    try:
        return json.loads(stdout)
    except json.JSONDecodeError as e:
        raise InternalError(f"Failed to parse JSON output: {e}\nOutput: {stdout[:500]}")


def build_doctor_report(
    devices: List[Any],
    report: Optional[str] = None,
    exit_code: int = 0,
    vci_bridge: Optional[Dict[str, bool]] = None,
) -> Dict[str, Any]:
    """Assemble the structured doctor report used by both client modes."""
    device_rows: List[Dict[str, Any]] = []
    for device in devices or []:
        if isinstance(device, DetectedDevice):
            device_rows.append(device.to_dict())
        elif isinstance(device, dict):
            device_rows.append(DetectedDevice.from_dict(device).to_dict())
        else:
            device_rows.append(device)

    simulator_available = any(
        str(row.get("kind_hint", "")).lower() in ("sim", "simulator")
        and row.get("available", True)
        for row in device_rows
        if isinstance(row, dict)
    )

    return {
        "devices": device_rows,
        "simulator_available": simulator_available,
        "vci_bridge": vci_bridge or {},
        "ok": exit_code == 0,
        "exit_code": exit_code,
        "report": report,
    }


def _bridge_flag(text: str, filename: str) -> Optional[bool]:
    """Parse a `  <file>: FOUND|NOT FOUND` line of the doctor report."""
    match = re.search(rf"^\s*{re.escape(filename)}:\s*(NOT FOUND|FOUND)\s*$", text, re.MULTILINE)
    if not match:
        return None
    return match.group(1) == "FOUND"


def run_doctor_oneshot(
    binary: Path,
    transport: str = "sim",
    port: Optional[str] = None,
    baud: int = 115200,
    bus: Optional[str] = None,
    protocol: Optional[str] = None,
    timeout: int = 30,
    verbose: bool = False,
    assets_dir: Optional[str] = None,
) -> Dict[str, Any]:
    """Run `psadiag doctor` and return a structured report.

    The Rust `doctor` command ignores `--output json` and prints a text
    report (device lines on stdout, the localized summary on stderr). The
    structured device list is therefore taken from `devices --output json`,
    which returns the very same `Resp::Devices` payload.
    """
    common = build_cli_args(
        transport=transport,
        port=port,
        baud=baud,
        bus=bus,
        protocol=protocol,
        timeout=timeout,
        verbose=verbose,
        output_json=False,
        assets_dir=assets_dir,
    )

    cmd = [str(binary)] + common + ["doctor"]
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout + 10)
    stdout = proc.stdout.strip()
    stderr = proc.stderr.strip()

    devices: List[DetectedDevice] = []
    try:
        raw_devices = run_oneshot(
            binary, "devices", transport=transport, port=port, baud=baud,
            bus=bus, protocol=protocol, timeout=timeout, assets_dir=assets_dir,
        )
    except PsadiagError:
        raw_devices = []
    for device in raw_devices or []:
        if isinstance(device, dict):
            devices.append(DetectedDevice.from_dict(device))
        elif isinstance(device, DetectedDevice):
            devices.append(device)

    vci_bridge = {
        "psadiag_vci32": _bridge_flag(stdout, "psadiag-vci32.exe"),
        "vci_bridge_py": _bridge_flag(stdout, "vci_bridge.py"),
    }
    report = "\n".join(part for part in (stdout, stderr) if part)

    return build_doctor_report(
        devices,
        report=report,
        exit_code=proc.returncode,
        vci_bridge=vci_bridge,
    )


def run_rpc_oneshot(
    binary: Path,
    request: RpcRequest,
    transport: str = "sim",
    port: Optional[str] = None,
    baud: int = 115200,
    bus: Optional[str] = None,
    protocol: Optional[str] = None,
    timeout: int = 30,
    verbose: bool = False,
    assets_dir: Optional[str] = None,
) -> Any:
    """Run a single RPC request via the psadiag binary's RPC mode."""
    common = build_cli_args(
        transport=transport,
        port=port,
        baud=baud,
        bus=bus,
        protocol=protocol,
        timeout=timeout,
        verbose=verbose,
        assets_dir=assets_dir,
    )

    cmd = [str(binary)] + common + ["rpc"]

    proc = subprocess.run(
        cmd,
        input=request.to_json() + "\n",
        capture_output=True,
        text=True,
        timeout=timeout,
    )

    if proc.returncode != 0:
        stderr = proc.stderr.strip()
        stdout = proc.stdout.strip()
        msg = stderr or stdout or f"RPC command failed with exit code {proc.returncode}"
        raise exception_from_exit_code(proc.returncode, msg)

    stdout = proc.stdout.strip()
    if not stdout:
        return None

    try:
        import json
        lines = stdout.splitlines()
        for line in lines:
            line = line.strip()
            if not line:
                continue
            resp = json.loads(line)
            if resp.get("id") == request.id:
                if "event" in resp and resp["event"] == "error":
                    from .errors import RpcErrorPayload
                    err = RpcErrorPayload.from_dict(resp.get("data", {}))
                    raise err.to_exception()
                return ResponseParser.parse(RpcResponse.from_json(line))
        raise InternalError(f"No matching response for request id {request.id}")
    except json.JSONDecodeError as e:
        raise InternalError(f"Failed to parse JSON response: {e}\nOutput: {stdout[:500]}")


def run_rpc_sequence(
    binary: Path,
    requests: List[RpcRequest],
    transport: str = "sim",
    port: Optional[str] = None,
    baud: int = 115200,
    bus: Optional[str] = None,
    protocol: Optional[str] = None,
    timeout: int = 30,
    verbose: bool = False,
    assets_dir: Optional[str] = None,
) -> Dict[str, Any]:
    """Run a sequence of RPC requests in a single `psadiag rpc` process.

    Returns a mapping from request id to the parsed response data (as returned
    by ``ResponseParser.parse``). Errors are raised as exceptions.
    """
    common = build_cli_args(
        transport=transport,
        port=port,
        baud=baud,
        bus=bus,
        protocol=protocol,
        timeout=timeout,
        verbose=verbose,
        assets_dir=assets_dir,
    )

    cmd = [str(binary)] + common + ["rpc"]
    input_json = "\n".join(r.to_json() for r in requests) + "\n"

    proc = subprocess.run(
        cmd,
        input=input_json,
        capture_output=True,
        text=True,
        timeout=timeout,
    )

    if proc.returncode != 0:
        stderr = proc.stderr.strip()
        stdout = proc.stdout.strip()
        msg = stderr or stdout or f"RPC command failed with exit code {proc.returncode}"
        raise exception_from_exit_code(proc.returncode, msg)

    stdout = proc.stdout.strip()
    if not stdout:
        return {}

    responses: Dict[str, Any] = {}
    lines = stdout.splitlines()
    for line in lines:
        line = line.strip()
        if not line:
            continue
        try:
            resp = RpcResponse.from_json(line)
        except json.JSONDecodeError as e:
            raise InternalError(f"Failed to parse JSON response: {e}\nOutput: {stdout[:500]}")

        req_id = resp.id
        if req_id is None:
            # Rust daemon bug: error replies to simple requests drop the id.
            # The line still contains the error payload; we map it to the
            # request whose id we haven't seen a successful reply for yet.
            for r in requests:
                if r.id not in responses:
                    responses[r.id] = ResponseParser.parse(resp)
                    break
            continue

        if req_id in responses:
            continue
        if resp.is_error():
            from .errors import RpcErrorPayload
            err = RpcErrorPayload.from_dict(resp.data or {})
            raise err.to_exception()
        responses[req_id] = ResponseParser.parse(resp)

    return responses


def run_oneshot_json(
    binary: Path,
    args: List[str],
    timeout: int = 30,
) -> Any:
    """Run psadiag with custom args and parse JSON output."""
    cmd = [str(binary)] + args
    proc = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
    if proc.returncode != 0:
        stderr = proc.stderr.strip()
        stdout = proc.stdout.strip()
        msg = stderr or stdout or f"Command failed with exit code {proc.returncode}"
        raise exception_from_exit_code(proc.returncode, msg)
    stdout = proc.stdout.strip()
    if not stdout:
        return None
    try:
        return json.loads(stdout)
    except json.JSONDecodeError as e:
        raise InternalError(f"Failed to parse JSON output: {e}\nOutput: {stdout[:500]}")