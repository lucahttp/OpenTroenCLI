# psadiag-python

Python API package for [OpenTroenCLI](https://github.com/lucahttp/OpenTroenCLI) — the Rust diagnostic stack for PSA (Citroën/Peugeot) Lexia3 / PP2000 / Diagbox reimplementation.

## Installation

```bash
# From the workspace root
cd python
pip install -e .
```

Or install with test dependencies:

```bash
pip install -e .[test]
```

## Requirements

- Python 3.10+
- The `psadiag` Rust binary (built from the workspace)
  - Build with: `cargo build --workspace`
  - Or set `PSADIAG_BIN` environment variable to point to the binary

## Quick Start

```python
from psadiag import Psadiag

# One-shot mode (simpler, runs binary per command)
with Psadiag(transport="sim") as psa:
    print(psa.doctor())
    print(psa.list_ecus())
    
    # Read DTCs from first ECU
    ecus = psa.list_ecus()
    dtcs = psa.read_dtcs(ecus[0])
    print(f"Found {len(dtcs.dtcs)} DTCs")

# Daemon mode (for streaming: live watch, scan progress, etc.)
with Psadiag(transport="sim", use_daemon=True) as psa:
    # Global scan with progress events
    for event in psa.scan():
        if hasattr(event, 'current'):  # scan_progress
            print(f"Scanning: {event.current}/{event.total} - {event.ecu}")
        else:  # final report
            print(f"Scan complete: {event.present_count} ECUs present")

    # Live parameter watch (streaming)
    for sample in psa.live_watch(["RPM", "SPEED"], interval_ms=250, max_samples=10):
        print(f"{sample.name}: {sample.value} {sample.unit}")
```

## Safety Rules

**All mutating operations require explicit confirmation:**

```python
# These will raise SafetyConfirmationRequired if confirmed=False:
psa.clear_dtcs(target, confirmed=True)           # Required
psa.write_zones(profile, items, confirmed=True)  # Required
psa.run_actuator(actuator_id, confirmed=True)    # Required
psa.run_routine(routine_id, confirmed=True)      # Required
psa.reset_ecu(target, confirmed=True)            # Required

# Flash ECU requires BOTH flags:
psa.flash_ecu(target, path, confirmed=True, i_know_what_i_am_doing=True)
```

**Dry-run mode** (no changes written) is supported for zone writes and flashing:

```python
psa.write_zones(profile, items, dry_run=True, confirmed=True)
psa.flash_ecu(target, path, dry_run=True, confirmed=True, i_know_what_i_am_doing=True)
```

## API Reference

### Psadiag(binary, transport, port, baud, bus, protocol, timeout, use_daemon)

Main client class. Context manager.

| Parameter | Type | Default | Description |
|-----------|------|---------|-------------|
| binary | str/Path | auto | Path to `psadiag` binary |
| transport | str | "sim" | `sim`, `vci`, `serial`/`arduino`, `elm327`, `slcan`, `websocket` |
| port | str | None | Serial port (COM3, /dev/ttyUSB0) |
| baud | int | 115200 | Baud rate |
| bus | str | None | `DIAG`, `IS`, `KLINE`, `AUTO` |
| protocol | str | None | `uds`, `kwp_is`, `kwp_hab`, `psa2000`, `fiat_kwp` |
| timeout | int | 30 | Timeout in seconds |
| use_daemon | bool | False | Enable RPC daemon for streaming |

### Connection & Discovery

| Method | Returns | Description |
|--------|---------|-------------|
| `doctor()` | dict | Environment/adapter check |
| `discover_devices()` | list[dict] | List detected adapters |
| `connect()` | AdapterInfo | Connect to vehicle |
| `disconnect()` | None | Disconnect |
| `adapter_info()` | AdapterInfo | Get adapter info |

### ECU & Vehicle

| Method | Returns | Description |
|--------|---------|-------------|
| `list_ecus()` | list[str] | Available ECU profiles |
| `vehicle_info(opr?)` | VehicleInfo | VIN, mileage, battery, etc. |

### Scanning

| Method | Returns | Description |
|--------|---------|-------------|
| `scan(bus?)` | GlobalScanReport / Generator | Global DTC scan |

**Daemon mode:** Returns generator yielding `scan_progress` events then final `GlobalScanReport`.

### DTC Operations

| Method | Returns | Description |
|--------|---------|-------------|
| `read_dtcs(target, family?)` | DtcReport | Read DTCs from ECU |
| `clear_dtcs(target, confirmed)` | bool | Clear DTCs (requires `confirmed=True`) |

### Zone Operations

| Method | Returns | Description |
|--------|---------|-------------|
| `read_zones(profile, zones?, bus?)` | list[DecodedZone] | Read zones |
| `write_zones(profile, items, key?, traceability?, dry_run?, confirmed?, bus?)` | ZoneWriteReport | Write zones (requires `confirmed=True`) |

### Live Parameters

| Method | Returns | Description |
|--------|---------|-------------|
| `read_live_once(param_ids)` | list[LiveSample] | Single reading |
| `live_watch(param_ids, interval_ms?, max_samples?)` | Generator[LiveSample] | Streaming (daemon only) |

### Actuators & Routines

| Method | Returns | Description |
|--------|---------|-------------|
| `run_actuator(actuator_id, duration?, confirmed)` | ActuatorResult | Actuator test (requires `confirmed=True`) |
| `run_routine(routine_id, key?, confirmed)` | RoutineResult | Service routine (requires `confirmed=True`) |

### ECU Reset

| Method | Returns | Description |
|--------|---------|-------------|
| `reset_ecu(target, type?, ecu_name?, confirmed)` | bool | Reset ECU (requires `confirmed=True`) |

### Flash Operations

| Method | Returns | Description |
|--------|---------|-------------|
| `inspect_flash(path)` | FlashInspection | Inspect flash file |
| `flash_ecu(target, path, dry_run?, confirmed?, i_know_what_i_am_doing?)` | FlashResult | Flash ECU (requires BOTH flags) |

### Key Recovery

| Method | Returns | Description |
|--------|---------|-------------|
| `recover_key(target, start_key?, end_key?, max_rounds?)` | KeyRecoveryResult | Bruteforce security key |

### Raw Commands

| Method | Returns | Description |
|--------|---------|-------------|
| `raw_command(command_hex, target?)` | RawCommandResult | Send raw hex command |

### Cancellation (Daemon Only)

| Method | Returns | Description |
|--------|---------|-------------|
| `cancel(op_id)` | None | Cancel in-progress operation |

## Error Handling

All errors derive from `PsadiagError` with `exit_code` attribute matching Rust CLI:

| Exception | Exit Code | Cause |
|-----------|-----------|-------|
| `UsageError` | 2 | Invalid arguments/parse error |
| `TransportError` | 3 | Connection/timeout |
| `EcuError` | 4 | ECU NRC or security failure (has `.nrc`, `.sid`) |
| `SafetyConfirmationRequired` | 5 | Mutating op without `confirmed=True` |
| `InternalError` | 1 | Internal error |
| `BinaryNotFoundError` | 127 | Binary not found |
| `DaemonError` | 1 | Daemon communication error |

```python
from psadiag import Psadiag, SafetyConfirmationRequired, EcuError

try:
    with Psadiag() as psa:
        psa.clear_dtcs("engine", confirmed=False)
except SafetyConfirmationRequired as e:
    print(f"Safety: {e}")  # Exit code 5

try:
    with Psadiag() as psa:
        psa.read_dtcs("engine")
except EcuError as e:
    print(f"ECU error: {e} (NRC=0x{e.nrc:02X})")
```

## CLI Usage

The package installs a `psadiag-py` console script:

```bash
# One-shot commands
psadiag-py --transport sim doctor
psadiag-py --transport sim ecu list
psadiag-py --transport sim scan
psadiag-py --transport sim dtc read --ecu engine --yes
psadiag-py --transport sim zones read --ecu engine
psadiag-py --transport sim live once --ecu engine --param RPM,SPEED

# Daemon mode (RPC over stdin/stdout)
psadiag-py --transport sim daemon
```

## Architecture

Two communication modes with the Rust engine:

1. **One-shot** (`use_daemon=False`): Runs `psadiag --output json <cmd>` per call, parses stdout. Simple, no streaming.

2. **Daemon** (`use_daemon=True`): Launches `psadiag rpc` as subprocess, exchanges newline-delimited JSON (Req/Resp contract) over stdin/stdout. Supports streaming progress events, cancellation, concurrent operations.

## Binary Discovery

The binary is located in this order:
1. Explicit `binary=` argument
2. `PSADIAG_BIN` environment variable
3. `target\debug\psadiag.exe` (then `release`)
4. `psadiag` on PATH

The package imports cleanly even without the binary — only fails at call time with a clear message.

## Development

```bash
# Run unit tests (no binary needed)
pytest tests/test_protocol.py -v

# Run integration tests (requires binary)
pytest tests/test_integration.py -v

# Run all tests
pytest tests/ -v
```

## License

AGPL-3.0-or-later
