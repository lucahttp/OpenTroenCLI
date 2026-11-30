use crate::ecu::{EnumOption, ZoneDef};
use crate::error::{DbError, Result};
use crate::zone_decode::{bytes_to_hex, hex_to_bytes, mask_info, read_be_u64};

fn parse_bool(s: &str) -> Result<bool> {
    let s = s.trim().to_lowercase();
    match s.as_str() {
        "true" | "1" | "on" | "yes" => Ok(true),
        "false" | "0" | "off" | "no" => Ok(false),
        _ => Err(DbError::ZoneEncode(format!("Invalid boolean value: {}", s))),
    }
}

fn match_option(options: &[EnumOption], val: &str) -> Result<u64> {
    let val = val.trim();
    let val_lower = val.to_lowercase();

    for opt in options {
        if let Some(name) = &opt.name {
            if name.eq_ignore_ascii_case(val) {
                return Ok(opt.value.unwrap_or(0));
            }
        }
        if let Some(mask) = &opt.mask {
            if mask.eq_ignore_ascii_case(&val_lower) {
                return Ok(opt.value.unwrap_or(0));
            }
        }
        if let Some(value) = opt.value {
            let hex_val = format!("{:X}", value);
            if hex_val.eq_ignore_ascii_case(val) || format!("0x{:X}", value).eq_ignore_ascii_case(val) {
                return Ok(value);
            }
        }
    }

    if let Some(hex) = val.strip_prefix("0x").or_else(|| val.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).map_err(|_| DbError::ZoneEncode(format!("Invalid hex value: {}", val)))
    } else {
        val.parse::<u64>().map_err(|_| DbError::ZoneEncode(format!("Invalid integer value: {}", val)))
    }
}

fn write_be_u64(slice: &mut [u8], val: u64) {
    for (i, byte) in slice.iter_mut().rev().enumerate() {
        *byte = ((val >> (i * 8)) & 0xFF) as u8;
    }
}

pub fn encode_zone_field(zone: &ZoneDef, current_raw_hex: &str, field_selector: &str, new_value: &str) -> Result<String> {
    if zone.read_only {
        return Err(DbError::ZoneEncode(format!("Zone {} is read-only", zone.zone_id)));
    }

    if zone.form_type != "multi" {
        match zone.form_type.as_str() {
            "checkbox" => {
                let checked = parse_bool(new_value)?;
                Ok(if checked { "01".to_string() } else { "00".to_string() })
            }
            "combobox" => {
                let options = zone.options.as_deref().unwrap_or(&[]);
                let code = match_option(options, new_value)?;
                Ok(format!("{:02X}", code))
            }
            "string" => {
                match zone.r#type.as_deref() {
                    Some("string_ascii") => {
                        if !new_value.is_ascii() {
                            return Err(DbError::ZoneEncode("String contains non-ASCII characters".into()));
                        }
                        let mut bytes = new_value.as_bytes().to_vec();
                        let range = zone.byte_range.unwrap_or(bytes.len());
                        if bytes.len() > range {
                            return Err(DbError::ZoneEncode("String too long for zone".into()));
                        }
                        let padding_byte = zone.padding_byte.unwrap_or(0x00);
                        bytes.resize(range, padding_byte);
                        Ok(bytes_to_hex(&bytes))
                    }
                    Some("int") => {
                        let val: u64 = new_value.parse().map_err(|_| DbError::ZoneEncode(format!("Invalid integer: {}", new_value)))?;
                        Ok(format!("{:02X}", val))
                    }
                    _ => {
                        let bytes = hex_to_bytes(new_value).ok_or_else(|| DbError::InvalidHex(new_value.into()))?;
                        Ok(bytes_to_hex(&bytes).to_uppercase())
                    }
                }
            }
            _ => Err(DbError::ZoneEncode(format!("Unknown form_type: {}", zone.form_type))),
        }
    } else {
        let mut bytes = hex_to_bytes(current_raw_hex).ok_or_else(|| DbError::InvalidHex(current_raw_hex.into()))?;

        let params = zone.params.as_deref().unwrap_or(&[]);
        let field = params.iter().find(|f| {
            f.id.as_deref().is_some_and(|i| i.eq_ignore_ascii_case(field_selector))
                || f.name.eq_ignore_ascii_case(field_selector)
        }).ok_or_else(|| DbError::FieldNotFound(field_selector.into()))?;

        if field.read_only {
            return Err(DbError::ZoneEncode(format!("Field {} is read-only", field_selector)));
        }

        let form_type = field.form_type.as_str();

        match form_type {
            "checkbox" => {
                let mask_str = field.mask.as_deref().unwrap_or("01");
                let Some((mask, _)) = mask_info(mask_str) else {
                    return Err(DbError::ZoneEncode("Invalid mask".into()));
                };
                if field.byte >= bytes.len() {
                    return Err(DbError::ZoneEncode("Field byte index out of bounds".into()));
                }
                let checked = parse_bool(new_value)?;
                let active_high = field.available_logic.as_deref() == Some("active_high");
                let set_bit = if active_high { checked } else { !checked };
                if set_bit {
                    bytes[field.byte] |= mask as u8;
                } else {
                    bytes[field.byte] &= !(mask as u8);
                }
                Ok(bytes_to_hex(&bytes))
            }
            "combobox" => {
                let mask_str = field.mask.as_deref().unwrap_or("FF");
                let Some((mask, size)) = mask_info(mask_str) else {
                    return Err(DbError::ZoneEncode("Invalid mask".into()));
                };
                if field.byte + size > bytes.len() {
                    return Err(DbError::ZoneEncode("Field byte range out of bounds".into()));
                }
                let options = field.params.as_deref().unwrap_or(&[]);
                let code = match_option(options, new_value)?;
                let word = (read_be_u64(&bytes[field.byte..field.byte + size]) & !mask) | (code & mask);
                write_be_u64(&mut bytes[field.byte..field.byte + size], word);
                Ok(bytes_to_hex(&bytes))
            }
            _ => {
                if let Some(m) = &field.mask {
                    let Some((mask, size)) = mask_info(m) else {
                        return Err(DbError::ZoneEncode("Invalid mask".into()));
                    };
                    let shift = mask.trailing_zeros();
                    let bits = (mask >> shift).count_ones();

                    let code: i64 = if let Some(scale) = field.scale {
                        let v: f64 = new_value.parse().map_err(|_| DbError::ZoneEncode(format!("Invalid float: {}", new_value)))?;
                        if let Some(min) = field.min {
                            if v < min {
                                return Err(DbError::ZoneEncode("Value below minimum".into()));
                            }
                        }
                        if let Some(max) = field.max {
                            if v > max {
                                return Err(DbError::ZoneEncode("Value above maximum".into()));
                            }
                        }
                        let offset = field.offset.unwrap_or(0.0);
                        ((v - offset) / scale).round() as i64
                    } else {
                        new_value.parse().map_err(|_| DbError::ZoneEncode(format!("Invalid integer: {}", new_value)))?
                    };

                    let max_val = (1u64.checked_shl(bits).unwrap_or(0)).wrapping_sub(1);
                    let raw_bits = (code as u64) & max_val;

                    if field.byte + size > bytes.len() {
                        return Err(DbError::ZoneEncode("Field byte range out of bounds".into()));
                    }
                    let slice = &mut bytes[field.byte..field.byte + size];
                    let word = (read_be_u64(slice) & !mask) | ((raw_bits << shift) & mask);
                    write_be_u64(slice, word);
                    Ok(bytes_to_hex(&bytes))
                } else if let Some(range) = field.byte_range {
                    if field.byte + range > bytes.len() {
                        return Err(DbError::ZoneEncode("Field byte range out of bounds".into()));
                    }
                    match field.r#type.as_deref() {
                        Some("string_ascii") => {
                            if !new_value.is_ascii() {
                                return Err(DbError::ZoneEncode("String contains non-ASCII characters".into()));
                            }
                            if new_value.len() > range {
                                return Err(DbError::ZoneEncode("String too long for field".into()));
                            }
                            let padding_byte = field.padding_byte.unwrap_or(0x00);
                            let mut buf = new_value.as_bytes().to_vec();
                            buf.resize(range, padding_byte);
                            bytes[field.byte..field.byte + range].copy_from_slice(&buf);
                            Ok(bytes_to_hex(&bytes))
                        }
                        _ => {
                            let val_bytes = hex_to_bytes(new_value).ok_or_else(|| DbError::InvalidHex(new_value.into()))?;
                            if val_bytes.len() != range {
                                return Err(DbError::ZoneEncode(format!("Hex length {} does not match field range {}", val_bytes.len(), range)));
                            }
                            bytes[field.byte..field.byte + range].copy_from_slice(&val_bytes);
                            Ok(bytes_to_hex(&bytes))
                        }
                    }
                } else {
                    Err(DbError::ZoneEncode("Field has no mask or byte_range".into()))
                }
            }
        }
    }
}