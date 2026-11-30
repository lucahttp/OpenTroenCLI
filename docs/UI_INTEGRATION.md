# psadiag-gui: Native Rust Desktop GUI Engineering Blueprint

**Modeled on:** `grapedjuice/ytm-rs` (eframe/egui + tokio + crossbeam-channel + serde + fluent-templates, zero Electron)

---

## 1. Workspace & In-Process Integration (ytm-rs Pattern)

### 1.1 Workspace Structure

```
psadiag/
├── Cargo.toml                    # Workspace root
├── crates/
│   ├── psadiag-core/             # Core protocol, transport, ECU logic
│   ├── psadiag-db/               # Vehicle/ECU database (SQLite)
│   ├── psadiag-i18n/             # Fluent localization wrapper
│   ├── psadiag-proto/            # JSON-RPC protocol definitions
│   ├── psadiag-cli/              # Existing CLI binary
│   └── psadiag-gui/              # NEW: eframe/egui desktop app
└── locales/
    ├── en-US/
    │   ├── common.ftl
    │   ├── ecu.ftl
    │   ├── telecoding.ftl
    │   ├── dtc.ftl
    │   ├── live.ftl
    │   └── flash.ftl
    ├── es-ES/
    └── fr-FR/
```

### 1.2 `crates/psadiag-gui/Cargo.toml`

```toml
[package]
name = "psadiag-gui"
version = "0.1.0"
edition = "2021"
description = "Native Rust desktop GUI for psadiag (Citroën/Peugeot diagnostics)"
repository = "https://github.com/yourorg/psadiag"
license = "AGPL-3.0-or-later"

[dependencies]
# Workspace crates (in-process integration)
psadiag-core = { path = "../psadiag-core", features = ["transport-serial", "transport-bluetooth", "transport-wifi"] }
psadiag-db = { path = "../psadiag-db" }
psadiag-i18n = { path = "../psadiag-i18n" }
psadiag-proto = { path = "../psadiag-proto" }

# ytm-rs stack
eframe = { version = "0.29", features = ["accesskit", "persistence", "wgpu", "default_fonts"] }
egui = { version = "0.29", features = ["accesskit"] }
egui_extras = "0.29"
egui_plot = "0.29"
tokio = { version = "1.40", features = ["rt-multi-thread", "macros", "sync", "time", "process", "signal"] }
crossbeam-channel = "0.5"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
fluent-templates = { version = "0.12", features = ["loader"] }
fluent-bundle = "0.16"
unic-langid = "0.16"
directories = "5.0"
anyhow = "1.0"
thiserror = "1.0"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "fmt"] }
parking_lot = "0.12"
uuid = { version = "1.8", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }
arc-swap = "1.6"
notify = { version = "6.1", features = ["serde"] }

# Optional: theming
egui_dock = "0.15"          # For dockable panels
egui_file = "0.28"          # File dialogs
egui_notify = "0.10"        # Toast notifications
rfd = { version = "0.13", features = ["egui"] }  # Native file dialogs

[build-dependencies]
# For embedding fluent resources at compile time
fluent-resource = "0.16"