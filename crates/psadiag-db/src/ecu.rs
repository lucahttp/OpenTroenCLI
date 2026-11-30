use crate::error::{DbError, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcuProfile {
    pub name: String,
    pub tx_id: String,
    pub rx_id: String,
    pub protocol: String,
    pub key_type: Option<String>,
    pub keys: Option<Keys>,
    pub coding: bool,
    pub errors: bool,
    pub dtc_lookup: Option<String>,
    pub lin_id: Option<String>,
    pub tabs: Vec<(String, String)>,
    pub zones: Vec<ZoneDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Keys {
    Single(String),
    Multi(HashMap<String, String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ZoneLength {
    Single(usize),
    Multi(Vec<usize>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnumOption {
    pub name: Option<String>,
    pub value: Option<u64>,
    pub mask: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldDef {
    pub id: Option<String>,
    pub name: String,
    pub byte: usize,
    pub r#type: Option<String>,
    pub form_type: String,
    pub mask: Option<String>,
    pub byte_range: Option<usize>,
    pub params: Option<Vec<EnumOption>>,
    pub zone_length: Option<ZoneLength>,
    pub available_logic: Option<String>,
    pub signed: Option<bool>,
    pub scale: Option<f64>,
    pub offset: Option<f64>,
    pub decimals: Option<u32>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub padding_byte: Option<u8>,
    pub read_only: bool,
    pub mileage: Option<bool>,
    pub string_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ZoneDef {
    pub zone_id: String,
    pub id: Option<String>,
    pub name: String,
    pub tab: String,
    pub read_only: bool,
    pub byte: usize,
    pub r#type: Option<String>,
    pub form_type: String,
    pub mask: Option<String>,
    pub byte_range: Option<usize>,
    pub params: Option<Vec<FieldDef>>,
    pub options: Option<Vec<EnumOption>>,
    pub zone_length: Option<ZoneLength>,
    pub available_logic: Option<String>,
    pub signed: Option<bool>,
    pub scale: Option<f64>,
    pub offset: Option<f64>,
    pub decimals: Option<u32>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub padding_byte: Option<u8>,
    pub string_type: Option<String>,
}

impl EcuProfile {
    pub fn load_from_file(path: &Path, assets_dir: Option<&Path>) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let mut json: serde_json::Value = serde_json::from_str(&content)?;
        let json_map = json.as_object_mut().ok_or_else(|| DbError::ZoneDecode("Root is not an object".into()))?;

        if let Some(include_path) = json_map.get("include_zone_object").and_then(|v| v.as_str()) {
            let include_path = include_path.trim_start_matches("./");
            let assets = assets_dir.unwrap_or_else(|| Path::new("."));
            let full_path = if Path::new(include_path).is_absolute() {
                PathBuf::from(include_path)
            } else {
                assets.join(include_path)
            };
            if full_path.exists() {
                let include_content = std::fs::read_to_string(&full_path)?;
                let include_json: serde_json::Value = serde_json::from_str(&include_content)?;
                if let Some(include_map) = include_json.as_object() {
                    if let Some(main_zones) = json_map.get_mut("zones").and_then(|z| z.as_object_mut()) {
                        for (k, v) in include_map {
                            main_zones.entry(k.clone()).or_insert(v.clone());
                        }
                    } else if let Some(main_zones) = json_map.get_mut("ecu").and_then(|z| z.as_object_mut()) {
                        for (k, v) in include_map {
                            main_zones.entry(k.clone()).or_insert(v.clone());
                        }
                    }
                }
            }
        }

        Self::expand_enum_refs(json_map);

        let name = Self::take_string(json_map, "name")?;
        let tx_id = Self::take_string(json_map, "tx_id")?;
        let rx_id = Self::take_string(json_map, "rx_id")?;
        let protocol = Self::take_string(json_map, "protocol")?;
        let key_type = Self::take_optional_string(json_map, "key_type");
        let keys = Self::parse_keys(json_map);
        let coding = Self::parse_bool_val(json_map.get("coding"));
        let errors = Self::parse_bool_val(json_map.get("errors"));
        let dtc_lookup = Self::take_optional_string(json_map, "dtc_lookup");
        let lin_id = Self::take_optional_string(json_map, "lin_id");
        let tabs = Self::parse_tabs(json_map);

        let zones = Self::parse_zones(json_map)?;

        Ok(EcuProfile {
            name,
            tx_id,
            rx_id,
            protocol,
            key_type,
            keys,
            coding,
            errors,
            dtc_lookup,
            lin_id,
            tabs,
            zones,
        })
    }

    fn take_string(map: &mut serde_json::Map<String, serde_json::Value>, key: &str) -> Result<String> {
        map.remove(key)
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .ok_or_else(|| DbError::ZoneDecode(format!("Missing or invalid {}", key)))
    }

    fn take_optional_string(map: &mut serde_json::Map<String, serde_json::Value>, key: &str) -> Option<String> {
        map.remove(key).and_then(|v| v.as_str().map(|s| s.to_string()))
    }

    fn parse_keys(map: &mut serde_json::Map<String, serde_json::Value>) -> Option<Keys> {
        map.remove("keys").map(|v| {
            if let Some(s) = v.as_str() {
                Keys::Single(s.to_string())
            } else if let Some(obj) = v.as_object() {
                let mut hm = HashMap::new();
                for (k, v) in obj {
                    if let Some(s) = v.as_str() {
                        hm.insert(k.clone(), s.to_string());
                    }
                }
                Keys::Multi(hm)
            } else {
                Keys::Single(String::new())
            }
        })
    }

    fn parse_bool_val(v: Option<&serde_json::Value>) -> bool {
        match v {
            Some(serde_json::Value::Bool(b)) => *b,
            Some(serde_json::Value::String(s)) => s.to_lowercase() == "true",
            _ => false,
        }
    }

    fn parse_tabs(map: &mut serde_json::Map<String, serde_json::Value>) -> Vec<(String, String)> {
        map.remove("tabs")
            .and_then(|v| v.as_object().map(|obj| {
                obj.iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                    .collect()
            }))
            .unwrap_or_default()
    }

    fn parse_zones(map: &mut serde_json::Map<String, serde_json::Value>) -> Result<Vec<ZoneDef>> {
        let zones_value = map.remove("zones").or_else(|| map.remove("ecu"));
        let zones_map = zones_value
            .and_then(|v| v.as_object().cloned())
            .ok_or_else(|| DbError::ZoneDecode("Missing zones or ecu object".into()))?;

        let mut zones = Vec::new();
        for (zone_id, zone_val) in zones_map {
            let zone_def = ZoneDef::from_json(&zone_id, &zone_val)?;
            zones.push(zone_def);
        }
        Ok(zones)
    }

    fn expand_enum_refs(json: &mut serde_json::Map<String, serde_json::Value>) {
        let enums = match json.get("enums").and_then(|e| e.as_object()) {
            Some(e) => e.clone(),
            None => return,
        };

        fn resolve(obj: &mut serde_json::Map<String, serde_json::Value>, enums: &serde_json::Map<String, serde_json::Value>) {
            if let Some(ref_val) = obj.get("params_ref").cloned() {
                if obj.get("params").is_none() {
                    if let Some(ref_str) = ref_val.as_str() {
                        if let Some(src) = enums.get(ref_str).and_then(|v| v.as_array()) {
                            obj.insert("params".to_string(), serde_json::Value::Array(src.clone()));
                        }
                    }
                }
            }
            for v in obj.values_mut() {
                if let Some(map) = v.as_object_mut() {
                    resolve(map, enums);
                } else if let Some(arr) = v.as_array_mut() {
                    for item in arr {
                        if let Some(map) = item.as_object_mut() {
                            resolve(map, enums);
                        }
                    }
                }
            }
        }

        if let Some(zones) = json.get_mut("zones").and_then(|z| z.as_object_mut()) {
            for (_, v) in zones {
                if let Some(map) = v.as_object_mut() {
                    resolve(map, &enums);
                }
            }
        }
        if let Some(ecu) = json.get_mut("ecu").and_then(|z| z.as_object_mut()) {
            for (_, v) in ecu {
                if let Some(map) = v.as_object_mut() {
                    resolve(map, &enums);
                }
            }
        }
    }

    pub fn default_key(&self) -> Option<&str> {
        match &self.keys {
            Some(Keys::Single(s)) if !s.is_empty() => Some(s),
            Some(Keys::Multi(m)) => m.values().next().map(|s| s.as_str()),
            _ => None,
        }
    }

    pub fn find_zone(&self, zone_id: &str) -> Option<&ZoneDef> {
        self.zones.iter().find(|z| z.zone_id.eq_ignore_ascii_case(zone_id))
    }
}

impl ZoneDef {
    fn from_json(zone_id: &str, val: &serde_json::Value) -> Result<Self> {
        let obj = val.as_object().ok_or_else(|| DbError::ZoneDecode("Zone is not an object".into()))?;

        let form_type = obj.get("form_type").and_then(|v| v.as_str()).unwrap_or("string").to_string();
        let tab = obj.get("tab").and_then(|v| v.as_str()).unwrap_or("unsorted").to_string();
        let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or(zone_id).to_string();
        let read_only = obj.get("read_only").and_then(|v| v.as_bool()).unwrap_or(false);
        let byte = obj.get("byte").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let r#type = obj.get("type").and_then(|v| v.as_str()).map(|s| s.to_string());
        let mask = obj.get("mask").and_then(|v| v.as_str()).map(|s| s.to_string());
        let byte_range = obj.get("byte_range").and_then(|v| v.as_u64()).map(|n| n as usize);
        let zone_length = Self::parse_zone_length(obj.get("zoneLength").or_else(|| obj.get("zone_length")));
        let available_logic = obj.get("available_logic").and_then(|v| v.as_str()).map(|s| s.to_string());
        let signed = obj.get("signed").and_then(|v| v.as_bool());
        let scale = obj.get("scale").and_then(|v| v.as_f64());
        let offset = obj.get("offset").and_then(|v| v.as_f64());
        let decimals = obj.get("decimals").and_then(|v| v.as_u64()).map(|n| n as u32);
        let min = obj.get("min").and_then(|v| v.as_f64());
        let max = obj.get("max").and_then(|v| v.as_f64());
        let padding_byte = obj.get("padding_byte").and_then(|v| v.as_u64()).map(|n| n as u8);
        let string_type = obj.get("string_type").and_then(|v| v.as_str()).map(|s| s.to_string());
        let id = obj.get("id").and_then(|v| v.as_str()).map(|s| s.to_string());

        let (params, options) = if form_type == "multi" {
            let params = Self::parse_multi_params(obj, read_only)?;
            (params, None)
        } else if form_type == "combobox" {
            let options = Self::parse_combobox_options(obj);
            (None, options)
        } else {
            (None, None)
        };

        Ok(ZoneDef {
            zone_id: zone_id.to_string(),
            id,
            name,
            tab,
            read_only,
            byte,
            r#type,
            form_type,
            mask,
            byte_range,
            params,
            options,
            zone_length,
            available_logic,
            signed,
            scale,
            offset,
            decimals,
            min,
            max,
            padding_byte,
            string_type,
        })
    }

    fn parse_zone_length(v: Option<&serde_json::Value>) -> Option<ZoneLength> {
        v.map(|val| {
            if let Some(n) = val.as_u64() {
                ZoneLength::Single(n as usize)
            } else if let Some(arr) = val.as_array() {
                ZoneLength::Multi(arr.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect())
            } else {
                ZoneLength::Single(1)
            }
        })
    }

    fn parse_multi_params(obj: &serde_json::Map<String, serde_json::Value>, zone_read_only: bool) -> Result<Option<Vec<FieldDef>>> {
        if let Some(params_arr) = obj.get("params").and_then(|v| v.as_array()) {
            let mut fields = Vec::new();
            for item in params_arr {
                if let Some(field) = FieldDef::from_json(item, zone_read_only)? {
                    fields.push(field);
                }
            }
            Ok(Some(fields))
        } else {
            let mut fields = Vec::new();
            let skip_keys: std::collections::HashSet<&str> = [
                "id", "tab", "name", "read_only", "byte", "type", "form_type",
                "mask", "byte_range", "params", "params_ref", "zoneLength",
                "zone_length", "available_logic", "extra_name", "name_original",
                "signed", "scale", "offset", "decimals", "min", "max", "padding_byte",
                "zone_id", "r#type", "options", "zoneLength"
            ].iter().cloned().collect();

            for (k, v) in obj {
                if skip_keys.contains(k.as_str()) {
                    continue;
                }
                if let Some(field) = FieldDef::from_json_with_id(k, v, zone_read_only)? {
                    fields.push(field);
                }
            }
            if fields.is_empty() {
                Ok(None)
            } else {
                Ok(Some(fields))
            }
        }
    }

    fn parse_combobox_options(obj: &serde_json::Map<String, serde_json::Value>) -> Option<Vec<EnumOption>> {
        obj.get("params").and_then(|v| v.as_array()).map(|arr| {
            arr.iter()
                .filter_map(EnumOption::from_json)
                .collect()
        })
    }
}

impl FieldDef {
    fn from_json(val: &serde_json::Value, zone_read_only: bool) -> Result<Option<Self>> {
        let obj = val.as_object().ok_or_else(|| DbError::ZoneDecode("Field is not an object".into()))?;
        if obj.get("name").is_none() {
            return Ok(None);
        }
        Self::parse_fields(obj, None, zone_read_only)
    }

    fn from_json_with_id(id: &str, val: &serde_json::Value, zone_read_only: bool) -> Result<Option<Self>> {
        let mut obj = val.as_object().ok_or_else(|| DbError::ZoneDecode("Field is not an object".into()))?.clone();
        if obj.get("name").is_none() {
            obj.insert("name".to_string(), serde_json::Value::String(id.to_string()));
        }
        Self::parse_fields(&obj, Some(id.to_string()), zone_read_only)
    }

    fn parse_fields(obj: &serde_json::Map<String, serde_json::Value>, id: Option<String>, zone_read_only: bool) -> Result<Option<Self>> {
        let form_type = obj.get("form_type").and_then(|v| v.as_str()).unwrap_or("string").to_string();
        let name = obj.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let byte = obj.get("byte").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let r#type = obj.get("type").and_then(|v| v.as_str()).map(|s| s.to_string());
        let mask = obj.get("mask").and_then(|v| v.as_str()).map(|s| s.to_string());
        let byte_range = obj.get("byte_range").and_then(|v| v.as_u64()).map(|n| n as usize);
        let zone_length = ZoneDef::parse_zone_length(obj.get("zoneLength").or_else(|| obj.get("zone_length")));
        let available_logic = obj.get("available_logic").and_then(|v| v.as_str()).map(|s| s.to_string());
        let signed = obj.get("signed").and_then(|v| v.as_bool());
        let scale = obj.get("scale").and_then(|v| v.as_f64());
        let offset = obj.get("offset").and_then(|v| v.as_f64());
        let decimals = obj.get("decimals").and_then(|v| v.as_u64()).map(|n| n as u32);
        let min = obj.get("min").and_then(|v| v.as_f64());
        let max = obj.get("max").and_then(|v| v.as_f64());
        let padding_byte = obj.get("padding_byte").and_then(|v| v.as_u64()).map(|n| n as u8);
        let mileage = obj.get("mileage").and_then(|v| v.as_bool());
        let string_type = obj.get("string_type").and_then(|v| v.as_str()).map(|s| s.to_string());
        let read_only = obj.get("read_only").and_then(|v| v.as_bool()).unwrap_or(zone_read_only);

        let params = if let Some(p) = obj.get("params").and_then(|v| v.as_array()) {
            let mut options = Vec::new();
            for item in p {
                if let Some(opt) = EnumOption::from_json(item) {
                    options.push(opt);
                }
            }
            Some(options)
        } else {
            None
        };

        Ok(Some(FieldDef {
            id,
            name,
            byte,
            r#type,
            form_type,
            mask,
            byte_range,
            params,
            zone_length,
            available_logic,
            signed,
            scale,
            offset,
            decimals,
            min,
            max,
            padding_byte,
            read_only,
            mileage,
            string_type,
        }))
    }
}

impl EnumOption {
    fn from_json(val: &serde_json::Value) -> Option<Self> {
        let obj = val.as_object()?;
        let name = obj.get("name").and_then(|v| v.as_str()).map(|s| s.to_string());
        let value = obj.get("value").and_then(|v| v.as_u64());
        let mask = obj.get("mask").and_then(|v| v.as_str()).map(|s| s.to_string());
        let label = obj.get("label").and_then(|v| v.as_str()).map(|s| s.to_string());
        Some(EnumOption { name, value, mask, label })
    }
}