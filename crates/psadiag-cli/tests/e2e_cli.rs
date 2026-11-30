use std::process::Command;
use tempfile::TempDir;
use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_psadiag");
const VALID_ECU: &str = "BSI2010";
const VALID_ZONE_ID: &str = "F080";
const VALID_ZONE_HEX: &str = "9801234580";
const VALID_DTC_CODE: &str = "B1003";
const VALID_VIN: &str = "VF7LC9HXC74123456";

fn run_cmd(args: &[&str]) -> (i32, String, String) {
    let mut cmd = Command::new(BIN);
    cmd.args(args);
    let output = cmd.output().expect("failed to execute psadiag");
    let status = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    (status, stdout, stderr)
}

fn run_cmd_with_stdin(args: &[&str], stdin: &str) -> (i32, String, String) {
    use std::io::Write;
    let mut cmd = Command::new(BIN);
    cmd.args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn().expect("failed to spawn psadiag");
    if let Some(mut stdin_handle) = child.stdin.take() {
        stdin_handle.write_all(stdin.as_bytes()).expect("write stdin");
    }
    let output = child.wait_with_output().expect("wait failed");
    let status = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    (status, stdout, stderr)
}

#[test]
fn test_help_and_subcommand_helps() {
    let (code, _, _) = run_cmd(&["--help"]);
    assert_eq!(code, 0, "--help should exit 0");

    let subcommands = [
        "ecu", "dtc", "zones", "live", "actia-probe", "lexia", "sb", "rpc",
        "scan", "vehicle", "vin", "routine", "actuator", "key", "pin", "raw", "report", "sniff", "reset", "flash", "connect", "doctor", "devices", "repl"
    ];
    for sub in subcommands {
        let (code, _, _) = run_cmd(&[sub, "--help"]);
        assert_eq!(code, 0, "{} --help should exit 0", sub);
    }
}

#[test]
fn test_doctor_devices_json_output() {
    let (code, _, _) = run_cmd(&["doctor"]);
    assert_eq!(code, 0, "doctor should exit 0");

    let (code, stdout, _) = run_cmd(&["devices", "-o", "json"]);
    assert_eq!(code, 0, "devices -o json should exit 0");
    let _: Value = serde_json::from_str(&stdout).expect("devices -o json should be valid JSON");
}

#[test]
fn test_actia_probe_json_output() {
    let (code, stdout, _) = run_cmd(&["actia-probe", "-o", "json"]);
    assert!(code == 0 || code == 3, "actia-probe should exit 0 (hardware) or 3 (no hardware), got {}", code);
    let v: Value = serde_json::from_str(&stdout).expect("actia-probe -o json should be valid JSON");
    assert!(v.get("found").is_some(), "output should contain 'found' field");
    assert!(v["found"].is_boolean(), "'found' should be boolean");
}

#[test]
fn test_ecu_commands_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "ecu", "list"]);
    assert_eq!(code, 0, "ecu list --transport sim should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "ecu", "search", "bsi"]);
    assert_eq!(code, 0, "ecu search bsi --transport sim should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "ecu", "info", VALID_ECU]);
    assert_eq!(code, 0, "ecu info --transport sim should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "ecu", "ident", "--ecu", VALID_ECU]);
    assert_eq!(code, 0, "ecu ident --ecu --transport sim should exit 0");
}

#[test]
fn test_vin_and_vehicle_with_sim() {
    let (code, _, _) = run_cmd(&["vin", VALID_VIN]);
    assert_eq!(code, 0, "vin should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "vehicle"]);
    assert_eq!(code, 0, "vehicle --transport sim should exit 0");
}

#[test]
fn test_scan_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "scan"]);
    assert_eq!(code, 0, "scan --transport sim should exit 0");
}

#[test]
fn test_dtc_commands_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "dtc", "read", "--ecu", VALID_ECU]);
    assert_eq!(code, 0, "dtc read --ecu --transport sim should exit 0");

    let (code, _, _) = run_cmd(&["dtc", "decode", "59020990030009"]);
    assert_eq!(code, 0, "dtc decode should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "dtc", "freeze-frame", "--ecu", VALID_ECU, "--code", VALID_DTC_CODE]);
    assert_eq!(code, 0, "dtc freeze-frame --ecu --code --transport sim should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "dtc", "bsi-log"]);
    assert_eq!(code, 0, "dtc bsi-log --transport sim should exit 0");
}

#[test]
fn test_dtc_clear_safety_gates_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "dtc", "clear", "--ecu", VALID_ECU]);
    assert_eq!(code, 5, "dtc clear without --yes/--dry-run should exit 5");

    let (code, _, _) = run_cmd(&["--transport", "sim", "dtc", "clear", "--ecu", VALID_ECU, "--dry-run"]);
    assert_eq!(code, 0, "dtc clear --dry-run should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "dtc", "clear", "--ecu", VALID_ECU, "--yes"]);
    assert_eq!(code, 0, "dtc clear --yes should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "dtc", "clear-all"]);
    assert_eq!(code, 5, "dtc clear-all without --yes/--dry-run should exit 5");

    let (code, _, _) = run_cmd(&["--transport", "sim", "dtc", "clear-all", "--dry-run"]);
    assert_eq!(code, 0, "dtc clear-all --dry-run should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "dtc", "clear-all", "--yes"]);
    assert!(code == 0 || code == 4, "dtc clear-all --yes should exit 0 or 4 (partial failures on non-responsive ECUs), got {}", code);
}

#[test]
fn test_zones_write_safety_gates_with_sim() {
    let set_arg = format!("{}={}", VALID_ZONE_ID, VALID_ZONE_HEX);
    let (code, _, _) = run_cmd(&["--transport", "sim", "zones", "write", "--ecu", VALID_ECU, "--set", &set_arg]);
    assert_eq!(code, 5, "zones write without --yes/--dry-run should exit 5");

    let (code, _, _) = run_cmd(&["--transport", "sim", "zones", "write", "--ecu", VALID_ECU, "--set", &set_arg, "--dry-run"]);
    assert_eq!(code, 0, "zones write --dry-run should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "zones", "write", "--ecu", VALID_ECU, "--set", &set_arg, "--yes"]);
    assert_ne!(code, 5, "zones write --yes should bypass safety gate (exit != 5), got {}", code);
}

#[test]
fn test_flash_write_safety_gates_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "flash", "write", "--ecu", VALID_ECU, "--file", "dummy.bin"]);
    assert_eq!(code, 5, "flash write without --i-know-what-i-am-doing/--dry-run should exit 5");

    let (code, _, _) = run_cmd(&["--transport", "sim", "flash", "write", "--ecu", VALID_ECU, "--file", "dummy.bin", "--dry-run"]);
    assert_eq!(code, 0, "flash write --dry-run should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "flash", "write", "--ecu", VALID_ECU, "--file", "dummy.bin", "--i-know-what-i-am-doing", "--yes"]);
    assert_ne!(code, 5, "flash write --i-know-what-i-am-doing --yes should bypass safety gate (exit != 5), got {}", code);
}

#[test]
fn test_actuator_run_safety_gates_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "actuator", "run", "--id", "fuel-pump"]);
    assert_eq!(code, 5, "actuator run without --yes/--dry-run should exit 5");

    let (code, _, _) = run_cmd(&["--transport", "sim", "actuator", "run", "--id", "fuel-pump", "--dry-run"]);
    assert_eq!(code, 0, "actuator run --dry-run should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "actuator", "run", "--id", "fuel-pump", "--yes"]);
    assert_eq!(code, 0, "actuator run --yes should exit 0");
}

#[test]
fn test_routine_run_safety_gates_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "routine", "run", "--id", "battery-register"]);
    assert_eq!(code, 5, "routine run without --yes/--dry-run should exit 5");

    let (code, _, _) = run_cmd(&["--transport", "sim", "routine", "run", "--id", "battery-register", "--dry-run"]);
    assert_eq!(code, 0, "routine run --dry-run should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "routine", "run", "--id", "battery-register", "--yes"]);
    assert_eq!(code, 0, "routine run --yes should exit 0");
}

#[test]
fn test_reset_ecu_safety_gates_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "reset", "ecu", "--ecu", VALID_ECU, "--type", "hard"]);
    assert_eq!(code, 5, "reset ecu without --yes/--dry-run should exit 5");

    let (code, _, _) = run_cmd(&["--transport", "sim", "reset", "ecu", "--ecu", VALID_ECU, "--type", "hard", "--dry-run"]);
    assert_eq!(code, 0, "reset ecu --dry-run should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "reset", "ecu", "--ecu", VALID_ECU, "--type", "hard", "--yes"]);
    assert_eq!(code, 0, "reset ecu --yes should exit 0");
}

#[test]
fn test_raw_destructive_safety_gates_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "raw", VALID_ECU, "14FFFF"]);
    assert_eq!(code, 5, "raw destructive command should exit 5 (backend safety check)");

    let (code, _, _) = run_cmd(&["--transport", "sim", "raw", VALID_ECU, "14FFFF", "--dry-run"]);
    assert_eq!(code, 5, "raw destructive with --dry-run should exit 5 (CLI doesn't check dry_run for raw, backend blocks)");

    let (code, _, _) = run_cmd(&["--transport", "sim", "raw", VALID_ECU, "14FFFF", "--yes"]);
    assert_eq!(code, 5, "raw destructive with --yes should exit 5 (CLI doesn't pass confirmed for raw, backend blocks)");
}

#[test]
fn test_zones_inspect_read_backup_diff_with_sim() {
    let tmp = TempDir::new().unwrap();
    let backup_path = tmp.path().join("backup.json");

    let (code, _, _) = run_cmd(&["--transport", "sim", "zones", "inspect", "--ecu", VALID_ECU]);
    assert_eq!(code, 0, "zones inspect --ecu --transport sim should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "zones", "read", "--ecu", VALID_ECU, "--all"]);
    assert_eq!(code, 0, "zones read --ecu --all --transport sim should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "zones", "backup", "--ecu", VALID_ECU, "--out", backup_path.to_str().unwrap()]);
    assert_eq!(code, 0, "zones backup --ecu --out should exit 0");
    assert!(backup_path.exists(), "backup file should be created");
    let backup_content = std::fs::read_to_string(&backup_path).unwrap();
    let _: Value = serde_json::from_str(&backup_content).expect("backup should be valid JSON");

    let (code, _, _) = run_cmd(&["zones", "diff", "--a", backup_path.to_str().unwrap(), "--b", backup_path.to_str().unwrap(), "--ecu", VALID_ECU]);
    assert_eq!(code, 0, "zones diff against backup should exit 0");
}

#[test]
fn test_live_commands_with_sim() {
    let (code, _, _) = run_cmd(&["--transport", "sim", "live", "list"]);
    assert_eq!(code, 0, "live list --transport sim should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "live", "once", "--ecu", VALID_ECU, "--param", "odometer,battery-voltage"]);
    assert_eq!(code, 0, "live once --ecu --param --transport sim should exit 0");

    let tmp = TempDir::new().unwrap();
    let csv_path = tmp.path().join("live.csv");
    let (code, _, _) = run_cmd(&["--transport", "sim", "live", "watch", "--ecu", VALID_ECU, "--param", "odometer", "--count", "2", "--out", csv_path.to_str().unwrap()]);
    assert_eq!(code, 0, "live watch --ecu --param --count --out --transport sim should exit 0");
    assert!(csv_path.exists(), "CSV output file should be created");
    let csv_content = std::fs::read_to_string(&csv_path).unwrap();
    assert!(!csv_content.trim().is_empty(), "CSV output should not be empty");
    assert!(csv_content.contains("timestamp_ms"), "CSV should have header");
}

#[test]
fn test_actuator_routine_key_pin_raw_report_with_sim() {
    let (code, _, _) = run_cmd(&["actuator", "list"]);
    assert_eq!(code, 0, "actuator list should exit 0");

    let (code, _, _) = run_cmd(&["routine", "list"]);
    assert_eq!(code, 0, "routine list should exit 0");

    let (code, _, _) = run_cmd(&["key", "calc", "--seed", "01020304", "--pin", "ABCD"]);
    assert_eq!(code, 0, "key calc --seed --pin should exit 0");

    let (code, _, _) = run_cmd(&["pin", "calc", "--pin", "A7K2", "--challenge", "010203040506"]);
    assert_eq!(code, 0, "pin calc --pin --challenge should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "pin", "sniff", "--duration-ms", "300"]);
    assert_eq!(code, 0, "pin sniff --duration-ms --transport sim should exit 0");

    let (code, _, _) = run_cmd(&["--transport", "sim", "raw", VALID_ECU, "1003"]);
    assert_eq!(code, 0, "raw --transport sim should exit 0");

    let tmp = TempDir::new().unwrap();
    let report_path = tmp.path().join("report.md");
    let (code, _, _) = run_cmd(&["--transport", "sim", "report", "--out", report_path.to_str().unwrap()]);
    assert_eq!(code, 0, "report --out --transport sim should exit 0");
    assert!(report_path.exists(), "report file should be created");
    let report_content = std::fs::read_to_string(&report_path).unwrap();
    assert!(!report_content.trim().is_empty(), "report should not be empty");
}

#[test]
fn test_lexia_inspect_search_synthetic_files() {
    let tmp = TempDir::new().unwrap();

    let dbz_path = tmp.path().join("test.dbz");
    let dbz_bytes = make_dbz_bytes(&["hello", "world", "café", "test entry"]);
    std::fs::write(&dbz_path, &dbz_bytes).unwrap();

    let (code, _, _) = run_cmd(&["lexia", "inspect", dbz_path.to_str().unwrap()]);
    assert_eq!(code, 0, "lexia inspect .dbz should exit 0");

    let (code, _, _) = run_cmd(&["lexia", "search", dbz_path.to_str().unwrap(), "café"]);
    assert_eq!(code, 0, "lexia search .dbz should exit 0");

    let zcl_path = tmp.path().join("test.zcl");
    let zcl_bytes = make_zcl_bytes(&["hello", "world", "café", "test entry"]);
    std::fs::write(&zcl_path, &zcl_bytes).unwrap();

    let (code, _, _) = run_cmd(&["lexia", "inspect", zcl_path.to_str().unwrap()]);
    assert_eq!(code, 0, "lexia inspect .zcl should exit 0");

    let (code, _, _) = run_cmd(&["lexia", "search", zcl_path.to_str().unwrap(), "café"]);
    assert_eq!(code, 0, "lexia search .zcl should exit 0");
}

#[test]
fn test_sb_init_stats_search() {
    let tmp = TempDir::new().unwrap();
    let db_path = tmp.path().join("sb.sqlite");

    let (code, _, _) = run_cmd(&["sb", "init", "--db", db_path.to_str().unwrap(), "--with-example"]);
    assert_eq!(code, 0, "sb init --db --with-example should exit 0");

    let (code, _, _) = run_cmd(&["sb", "stats", "--db", db_path.to_str().unwrap()]);
    assert_eq!(code, 0, "sb stats --db should exit 0");

    let (code, _, _) = run_cmd(&["sb", "search", "--db", db_path.to_str().unwrap(), "test"]);
    assert_eq!(code, 0, "sb search --db query should exit 0");
}

#[test]
fn test_rpc_ndjson_pipe() {
    let stdin = r#"{"id": "1", "method": "ping"}"#;
    let (code, stdout, _) = run_cmd_with_stdin(&["rpc"], stdin);
    assert_eq!(code, 0, "rpc with ping should exit 0");
    let lines: Vec<&str> = stdout.trim().split('\n').collect();
    assert!(!lines.is_empty(), "should have output");
    let resp: Value = serde_json::from_str(lines.last().unwrap()).expect("last line should be valid JSON");
    assert_eq!(resp["id"], "1", "response id should match request id");

    let stdin = r#"{"id": "2", "method": "discover_devices", "params": {}}"#;
    let (code, stdout, _) = run_cmd_with_stdin(&["rpc"], stdin);
    assert_eq!(code, 0, "rpc with discover_devices should exit 0");
    let lines: Vec<&str> = stdout.trim().split('\n').collect();
    assert!(!lines.is_empty(), "should have output");
    let resp: Value = serde_json::from_str(lines.last().unwrap()).expect("last line should be valid JSON");
    assert_eq!(resp["id"], "2", "response id should match request id");
}

fn make_dbz_bytes(strings: &[&str]) -> Vec<u8> {
    let record_count = strings.len() as u32;
    let index_start = 100u32;
    let index_size = record_count * 4;
    let data_start = index_start + index_size;

    let mut offsets = Vec::new();
    let mut data_blob = Vec::new();
    let mut current_offset = data_start;

    for s in strings {
        offsets.push(current_offset);
        let encoded = encode_cp1252(s);
        data_blob.extend_from_slice(&encoded);
        data_blob.push(0);
        current_offset += (encoded.len() + 1) as u32;
    }

    let mut buf = Vec::new();
    buf.extend_from_slice(&[0x42, 0x13, 0x42, 0x13]);
    buf.extend_from_slice(&index_start.to_le_bytes());
    buf.extend_from_slice(&data_start.to_le_bytes());
    buf.extend_from_slice(&record_count.to_le_bytes());
    buf.resize(100, 0);

    for off in offsets {
        buf.extend_from_slice(&off.to_le_bytes());
    }

    buf.extend_from_slice(&data_blob);
    buf
}

fn make_zcl_bytes(strings: &[&str]) -> Vec<u8> {
    let record_count = strings.len() as u32;
    let data_start = 108 + record_count * 4;

    let mut offsets = Vec::new();
    let mut data_blob = Vec::new();
    let mut current_offset = data_start;

    for s in strings {
        offsets.push(current_offset);
        let encoded = encode_cp1252(s);
        data_blob.extend_from_slice(&encoded);
        data_blob.push(0);
        current_offset += (encoded.len() + 1) as u32;
    }

    let mut buf = Vec::new();
    buf.extend_from_slice(&[0x31, 0x42, 0x31, 0x42]);
    buf.extend_from_slice(&108u32.to_le_bytes());
    buf.extend_from_slice(&data_start.to_le_bytes());
    buf.extend_from_slice(&record_count.to_le_bytes());
    buf.resize(108, 0);
    buf[100..108].copy_from_slice(b"CITTA=0\n");

    for off in offsets {
        buf.extend_from_slice(&off.to_le_bytes());
    }

    buf.extend_from_slice(&data_blob);
    buf
}

fn encode_cp1252(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| match c {
            '\u{20AC}' => 0x80,
            '\u{201A}' => 0x82,
            '\u{0192}' => 0x83,
            '\u{201E}' => 0x84,
            '\u{2026}' => 0x85,
            '\u{2020}' => 0x86,
            '\u{2021}' => 0x87,
            '\u{02C6}' => 0x88,
            '\u{2030}' => 0x89,
            '\u{0160}' => 0x8A,
            '\u{2039}' => 0x8B,
            '\u{0152}' => 0x8C,
            '\u{017D}' => 0x8E,
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201C}' => 0x93,
            '\u{201D}' => 0x94,
            '\u{2022}' => 0x95,
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            '\u{02DC}' => 0x98,
            '\u{2122}' => 0x99,
            '\u{0161}' => 0x9A,
            '\u{203A}' => 0x9B,
            '\u{0153}' => 0x9C,
            '\u{017E}' => 0x9E,
            '\u{0178}' => 0x9F,
            c if c as u32 <= 0xFF => c as u8,
            _ => b'?',
        })
        .collect()
}