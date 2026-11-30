# OpenTroenCLI — Rust Architecture & Interface Contract

> Native Rust reimplementation of Lexia 3 / PP2000 / Diagbox diagnostic workflows,
> inspired by PyPSADiag and engineered for direct integration with a future
> `ytm-rs`-style native `egui`/`eframe` desktop UI.

## Workspace Layout

```text
OpenTroenCLI/
├── Cargo.toml                  # Workspace manifest (edition = "2024", rust-version = "1.85")
├── ARCHITECTURE.md             # This contract
├── README.md                   # User & developer guide
├── assets/                     # PSA data (NOT shipped in git; populate locally, see THIRD_PARTY_NOTICES.md)
│   ├── data/                   # ECU_FAMILIES, ECU_SUPPLIERS, DTCFailureType, ErrorResponse, Ident*, ToolType, dtc/*.json
│   ├── json/                   # ECU configuration definitions
│   └── simu/                   # car.json + ECU CSV dumps for offline simulator
├── locales/                    # Fluent (.ftl) localization mirroring grapedjuice/ytm-rs
│   ├── en-US/
│   ├── es-ES/
│   └── fr-FR/
├── docs/
│   ├── PROTOCOL.md             # Lexia3 / Diagbox / ACTIA VCI / UDS / KWP / PSA2000 / SeedKey / SREC spec
│   └── UI_INTEGRATION.md       # Blueprint for future crates/psadiag-gui (egui/eframe like ytm-rs)
├── scripts/
│   └── vci_bridge.py           # Zero-dependency 32-bit Python fallback bridge for VCIAccess.dll
└── crates/
    ├── psadiag-proto/          # Layer 1: Pure protocol, crypto, ISO-TP, UDS/KWP, DTC, SREC, VIN/OPR, DBZ
    ├── psadiag-db/             # Layer 1: Asset loader, 54 ECU JSONs, Zone encoder/decoder, CSV/JSON I/O, built-in catalogs
    ├── psadiag-i18n/           # Layer 1: Fluent-compatible i18n catalog loader (en/es/fr)
    ├── psadiag-vci32/          # Layer 1: 32-bit Windows VCIAccess.dll JSON-lines bridge helper
    ├── psadiag-transport/      # Layer 2: Transport trait + Sim, VCI, Arduino Serial, ELM327/BT, SLCAN, WebSocket + discovery
    ├── psadiag-core/           # Layer 3: Diagnostic workflows + ytm-rs-style async BackendHandle (Req/Resp + crossbeam + tokio) + JSON-RPC
    └── psadiag-cli/            # Layer 4: clap CLI binary (psadiag), table/json/ndjson/csv, rpc daemon, interactive repl, doctor
```

## Core Design Principles (ytm-rs UI Compatibility)

1. **Zero UI Coupling**: `psadiag-proto`, `psadiag-db`, `psadiag-transport`, and `psadiag-core` have ZERO GUI or terminal-UI dependencies.
2. **Same Async Architecture as `grapedjuice/ytm-rs`**:
   - `psadiag-core::model` defines strongly typed `serde::Serialize + serde::Deserialize` structs for all diagnostic data.
   - `psadiag-core::backend` defines `pub enum Req` (commands) and `pub enum Resp` (events/responses) over `crossbeam_channel` backed by a `tokio::runtime::Runtime`, plus a wake callback `Arc<dyn Fn() + Send + Sync>` so a future `egui` app calls `ctx.request_repaint()` whenever a `Resp` arrives.
   - Every long-running operation (global scan, zone read/write, live polling, key bruteforce, CAN sniffing, flashing, Visiopark calibration) supports cooperative cancellation via `Req::Cancel { op_id }` (`Arc<AtomicBool>`) and streams incremental `Resp::*Progress` events.
3. **Dual Integration Path for Future UI**:
   - **In-process Rust crate**: A future `crates/psadiag-gui` (`eframe`/`egui`) adds `psadiag-core` to its `Cargo.toml` and talks directly to `BackendHandle` with zero serialization overhead.
   - **Out-of-process RPC**: `psadiag rpc` exposes the exact same `Req`/`Resp` contract over newline-delimited JSON on stdin/stdout.
4. **Safety Gates**:
   - Destructive / write operations (`zone write`, `dtc clear`, `flash write`, `routine run`, `ecu reset`) always support `--dry-run` and require explicit confirmation (`--yes`, or `--i-know-what-i-am-doing` for flashing) in CLI mode and explicit `confirmed: true` in `Req`.
   - Read-back verification is performed after every zone write; write retries are never sent blindly on ambiguous ACKs.
   - Actuator tests (`0x2F`/`0x30`) automatically send `ReturnControlToECU` (`0x00`) on completion, error, or cancellation.

## Shared Protocol Constants & Conventions

- All hex strings across JSON/CLI APIs are uppercase ASCII without spaces (e.g. `"5003"`, `"752"`, `"F190"`), while parsers accept lowercase and whitespace.
- Supported diagnostic protocols (`ProtocolKind`):
  - `uds` (`1003`/`1001`/`1002`, `1103`, `2701/02` download, `2703/04` config, `22`/`2E`, `190209`, `14FFFFFF`, `2E2901FD000000010101`, `KU`/`S`)
  - `kwp_is` (`81`/`82`, `2781/82`, `2783/84`, `21`/`34` with CRC16-X25, `17FF00`, `14FF00`, `KK`/`S`)
  - `kwp_hab` (`10C0`/`1081`, `31A800` reboot -> `71A801`, `2781/82`, `2783/84`, `21`/`3B`, `17FF00`, `14FF00`, `KK`/`S`)
  - `psa2000` (K-Line KWP2000 PSA with VCI `_performInit`, `81`/`82`, `21`/`3B`, `17FF00`/`1800FF00`, `14FF00`)
  - `fiat_kwp` (KWP-on-CAN Fiat on LS6/14 or LS3/8)
- Known Crypto Test Vectors (must be verified by unit tests):
  - `crc16_x25(hex("34A00000000605D800000000")) == [0xC2, 0x0C]` (`"C20C"`)
  - `seedkey::compute_response(0x50A6, 0x242F6A10) == 0x5ADF35FE`
  - `pin::compute_pin_response(b"ABCD", chal)` verified round-trip with `extract_pin`
- Built-in Routines:
  - `eco-mode-exit`: BSI `752/652`, `22F080`, `1003`, `3101DF0A3C`, poll `3103DF0A`, `1001`
  - `visiopark-calibrate`: NAC/RCC `764/664`, `1003`, `2703`/`2704`, `3101DF0C`, poll `3103DF0C` (`0101`/`0102`/`0103`/`02xx`/`03xx`), `1001`
  - `battery-register`: Engine `6A8/688`, `1003`, `3101DF20`, poll `3103DF20`, `1001`
  - `scr-reset-df2b`: Engine `6A8/688`, `1003`, `3101DF2B`, poll `3103DF2B`, `1001`
  - `scr-reset-dd1e`: Engine `6A8/688`, `1003`, `3101DD1E`, poll `3103DD1E`, `1001`
  - `stop-start-off`: Engine `6A8/688`, `1003`, `3101DFC702`, poll `3103DFC7`, `1001`
  - `stop-start-normal`: Engine `6A8/688`, `1003`, `3101DFC700`, poll `3103DFC7`, `1001`
- Exit Codes (`psadiag` CLI):
  - `0`: Success
  - `1`: General / internal error
  - `2`: Invalid CLI usage / validation / parse error
  - `3`: Transport / connection / timeout error
  - `4`: ECU Negative Response (NRC) or Security Access failure
  - `5`: Safety confirmation required (missing `--yes` / `--i-know-what-i-am-doing`)

---

## Definition of Done — invariants every change must satisfy

These invariants exist because each one was violated at least once during the
initial build, and each violation produced code that was **green but wrong**.
They are not stylistic preferences; they are the acceptance criteria.

### 1. No orphan modules — a file that is not compiled cannot be correct
Every `.rs` file in a crate's `src/` MUST be declared as a module in that
crate's `lib.rs`. A crate whose `lib.rs` omits modules compiles cleanly while
its errors stay dormant, and they surface later as a cascade of unrelated
breakage in the crate that finally declares them.

*Check:* for each crate, `diff` the list of files in `src/` against the
`pub mod` lines in `lib.rs`. Zero orphans.

### 2. One single source of truth for the RPC contract
The `Req`/`Resp` contract lives **only** in `crates/psadiag-core/src/rpc_types.rs`.
No other crate may declare, copy, or fork it — not the CLI, not the Python
package, not a test helper. The CLI imports `psadiag_core::rpc_types::*`.

A forked contract silently diverges (different field types, different optionality,
extra fields) and the two sides then speak different protocols over the same
socket. Both sides of the wire must reference the SAME type.

### 3. No operation may report success without having spoken to the vehicle
A command that mutates an ECU (`clear_dtcs`, `write_zones`, `run_actuator`,
`run_routine`, `reset_ecu`, `flash_ecu`) MUST route through the real session
code in `psadiag-core` and the real transport. A handler that echoes its own
`confirmed` flag back as a result — `Resp::DtcsCleared { ok: confirmed }` — is
a LIE to the user and must be treated as a defect, not a stub.

The RPC daemon MUST NOT hardcode a simulator transport; the transport comes from
the `Connect` request.

### 4. Binary formats are validated against the real corpus, not against a doc
Any parser for a proprietary container (`.DBZ`, `.ZCL`, `.CAL`, `.ULP`, `.pro`,
`.68k`) MUST be validated by opening the actual files shipped with the original
product, and the test must run over the whole corpus, not a hand-made fixture.
Synthetic round-trip tests prove internal consistency, not correctness.

Corollary: **never hardcode a value that varies across the corpus** (a header
tag, a magic constant per family). Expose it as data and assert on the set of
observed values.

### 5. Cryptographic and protocol constants come from the reference implementation
Vectors come from `PyPSADiag` (the reference implementation) or from measured
observations on real binaries — never from prose in this document. Prose drifts;
measured values do not. When the two disagree, the measured value wins and this
document gets corrected.

### 6. The seed/key argument order is a protocol fact, not a naming choice
`compute_response(pin: u16, challenge: u32)`. The first argument is the ECU PIN
(16-bit); the second is the challenge (32-bit) returned in the `0x27` seed
response. Swapping them yields a different key and the ECU answers NRC `35`.
There is a unit test that fails if the order is ever inverted.

### 7. Safety gates are checked before any byte leaves the process
Every mutating command requires an explicit confirmation flag, supports
`--dry-run`, and returns exit code `5` when the confirmation is missing — and it
must do that **before** opening the transport, not after.

### 8. A green build is not evidence of a working tool
`cargo test` passing only proves the code agrees with itself. A change is done
when it has been exercised end-to-end against the simulator **and** the assertion
covers the safety-relevant behaviour (e.g. "an unconfirmed clear does not reach
the transport"), not merely that a function returns `Ok`.
