use crate::traits::ProtocolKind;
use psadiag_db::assets::AssetLocator;
use psadiag_db::csv_io::read_csv_snapshot;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct VirtualEcu {
    pub ecu_id: String,
    pub protocol: ProtocolKind,
    pub security_key: u16,
    pub zones: HashMap<String, String>,
    pub dtcs: Vec<String>,
    pub live_dids: HashMap<String, String>,
}

const SECURITY_KEYS: &[(&str, u16)] = &[
    ("752:652", 0xB4E0),
    ("6A8:688", 0x1234),
    ("764:664", 0xD91C),
    ("6B5:695", 0x2305),
    ("6AD:68D", 0x60A5),
    ("75F:65F", 0xFAFA),
    ("75D:65D", 0x1111),
    ("74A:64A", 0x2222),
    ("772:672", 0x3333),
    ("7E1:7E9", 0x4444),
];

fn security_key_for(ecu_id: &str) -> u16 {
    SECURITY_KEYS
        .iter()
        .find(|(key, _)| *key == ecu_id)
        .map(|(_, value)| *value)
        .unwrap_or(0x0000)
}

fn protocol_from_str(raw: &str) -> ProtocolKind {
    match raw.trim().to_ascii_lowercase().as_str() {
        "uds" => ProtocolKind::Uds,
        "kwp_is" | "kwp-is" | "kwp2000" => ProtocolKind::KwpIs,
        "kwp_hab" | "kwp-hab" => ProtocolKind::KwpHab,
        "psa2000" => ProtocolKind::Psa2000,
        "fiat_kwp" | "fiat-kwp" => ProtocolKind::FiatKwp,
        _ => ProtocolKind::Uds,
    }
}

fn load_csv_zones(path: &Path) -> HashMap<String, String> {
    let mut zones = HashMap::new();
    if let Ok(rows) = read_csv_snapshot(path) {
        for row in rows {
            let zone_id = row.zone_id.trim().to_uppercase();
            let value_hex = row.value_hex.trim().to_uppercase();
            if zone_id.is_empty() || value_hex.is_empty() {
                continue;
            }
            if value_hex.len() % 2 == 0 && value_hex.chars().all(|c| c.is_ascii_hexdigit()) {
                zones.insert(zone_id, value_hex);
            }
        }
    }
    zones
}

fn virtual_ecu(ecu_id: &str, protocol: ProtocolKind, security_key: u16) -> VirtualEcu {
    VirtualEcu {
        ecu_id: ecu_id.to_string(),
        protocol,
        security_key,
        zones: HashMap::new(),
        dtcs: Vec::new(),
        live_dids: HashMap::new(),
    }
}

pub fn load_virtual_ecus(assets_dir: Option<&PathBuf>) -> HashMap<String, VirtualEcu> {
    let mut ecus: HashMap<String, VirtualEcu> = HashMap::new();

    let root = AssetLocator::discover(assets_dir.map(|p| p.as_path())).ok();

    if let Some(root) = &root {
        let car_path = root.join("simu").join("car.json");
        if let Ok(content) = std::fs::read_to_string(&car_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(map) = json.as_object() {
                    for (ecu_key, spec) in map {
                        let ecu_id = ecu_key.trim().to_uppercase();
                        if !ecu_id.contains(':') {
                            continue;
                        }
                        let protocol =
                            protocol_from_str(spec.get("protocol").and_then(|v| v.as_str()).unwrap_or("uds"));
                        let security_key = security_key_for(&ecu_id);
                        let mut zones = HashMap::new();
                        if let Some(file) = spec.get("file").and_then(|v| v.as_str()) {
                            let relative = file.trim().trim_start_matches("./");
                            zones = load_csv_zones(&root.join(relative));
                        }
                        ecus.insert(
                            ecu_id.clone(),
                            VirtualEcu {
                                ecu_id,
                                protocol,
                                security_key,
                                zones,
                                dtcs: Vec::new(),
                                live_dids: HashMap::new(),
                            },
                        );
                    }
                }
            }
        }
    }

    let bsi = ecus
        .entry("752:652".to_string())
        .or_insert_with(|| virtual_ecu("752:652", ProtocolKind::Uds, 0xB4E0));
    bsi.live_dids
        .insert("F190".to_string(), "5646375334463553304557353132333435".to_string());
    bsi.live_dids.insert("DBA2".to_string(), "013880".to_string());
    bsi.live_dids
        .insert("2901".to_string(), "FD000000010101".to_string());
    bsi.live_dids.insert(
        "F080".to_string(),
        "9678477080000096784770800000000000000000010203".to_string(),
    );
    bsi.live_dids.insert(
        "F0FE".to_string(),
        "00000000061215061501010001150615FD02000001653270".to_string(),
    );
    bsi.live_dids.insert("D401".to_string(), "04EC".to_string());
    bsi.live_dids.insert("D402".to_string(), "44".to_string());
    bsi.live_dids.insert("D403".to_string(), "56".to_string());
    bsi.live_dids.insert("D404".to_string(), "78".to_string());
    bsi.live_dids.insert(
        "F081".to_string(),
        "9003000901388001DF5487090137E001".to_string(),
    );
    bsi.zones
        .entry("F080".to_string())
        .or_insert("9801234580".to_string());
    bsi.zones
        .entry("F0FE".to_string())
        .or_insert("000000000A0000000000000000000000000000000024051501".to_string());
    bsi.zones
        .entry("F18B".to_string())
        .or_insert("010203".to_string());
    bsi.zones
        .entry("F18C".to_string())
        .or_insert("3031323334".to_string());
    bsi.zones
        .entry("2901".to_string())
        .or_insert("0001020304".to_string());
    bsi.dtcs = vec![
        "90030009".to_string(),
        "D1488709".to_string(),
        "DF548709".to_string(),
        "DFA28709".to_string(),
        "DF238709".to_string(),
    ];

    let engine = ecus
        .entry("6A8:688".to_string())
        .or_insert_with(|| virtual_ecu("6A8:688", ProtocolKind::Uds, 0x1234));
    engine.live_dids
        .insert("F190".to_string(), "5646375341354653304557353132333435".to_string());
    engine.live_dids.insert(
        "F080".to_string(),
        "9806671980000098066719800000000000000000010203".to_string(),
    );
    engine.live_dids.insert(
        "F0FE".to_string(),
        "00000000030115061501020001150615FD02000001980667".to_string(),
    );
    engine.live_dids
        .insert("F18C".to_string(), "454443313743363030303031".to_string());
    engine.live_dids.insert("D001".to_string(), "0C80".to_string());
    engine.live_dids.insert("D002".to_string(), "82".to_string());
    engine.live_dids.insert("D003".to_string(), "00".to_string());
    engine.live_dids.insert("D004".to_string(), "41".to_string());
    engine.live_dids.insert("D005".to_string(), "26".to_string());
    engine.live_dids.insert("D006".to_string(), "0DAC".to_string());
    engine.live_dids.insert("D010".to_string(), "0078".to_string());
    engine.live_dids.insert("D011".to_string(), "000C".to_string());
    engine.live_dids.insert("D012".to_string(), "1E".to_string());
    engine.live_dids.insert("D021".to_string(), "001E".to_string());
    engine.live_dids.insert("D022".to_string(), "FFF2".to_string());
    engine.live_dids.insert("D023".to_string(), "000A".to_string());
    engine.live_dids.insert("D024".to_string(), "FFEC".to_string());
    engine.live_dids.insert("D025".to_string(), "0834".to_string());
    engine.live_dids.insert("D026".to_string(), "0820".to_string());
    engine.live_dids.insert("D027".to_string(), "50".to_string());
    engine.live_dids.insert("D028".to_string(), "4E".to_string());
    engine.live_dids.insert("D013".to_string(), "0190".to_string());
    engine.live_dids.insert("D014".to_string(), "16A8".to_string());
    engine.live_dids.insert("D015".to_string(), "0AF0".to_string());
    engine.live_dids.insert("D016".to_string(), "55".to_string());
    engine.dtcs = vec!["04010009".to_string(), "01151409".to_string()];

    let esp = ecus
        .entry("6AD:68D".to_string())
        .or_insert_with(|| virtual_ecu("6AD:68D", ProtocolKind::Uds, 0x60A5));
    esp.live_dids.insert("D501".to_string(), "0000".to_string());
    esp.live_dids.insert("D601".to_string(), "0000".to_string());
    esp.live_dids.insert("D602".to_string(), "0000".to_string());
    esp.live_dids.insert("D603".to_string(), "0000".to_string());
    esp.live_dids.insert("D604".to_string(), "0000".to_string());
    esp.dtcs = vec!["40350008".to_string()];

    let gearbox = ecus
        .entry("7E1:7E9".to_string())
        .or_insert_with(|| virtual_ecu("7E1:7E9", ProtocolKind::Uds, 0x4444));
    gearbox.live_dids.insert("D701".to_string(), "6E".to_string());
    gearbox.live_dids.insert("F080".to_string(), "9809876580".to_string());
    gearbox.live_dids.insert("F18C".to_string(), "4256413031".to_string());

    ecus
}
