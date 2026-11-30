use crate::catalog::DiagnosticDb;
use crate::ecu::{EnumOption, ZoneDef, ZoneLength};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ZoneStatus {
    Ok,
    NoResponse,
    Error(String),
    IntegrityError,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value")]
pub enum DecodedValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    Enum { code: u64, label: String },
    RawHex(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecodedField {
    pub id: Option<String>,
    pub name: String,
    pub form_type: String,
    pub byte: usize,
    pub bit_mask: Option<String>,
    pub raw_hex: String,
    pub display_value: String,
    pub value: DecodedValue,
    pub options: Vec<EnumOption>,
    pub read_only: bool,
    pub active: bool,
    pub integrity_ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecodedZone {
    pub zone_id: String,
    pub name: String,
    pub tab: String,
    pub raw_hex: String,
    pub read_only: bool,
    pub status: ZoneStatus,
    pub display_value: String,
    pub value: Option<DecodedValue>,
    pub fields: Vec<DecodedField>,
    pub integrity_ok: bool,
}

pub(crate) fn hex_to_bytes(hex: &str) -> Option<Vec<u8>> {
    let hex = hex.trim();
    if hex.is_empty() || hex.len() % 2 != 0 {
        return None;
    }
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).ok())
        .collect()
}

pub(crate) fn bytes_to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02X}", b)).collect()
}

pub(crate) fn option_code(opt: &EnumOption) -> Option<u64> {
    if let Some(mask) = &opt.mask {
        u64::from_str_radix(mask, 2).ok()
    } else {
        opt.value
    }
}

pub(crate) fn mask_info(mask_str: &str) -> Option<(u64, usize)> {
    let mask = u64::from_str_radix(mask_str, 16).ok()?;
    let bits = 64 - mask.leading_zeros();
    let byte_size = ((bits as usize + 7) / 8).max(1);
    Some((mask, byte_size))
}

pub(crate) fn read_be_u64(slice: &[u8]) -> u64 {
    let mut val = 0u64;
    for &b in slice {
        val = (val << 8) | b as u64;
    }
    val
}

fn is_no_response(s: &str) -> bool {
    matches!(
        s.to_lowercase().as_str(),
        "disabled" | "no response" | "request out of range" | "unknown error" | "timeout"
    )
}

fn decode_ascii(bytes: &[u8], padding_byte: Option<u8>) -> String {
    let pad = padding_byte.unwrap_or(0);
    String::from_utf8_lossy(bytes)
        .trim_end_matches(|c: char| c == '\0' || c == ' ' || c as u8 == pad)
        .to_string()
}

fn decode_date(bytes: &[u8]) -> String {
    if bytes.len() >= 3 {
        format!(
            "{:02X}.{:02X}.{:02X}",
            bytes[0], bytes[1], bytes[2]
        )
    } else {
        bytes_to_hex(bytes)
    }
}

fn decode_zi_cal(bytes: &[u8], db: Option<&DiagnosticDb>) -> String {
    if bytes.len() >= 2 && bytes[0] == 0x96 && bytes[1] == 0x80 {
        if let Some(db) = db {
            if let Some(cal) = db.calibration_types.get(&bytes_to_hex(&bytes[2..])) {
                return cal.clone();
            }
        }
    }
    bytes_to_hex(bytes)
}

fn decode_zi_tool(bytes: &[u8], db: Option<&DiagnosticDb>) -> String {
    if let Some(db) = db {
        if let Some(tool) = db.tool_types.get(&bytes_to_hex(bytes)) {
            return tool.clone();
        }
    }
    bytes_to_hex(bytes)
}

fn decode_zi_sup(bytes: &[u8], db: Option<&DiagnosticDb>) -> String {
    if let Some(db) = db {
        if let Some(sup) = db.ecu_suppliers.get(&bytes_to_hex(bytes)) {
            return sup.clone();
        }
    }
    bytes_to_hex(bytes)
}

pub fn decode_zone(zone: &ZoneDef, raw_hex: &str, db: Option<&DiagnosticDb>) -> DecodedZone {
    let raw_hex = raw_hex.trim();
    let mut fields = Vec::new();
    let (status, bytes) = if raw_hex.is_empty() || is_no_response(raw_hex) {
        (ZoneStatus::NoResponse, None)
    } else if raw_hex.starts_with("Error:") {
        (ZoneStatus::Error(raw_hex.to_string()), None)
    } else {
        match hex_to_bytes(raw_hex) {
            Some(b) => (ZoneStatus::Ok, Some(b)),
            None => (ZoneStatus::IntegrityError, None),
        }
    };

    let mut integrity_ok = true;
    let mut display_value = String::new();
    let mut value = None;

    if let Some(bytes) = &bytes {
        if zone.form_type == "multi" {
            let params = zone.params.as_deref().unwrap_or(&[]);
            for field in params {
                let byte = field.byte;
                let bit_mask = field.mask.clone();
                let field_integrity = true;
                let mut active = true;
                let mut field_display = String::new();
                let mut field_value = DecodedValue::RawHex(String::new());

                if let Some(zl) = &field.zone_length {
                    let expected = match zl {
                        ZoneLength::Single(n) => *n as usize,
                        ZoneLength::Multi(v) => *v.iter().max().unwrap_or(&0) as usize,
                    };
                    if bytes.len() != expected {
                        active = false;
                    }
                }

                match field.form_type.as_str() {
                    "checkbox" => {
                        if byte < bytes.len() {
                            let m = u8::from_str_radix(&bit_mask.as_deref().unwrap_or("FF"), 16).unwrap_or(0xFF);
                            let b = bytes[byte];
                            let active_high = field.available_logic.as_deref() == Some("active_high");
                            let checked = if active_high { (b & m) != 0 } else { (b & m) == 0 };
                            field_display = if checked { "1" } else { "0" }.to_string();
                            field_value = DecodedValue::Bool(checked);
                        }
                    }
                    "combobox" => {
                        if let Some((mask, sz)) = bit_mask.as_ref().and_then(|m| mask_info(m)) {
                            if byte + sz <= bytes.len() {
                                let word = read_be_u64(&bytes[byte..byte + sz]) & mask;
                                let mut label = format!("** 0x{:02X}", word);
                                if let Some(opts) = &field.params {
                                    for opt in opts {
                                        if let Some(code) = option_code(opt) {
                                            if code == word {
                                                label = opt.label.clone().unwrap_or(label);
                                                break;
                                            }
                                        }
                                    }
                                }
                                field_display = label.clone();
                                field_value = DecodedValue::Enum { code: word, label };
                            }
                        }
                    }
                    "string" => {
                        if let Some(mask) = &bit_mask {
                            if let Some((mask_val, sz)) = mask_info(mask) {
                                if byte + sz <= bytes.len() {
                                    let word = read_be_u64(&bytes[byte..byte + sz]);
                                    let shift = mask_val.trailing_zeros() as u64;
                                    let code = (word & mask_val) >> shift;
                                    let mut val = code as i64;
                                    if field.signed == Some(true) {
                                        let bits = (mask_val >> shift).count_ones();
                                        if (code >> (bits - 1)) & 1 == 1 {
                                            val = val - (1i64 << bits);
                                        }
                                    }
                                    if let Some(scale) = field.scale {
                                        let offset = field.offset.unwrap_or(0.0);
                                        let decimals = field.decimals.unwrap_or(0) as usize;
                                        let fval = (val as f64) * scale + offset;
                                        field_display = format!("{:.decimals$}", fval);
                                        field_value = DecodedValue::Float(fval);
                                    } else if field.mileage == Some(true) {
                                        let fval = val as f64 / 10.0;
                                        field_display = format!("{:.1}", fval);
                                        field_value = DecodedValue::Float(fval);
                                    } else {
                                        field_display = val.to_string();
                                        field_value = DecodedValue::Int(val);
                                    }
                                }
                            }
                        } else if let Some(range) = field.byte_range {
                            if byte + range <= bytes.len() {
                                let slice = &bytes[byte..byte + range];
                                match field.string_type.as_deref() {
                                    Some("string_ascii") => {
                                        field_display = decode_ascii(slice, field.padding_byte);
                                        field_value = DecodedValue::Text(field_display.clone());
                                    }
                                    Some("string_date") => {
                                        field_display = decode_date(slice);
                                        field_value = DecodedValue::Text(field_display.clone());
                                    }
                                    Some("zi_cal") => {
                                        field_display = decode_zi_cal(slice, db);
                                        field_value = DecodedValue::Text(field_display.clone());
                                    }
                                    Some("zi_tool") => {
                                        field_display = decode_zi_tool(slice, db);
                                        field_value = DecodedValue::Text(field_display.clone());
                                    }
                                    Some("zi_sup") => {
                                        field_display = decode_zi_sup(slice, db);
                                        field_value = DecodedValue::Text(field_display.clone());
                                    }
                                    _ => {
                                        field_display = bytes_to_hex(slice);
                                        field_value = DecodedValue::RawHex(field_display.clone());
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }

                if !active {
                    integrity_ok = false;
                }

                let field_options = field.params.clone().unwrap_or_default();
                fields.push(DecodedField {
                    id: field.id.clone(),
                    name: field.name.clone(),
                    form_type: field.form_type.clone(),
                    byte,
                    bit_mask,
                    raw_hex: bytes_to_hex(bytes),
                    display_value: field_display,
                    value: field_value,
                    options: field_options,
                    read_only: field.read_only,
                    active,
                    integrity_ok: field_integrity,
                });
            }

            if !fields.is_empty() {
                display_value = fields.iter().map(|f| f.display_value.clone()).collect::<Vec<_>>().join(", ");
            }
        } else {
            match zone.form_type.as_str() {
                "checkbox" => {
                    if let Some(b) = bytes.first() {
                        let val = *b != 0;
                        display_value = if val { "1" } else { "0" }.to_string();
                        value = Some(DecodedValue::Bool(val));
                    }
                }
                "combobox" => {
                    if let Some(b) = bytes.first() {
                        let code = *b as u64;
                        let mut label = format!("** 0x{:02X}", code);
                        if let Some(opts) = &zone.options {
                            for opt in opts {
                                if let Some(opt_code) = option_code(opt) {
                                    if opt_code == code {
                                        label = opt.label.clone().unwrap_or(label);
                                        break;
                                    }
                                }
                            }
                        }
                        display_value = label.clone();
                        value = Some(DecodedValue::Enum { code, label });
                    }
                }
                "string" => {
                    match zone.string_type.as_deref() {
                        Some("string_ascii") => {
                            display_value = decode_ascii(bytes, zone.padding_byte);
                            value = Some(DecodedValue::Text(display_value.clone()));
                        }
                        Some("string_date") => {
                            display_value = decode_date(bytes);
                            value = Some(DecodedValue::Text(display_value.clone()));
                        }
                        Some("mileage") => {
                            let val = read_be_u64(bytes) as f64 / 10.0;
                            display_value = format!("{:.1}", val);
                            value = Some(DecodedValue::Float(val));
                        }
                        Some("int") => {
                            let val = read_be_u64(bytes) as i64;
                            display_value = val.to_string();
                            value = Some(DecodedValue::Int(val));
                        }
                        _ => {
                            display_value = bytes_to_hex(bytes);
                            value = Some(DecodedValue::RawHex(display_value.clone()));
                        }
                    }
                }
                _ => {
                    display_value = bytes_to_hex(bytes);
                    value = Some(DecodedValue::RawHex(display_value.clone()));
                }
            }
        }
    }

    DecodedZone {
        // The zone identifier is the key of the `zones` object in the ECU
        // profile (for example `F190`), because that is what
        // `EcuProfile::find_zone` matches against and therefore what a
        // `zones write` needs. The `id` field of the zone body is a
        // human-facing label of the zone group (`Gauging_Group_Data_List`)
        // and is not a valid key.
        zone_id: zone.zone_id.clone(),
        name: zone.name.clone(),
        tab: zone.tab.clone(),
        raw_hex: raw_hex.to_string(),
        read_only: zone.read_only,
        status,
        display_value,
        value,
        fields,
        integrity_ok,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecu::ZoneDef;

    fn zone(id: Option<&str>, key: &str) -> ZoneDef {
        ZoneDef {
            zone_id: key.to_string(),
            id: id.map(|s| s.to_string()),
            name: "Gauging".to_string(),
            tab: "unsorted".to_string(),
            read_only: false,
            byte: 0,
            r#type: None,
            form_type: "string".to_string(),
            mask: None,
            byte_range: None,
            params: None,
            options: None,
            zone_length: None,
            available_logic: None,
            signed: None,
            scale: None,
            offset: None,
            decimals: None,
            min: None,
            max: None,
            padding_byte: None,
            string_type: None,
        }
    }

    /// The identifier exposed by a decoded zone must be the key of the ECU
    /// profile (`2100`), not the `id` label of the zone body
    /// (`Gauging_Group_Data_List`). Only the key can be fed back into
    /// `zones write`, because that is what `EcuProfile::find_zone` matches.
    #[test]
    fn the_decoded_zone_id_is_the_profile_key() {
        let decoded = decode_zone(&zone(Some("Gauging_Group_Data_List"), "2100"), "00", None);
        assert_eq!(decoded.zone_id, "2100");
    }

    /// A zone body without an `id` must still expose its profile key.
    #[test]
    fn the_decoded_zone_id_falls_back_to_the_profile_key() {
        let decoded = decode_zone(&zone(None, "F190"), "00", None);
        assert_eq!(decoded.zone_id, "F190");
    }
}