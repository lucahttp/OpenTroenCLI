use clap::{Parser, Subcommand, ValueEnum, Args};
use psadiag_i18n::Locale;
use psadiag_transport::{BusKind, ProtocolKind, TransportKind};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OutputFormat {
    Table,
    Json,
    Ndjson,
    Csv,
}

impl std::fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutputFormat::Table => write!(f, "table"),
            OutputFormat::Json => write!(f, "json"),
            OutputFormat::Ndjson => write!(f, "ndjson"),
            OutputFormat::Csv => write!(f, "csv"),
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LangCode {
    EnUs,
    EsEs,
    FrFr,
}

impl From<LangCode> for Locale {
    fn from(code: LangCode) -> Self {
        match code {
            LangCode::EnUs => Locale::EnUs,
            LangCode::EsEs => Locale::EsEs,
            LangCode::FrFr => Locale::FrFr,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ResetType {
    Hard,
    Soft,
    KeyOffOn,
}

#[derive(Parser, Debug, Clone)]
#[command(
    name = "psadiag",
    version,
    about = "PSA/Lexia3/Diagbox native Rust diagnostic tool",
    long_about = None,
    propagate_version = true,
    subcommand_required = true,
    arg_required_else_help = true
)]
pub struct Cli {
    #[arg(
        long,
        value_enum,
        default_value = "en-us",
        global = true,
        help = "Language for output"
    )]
    pub lang: LangCode,

    #[arg(
        long,
        value_enum,
        default_value = "table",
        short = 'o',
        alias = "format",
        global = true,
        help = "Output format"
    )]
    pub output: OutputFormat,

    #[arg(long, global = true, help = "Dry run mode (no changes written)")]
    pub dry_run: bool,

    #[arg(short = 'y', long, global = true, help = "Confirm destructive operations")]
    pub yes: bool,

    #[arg(long, global = true, default_value = "30", help = "Timeout in seconds")]
    pub timeout: u64,

    #[arg(short = 'v', long, global = true, help = "Verbose output")]
    pub verbose: bool,

    #[arg(long, global = true, help = "Log raw ACTIA USB TX/RX frames in hex to stderr")]
    pub usb_trace: bool,

    #[arg(long, global = true, help = "Transport backend (sim|vci|actia-usb|serial|elm327|slcan|ws)")]
    pub transport: Option<TransportKind>,

    #[arg(long, global = true, help = "Serial port (e.g., COM3)")]
    pub port: Option<String>,

    #[arg(long, global = true, default_value = "115200", help = "Baud rate")]
    pub baud: u32,

    #[arg(long, global = true, help = "Bus (diag|is|kline|auto)")]
    pub bus: Option<BusKind>,

    #[arg(long, global = true, help = "Protocol (uds|kwp_is|kwp_hab|psa2000|fiat_kwp)")]
    pub protocol: Option<ProtocolKind>,

    #[arg(long, global = true, help = "AWRoot path for VCI")]
    pub awroot: Option<String>,

    #[arg(long, global = true, help = "VCI DLL path")]
    pub vci_dll: Option<String>,

    #[arg(long, global = true, help = "VCI bridge binary")]
    pub vci_bridge: Option<String>,

    #[arg(long, global = true, help = "Assets directory")]
    pub assets_dir: Option<String>,

    #[arg(long, global = true, help = "WebSocket URL (for --transport ws)")]
    pub url: Option<String>,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Commands {
    #[command(about = "Check environment, adapters, and simulator")]
    Doctor,

    #[command(about = "List detected devices")]
    Devices {
        #[arg(long, help = "Output as JSON")]
        json: bool,
    },

    #[command(about = "Safely probe a physical ACTIA Lexia 3 / PSA XS Evolution USB interface (read-only)")]
    ActiaProbe {
        #[arg(long, help = "Log raw USB frames in hex to stderr during probe")]
        trace: bool,
    },

    #[command(about = "Connect to vehicle/adapter")]
    Connect,

    #[command(about = "ECU management")]
    Ecu(EcuCommands),

    #[command(about = "Global DTC scan")]
    Scan,

    #[command(about = "Show vehicle information from VIN")]
    Vehicle {
        #[arg(long, help = "Optional OPR/DAM code")]
        opr: Option<String>,
    },

    #[command(about = "Look up vehicle info by VIN")]
    Vin {
        #[arg(help = "17-character PSA VIN")]
        vin: String,

        #[arg(long, help = "Optional OPR/DAM code")]
        opr: Option<String>,
    },

    #[command(about = "DTC operations")]
    Dtc(DtcCommands),

    #[command(about = "Zone operations")]
    Zones(ZonesCommands),

    #[command(about = "Live parameter monitoring")]
    Live(LiveCommands),

    #[command(about = "Run a service routine")]
    Routine(RoutineCommands),

    #[command(about = "Run an actuator test")]
    Actuator(ActuatorCommands),

    #[command(about = "Reset ECU")]
    Reset(ResetCommands),

    #[command(about = "Flash operations")]
    Flash(FlashCommands),

    #[command(about = "Key recovery / bruteforce")]
    Key(KeyCommands),

    #[command(about = "PIN recovery (sniff/calc)")]
    Pin(PinCommands),

    #[command(about = "Sniff CAN traffic")]
    Sniff {
        #[arg(long, help = "Comma-separated CAN IDs in hex (e.g. 072,0A8)")]
        filter: Option<String>,

        #[arg(long, default_value_t = 3000, help = "Capture duration (ms)")]
        duration_ms: u64,
    },

    #[command(about = "Send raw command")]
    Raw {
        #[arg(help = "ECU profile name")]
        ecu: String,

        #[arg(help = "Hex command to send")]
        command: String,
    },

    #[command(about = "JSON-RPC daemon (stdin/stdout)")]
    Rpc {
        #[arg(long, help = "Pretty print JSON")]
        pretty: bool,
    },

    #[command(about = "Interactive REPL")]
    Repl,

    #[command(about = "Generate diagnostic report")]
    Report {
        #[arg(long, help = "Optional OPR/DAM code")]
        opr: Option<String>,
        #[arg(long, help = "Write report to file (.md or .json)")]
        out: Option<String>,
    },

    #[command(about = "Lexia/Diagbox database operations")]
    Lexia(LexiaCommands),

    #[command(about = "Service box / SB operations")]
    Sb(SbCommands),
}

#[derive(Args, Debug, Clone)]
pub struct EcuCommands {
    #[command(subcommand)]
    pub command: EcuSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum EcuSubCommands {
    #[command(about = "List available ECU profiles")]
    List,
    #[command(about = "Search ECU profiles")]
    Search {
        #[arg(help = "Search query")]
        query: String,
    },
    #[command(about = "Show ECU profile info")]
    Info {
        #[arg(help = "ECU profile name")]
        ecu: String,
    },
    #[command(about = "Read ECU identification")]
    Ident {
        #[arg(long, help = "ECU profile name")]
        ecu: String,
    },
}

#[derive(Args, Debug, Clone)]
pub struct DtcCommands {
    #[command(subcommand)]
    pub command: DtcSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum DtcSubCommands {
    #[command(about = "Read DTCs from ECU")]
    Read {
        #[arg(long, help = "ECU profile name")]
        ecu: String,

        #[arg(long, help = "DTC family override")]
        family: Option<String>,
    },

    #[command(about = "Clear DTCs from ECU")]
    Clear {
        #[arg(long, help = "ECU profile name")]
        ecu: String,
    },

    #[command(about = "Clear all DTCs from all ECUs")]
    ClearAll,

    #[command(about = "Decode raw DTC hex payload")]
    Decode {
        #[arg(help = "Raw DTC hex payload (e.g. 59020990030009)")]
        hex: String,

        #[arg(long, help = "DTC family table name")]
        family: Option<String>,
    },

    #[command(about = "Read freeze frame for DTC")]
    FreezeFrame {
        #[arg(long, help = "ECU profile name")]
        ecu: String,
        #[arg(long, help = "DTC code (e.g. P0100 or B1003 or 900300)")]
        code: String,
    },

    #[command(about = "Read BSI fault log")]
    BsiLog,
}

#[derive(Args, Debug, Clone)]
pub struct ZonesCommands {
    #[command(subcommand)]
    pub command: ZonesSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ZonesSubCommands {
    #[command(about = "Read zones from ECU")]
    Read {
        #[arg(long, help = "ECU profile name")]
        ecu: String,

        #[arg(long, help = "Specific zone ID to read (hex)")]
        zone: Option<String>,

        #[arg(long, help = "Read all zones")]
        all: bool,
    },

    #[command(about = "Write zones to ECU")]
    Write {
        #[arg(long, help = "ECU profile name")]
        ecu: String,

        #[arg(long, help = "Zone value to set (ZID=HEX)", value_parser = parse_zone_set, action = clap::ArgAction::Append)]
        set: Vec<(String, String)>,

        #[arg(long, help = "Security key (hex)")]
        key: Option<String>,

        #[arg(long, default_value_t = true, action = clap::ArgAction::Set, help = "Write traceability data")]
        traceability: bool,
    },

    #[command(about = "Inspect zones with decoded labels")]
    Inspect {
        #[arg(long, help = "ECU profile name")]
        ecu: String,
    },

    #[command(about = "Set single zone field with human value")]
    Set {
        #[arg(long, help = "ECU profile name")]
        ecu: String,
        #[arg(long, help = "Zone ID (hex)")]
        zone: String,
        #[arg(long, help = "Field ID or name")]
        field: String,
        #[arg(long, help = "Human value (true/false, enum label, int, ASCII, hex)")]
        value: String,
        #[arg(long, help = "Security key (hex)")]
        key: Option<String>,
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set, help = "Write traceability data")]
        traceability: bool,
    },

    #[command(about = "Backup zone snapshot to file")]
    Backup {
        #[arg(long, help = "ECU profile name")]
        ecu: String,
        #[arg(long, help = "Output snapshot path (.csv or .json)")]
        out: String,
    },

    #[command(about = "Restore zone snapshot from file")]
    Restore {
        #[arg(long, help = "ECU profile name")]
        ecu: String,
        #[arg(long, help = "Input snapshot path (.csv or .json)")]
        file: String,
        #[arg(long, help = "Security key (hex)")]
        key: Option<String>,
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set, help = "Write traceability data")]
        traceability: bool,
    },

    #[command(about = "Diff two zone snapshots")]
    Diff {
        #[arg(long, help = "First snapshot (.csv or .json)")]
        a: String,
        #[arg(long, help = "Second snapshot (.csv or .json)")]
        b: String,
        #[arg(long, help = "Optional ECU profile name for decoded diff")]
        ecu: Option<String>,
    },
}

fn parse_zone_set(s: &str) -> Result<(String, String), String> {
    let parts: Vec<&str> = s.splitn(2, '=').collect();
    if parts.len() != 2 {
        return Err("expected ZID=VALUE".into());
    }
    let zone_id = parts[0].trim();
    let value = parts[1].trim();
    if zone_id.is_empty() {
        return Err("zone ID must not be empty".into());
    }
    if value.is_empty() || value.len() % 2 != 0 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("value must be an even-length hex string".into());
    }
    Ok((zone_id.to_uppercase(), value.to_uppercase()))
}

#[derive(Args, Debug, Clone)]
pub struct LiveCommands {
    #[command(subcommand)]
    pub command: LiveSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum LiveSubCommands {
    #[command(about = "List live parameters")]
    List,

    #[command(about = "Read live parameters once")]
    Once {
        #[arg(long, help = "Optional ECU profile name")]
        ecu: Option<String>,

        #[arg(long, help = "Comma-separated parameter IDs")]
        param: Option<String>,
    },

    #[command(about = "Start live parameter watch")]
    Watch {
        #[arg(long, help = "Optional ECU profile name")]
        ecu: Option<String>,

        #[arg(long, help = "Comma-separated parameter IDs")]
        param: Option<String>,

        #[arg(long, default_value_t = 250, help = "Polling interval (ms)")]
        interval: u64,

        #[arg(long, help = "Maximum samples")]
        count: Option<usize>,

        #[arg(long, help = "Optional CSV file to record live samples")]
        out: Option<String>,
    },
}

#[derive(Args, Debug, Clone)]
pub struct RoutineCommands {
    #[command(subcommand)]
    pub command: RoutineSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum RoutineSubCommands {
    #[command(about = "List available routines")]
    List,

    #[command(about = "Run a service routine")]
    Run {
        #[arg(long, help = "Routine ID")]
        id: String,

        #[arg(long, help = "Security key (hex)")]
        key: Option<String>,

        #[arg(long, help = "Optional hex routine argument override")]
        arg: Option<String>,
    },
}

#[derive(Args, Debug, Clone)]
pub struct ActuatorCommands {
    #[command(subcommand)]
    pub command: ActuatorSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ActuatorSubCommands {
    #[command(about = "List available actuators")]
    List,

    #[command(about = "Run an actuator test")]
    Run {
        #[arg(long, help = "Actuator ID")]
        id: String,

        #[arg(long, help = "Duration in seconds")]
        duration: Option<u64>,
    },
}

#[derive(Args, Debug, Clone)]
pub struct ResetCommands {
    #[command(subcommand)]
    pub command: ResetSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum ResetSubCommands {
    #[command(about = "Reset ECU")]
    Ecu {
        #[arg(long, help = "ECU profile name")]
        ecu: String,

        #[arg(long, value_enum, default_value = "soft", help = "Reset type")]
        r#type: ResetType,
    },
}

#[derive(Args, Debug, Clone)]
pub struct FlashCommands {
    #[command(subcommand)]
    pub command: FlashSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum FlashSubCommands {
    #[command(about = "Inspect flash file")]
    Inspect {
        #[arg(long, help = "Path to flash file")]
        file: String,
    },

    #[command(about = "Write flash to ECU")]
    Write {
        #[arg(long, help = "ECU profile name")]
        ecu: String,

        #[arg(long, help = "Path to flash file")]
        file: String,

        #[arg(long, help = "Confirm you understand the risk")]
        i_know_what_i_am_doing: bool,
    },
}

#[derive(Args, Debug, Clone)]
pub struct KeyCommands {
    #[command(subcommand)]
    pub command: KeySubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum KeySubCommands {
    #[command(about = "Recover key by bruteforce")]
    Recover {
        #[arg(long, help = "ECU profile name")]
        ecu: String,

        #[arg(long, help = "Start key (hex)")]
        start: Option<String>,

        #[arg(long, help = "End key (hex)")]
        end: Option<String>,

        #[arg(long, help = "Maximum rounds")]
        max_rounds: Option<usize>,
    },

    #[command(about = "Calculate key from seed and PIN")]
    Calc {
        #[arg(long, help = "32-bit seed in hex")]
        seed: String,

        #[arg(long, help = "16-bit security PIN/key in hex")]
        pin: String,
    },
}

#[derive(Args, Debug, Clone)]
pub struct PinCommands {
    #[command(subcommand)]
    pub command: PinSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum PinSubCommands {
    #[command(about = "Sniff PIN from CAN traffic")]
    Sniff {
        #[arg(long, default_value_t = 3000, help = "Capture duration (ms)")]
        duration_ms: u64,
    },

    #[command(about = "Calculate PIN recovery key")]
    Calc {
        #[arg(long, help = "4-char PIN (e.g. A7K2)")]
        pin: String,

        #[arg(long, help = "6-byte challenge payload in hex")]
        challenge: String,
    },
}

#[derive(Args, Debug, Clone)]
pub struct LexiaCommands {
    #[command(subcommand)]
    pub command: LexiaSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum LexiaSubCommands {
    #[command(about = "Inspect Lexia/Diagbox database file")]
    Inspect {
        #[arg(help = "Path to .dbz or .zcl file")]
        file: String,
    },
    #[command(about = "Search Lexia/Diagbox database")]
    Search {
        #[arg(help = "Path to .dbz or .zcl file")]
        file: String,
        #[arg(help = "Search query")]
        query: String,
        #[arg(long, default_value_t = 50)]
        limit: usize,
    },
}

#[derive(Args, Debug, Clone)]
pub struct SbCommands {
    #[command(subcommand)]
    pub command: SbSubCommands,
}

#[derive(Subcommand, Debug, Clone)]
pub enum SbSubCommands {
    #[command(about = "Initialize SB database")]
    Init {
        #[arg(long, help = "SQLite database path")]
        db: String,
        #[arg(long, help = "Load synthetic example dataset")]
        with_example: bool,
    },
    #[command(about = "Import dataset into SB database")]
    Import {
        #[arg(long, help = "SQLite database path")]
        db: String,
        #[arg(long, help = "Input dataset file (.json or .csv)")]
        file: String,
    },
    #[command(about = "Search SB database")]
    Search {
        #[arg(long, help = "SQLite database path")]
        db: String,
        #[arg(help = "FTS search query")]
        query: String,
        #[arg(long, default_value_t = 25)]
        limit: usize,
    },
    #[command(about = "Show SB database statistics")]
    Stats {
        #[arg(long, help = "SQLite database path")]
        db: String,
    },
}

#[cfg(test)]
mod tests {
    #[test]
    fn verify_cli() {
        use clap::CommandFactory;
        super::Cli::command().debug_assert();
    }
}