use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnownEcuAddress {
    pub id: String,
    pub name: String,
    pub family: String,
    pub tx_id: String,
    pub rx_id: String,
    pub bus: String,
    pub protocol: String,
    pub profile_hint: Option<String>,
    pub dtc_family: Option<String>,
}

fn ecu(
    id: &str,
    name: &str,
    family: &str,
    tx: &str,
    rx: &str,
    bus: &str,
    proto: &str,
    profile: Option<&str>,
    dtc: Option<&str>,
) -> KnownEcuAddress {
    KnownEcuAddress {
        id: id.to_string(),
        name: name.to_string(),
        family: family.to_string(),
        tx_id: tx.to_string(),
        rx_id: rx.to_string(),
        bus: bus.to_string(),
        protocol: proto.to_string(),
        profile_hint: profile.map(|s| s.to_string()),
        dtc_family: dtc.map(|s| s.to_string()),
    }
}

pub fn known_ecu_addresses() -> Vec<KnownEcuAddress> {
    vec![
        ecu("BSI2010", "Built-in Systems Interface (BSI)", "BMF", "752", "652", "DIAG", "uds", Some("BSI2010"), Some("BMF")),
        ecu("INJ_CMM", "Engine ECU (CMM)", "INJ", "6A8", "688", "DIAG", "uds", Some("INJ_UDS"), Some("INJ")),
        ecu("INJ_OBD", "Engine ECU (OBD CAN-IS)", "INJ", "7E0", "7E8", "IS", "uds", Some("INJ_UDS"), Some("INJ")),
        ecu("ABRASR_ESP", "ABS / ESP Stability Control", "ABRASR", "6AD", "68D", "DIAG", "uds", Some("ESP90"), Some("ABRASR")),
        ecu("BVA_GEARBOX", "Automatic Gearbox (BVA/EAT)", "BOITEVIT", "7E1", "7E9", "IS", "uds", Some("BVA_AM6_AT6_UDS"), Some("BOITEVIT")),
        ecu("AIRBAG", "Airbag / Restraints (SAC)", "AIRBAG", "6A5", "685", "DIAG", "uds", Some("SAC_AUTOLIV"), Some("AIRBAG")),
        ecu("DAE_UDS", "Electric Power Steering (UDS)", "DIRECTN", "755", "655", "DIAG", "uds", Some("DAE_UDS"), Some("DIRECTN")),
        ecu("DAE_BVH2", "Power Steering (KWP IS)", "DIRECTN", "6B5", "695", "IS", "kwp_is", Some("DAE_BVH2"), Some("DIRECTN")),
        ecu("COMBINE", "Instrument Cluster (CMB/CIROCCO)", "COMBINE", "75F", "65F", "DIAG", "uds", Some("COMBINE_UDS"), Some("COMBINE")),
        ecu("TELEMAT", "Telematic Unit (NAC/RCC/IVI)", "TELEMAT", "764", "664", "DIAG", "uds", Some("RCC"), Some("TELEMAT")),
        ecu("AUTORADIO", "Autoradio (RD4/RD45)", "AUTORADIO", "760", "660", "DIAG", "kwp_hab", Some("RD4"), Some("AUTORADIO")),
        ecu("MATT", "Matrix Display (MATT)", "MATT", "772", "672", "DIAG", "uds", Some("MATT2010"), Some("MATT")),
        ecu("EMF", "Multifunction Display (EMF)", "AFFICHEUR", "763", "663", "DIAG", "uds", Some("EMF_C_UDS_M3_M4_V4_9804494380"), Some("AFFICHEUR_LIN")),
        ecu("AAS", "Parking Aid (AAS)", "AAS", "75D", "65D", "DIAG", "uds", Some("AAS_UDS_G6"), Some("AAS")),
        ecu("CVM", "Multifunction Video Camera (CVM)", "CVM", "74A", "64A", "DIAG", "uds", Some("CVM3"), Some("CVM")),
        ecu("AVM", "Visiopark 360 Camera (AVM)", "AVM", "75B", "65B", "DIAG", "uds", Some("VP360"), Some("AVM")),
        ecu("ARTIV", "Front Radar (ARTIV)", "ARTIV", "751", "651", "DIAG", "uds", Some("ARTIV_UDS"), Some("ARTIV")),
        ecu("CLIM", "Air Conditioning (CLIM)", "CLIM", "742", "642", "DIAG", "uds", None, None),
        ecu("HDC_COM2008", "Steering Column Switch (COM2008)", "HDC", "74D", "64D", "DIAG", "uds", Some("COM2008P"), Some("HDC")),
        ecu("BECB", "Battery Charge Status Unit (BECB)", "BECB", "768", "668", "DIAG", "uds", Some("BECB_GEN2"), Some("BECB")),
        ecu("BSRF", "Autonomous Telematics Box (BSRF/BTA)", "MDS", "767", "667", "DIAG", "uds", Some("BSRF"), Some("MDS")),
        ecu("FMUX", "Multiplexed Control Panel (FMUX)", "FMUX", "74F", "64F", "DIAG", "uds", Some("FMUX"), Some("FMUX")),
        ecu("VTH", "Head-Up Display (VTH)", "VTH", "762", "662", "DIAG", "uds", Some("VTH2010"), Some("VTH")),
        ecu("E_VCU", "Electric Vehicle Control Unit (VCU)", "VCU", "7E2", "7EA", "IS", "uds", Some("E_VCU"), Some("VCU")),
        ecu("AVAS", "Acoustic Vehicle Alerting (AVAS)", "AVAS", "759", "659", "DIAG", "uds", Some("AVAS"), Some("AVAS")),
    ]
}