use crate::error::ProtoError;

pub const PSA_WMI_TABLE: &[(&str, &str)] = &[
    ("VF1", "Renault"),
    ("VF2", "Renault Trucks"),
    ("VF3", "Peugeot"),
    ("VF4", "Peugeot"),
    ("VF5", "Peugeot"),
    ("VF6", "Peugeot"),
    ("VF7", "Citroën"),
    ("VF8", "Citroën"),
    ("VF9", "Citroën"),
    ("VNK", "Toyota (PSA joint venture)"),
    ("VR1", "Renault"),
    ("VR2", "Renault Trucks"),
    ("VR3", "Peugeot"),
    ("VR4", "Peugeot"),
    ("VR5", "Peugeot"),
    ("VR6", "Peugeot"),
    ("VR7", "Citroën"),
    ("VR8", "Citroën"),
    ("VR9", "Citroën"),
    ("WF0", "Ford (PSA joint venture)"),
    ("WF1", "Ford (PSA joint venture)"),
];

pub const OPR_FACTORY_TABLE: &[(&str, &str)] = &[
    ("0", "Poissy"),
    ("1", "Sochaux"),
    ("2", "Rennes"),
    ("3", "Mulhouse"),
    ("4", "Ryton"),
    ("5", "Vigo"),
    ("6", "Madrid"),
    ("7", "Zaragoza"),
    ("8", "Vigo 2"),
    ("9", "Kesan"),
    ("A", "Kaluga"),
    ("B", "Wuhan"),
    ("C", "Chengdu"),
    ("D", "Shenzhen"),
    ("E", "El Palomar"),
    ("F", "Port Elizabeth"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VinInfo {
    pub vin: String,
    pub wmi: String,
    pub manufacturer: String,
    pub vds: String,
    pub vis: String,
    pub check_digit: char,
    pub model_year: char,
    pub plant: char,
    pub serial: String,
}

pub fn decode_vin(vin: &str) -> Result<VinInfo, ProtoError> {
    let vin_clean = vin.trim().to_uppercase();
    if vin_clean.len() != 17 {
        return Err(ProtoError::VinOpr("VIN must be 17 characters".into()));
    }
    if !vin_clean.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ProtoError::VinOpr("VIN contains invalid characters".into()));
    }

    let wmi = vin_clean[0..3].to_string();
    let manufacturer = PSA_WMI_TABLE.iter()
        .find(|(w, _)| *w == &wmi)
        .map(|(_, m)| m.to_string())
        .unwrap_or_else(|| "Unknown".to_string());

    let vds = vin_clean[3..9].to_string();
    let vis = vin_clean[9..17].to_string();
    let check_digit = vin_clean.chars().nth(8).unwrap();
    let model_year = vin_clean.chars().nth(9).unwrap();
    let plant = vin_clean.chars().nth(10).unwrap();
    let serial = vin_clean[11..17].to_string();

    Ok(VinInfo {
        vin: vin_clean,
        wmi,
        manufacturer,
        vds,
        vis,
        check_digit,
        model_year,
        plant,
        serial,
    })
}

pub fn validate_vin_checksum(vin: &str) -> bool {
    let vin = vin.trim().to_uppercase();
    if vin.len() != 17 {
        return false;
    }

    let weights = [8, 7, 6, 5, 4, 3, 2, 10, 0, 9, 8, 7, 6, 5, 4, 3, 2];
    let trans: std::collections::HashMap<char, u32> = [
        ('A', 1), ('B', 2), ('C', 3), ('D', 4), ('E', 5), ('F', 6), ('G', 7), ('H', 8),
        ('J', 1), ('K', 2), ('L', 3), ('M', 4), ('N', 5), ('P', 7), ('R', 9),
        ('S', 2), ('T', 3), ('U', 4), ('V', 5), ('W', 6), ('X', 7), ('Y', 8), ('Z', 9),
        ('0', 0), ('1', 1), ('2', 2), ('3', 3), ('4', 4), ('5', 5), ('6', 6), ('7', 7), ('8', 8), ('9', 9),
    ].iter().cloned().collect();

    let mut sum = 0u32;
    for (i, ch) in vin.chars().enumerate() {
        let value = if ch.is_ascii_digit() {
            ch as u32 - '0' as u32
        } else if let Some(&v) = trans.get(&ch) {
            v
        } else {
            return false;
        };
        sum += value * weights[i];
    }

    let check = (sum % 11) as u32;
    let check_char = vin.chars().nth(8).unwrap();
    let expected = if check == 10 { 'X' } else { char::from_digit(check, 10).unwrap() };
    check_char == expected
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OprInfo {
    pub opr: String,
    pub days_since_epoch: u16,
    pub date: String,
    pub factory_code: char,
    pub factory_name: String,
    pub sequence: u16,
}

pub fn decode_opr(opr: &str) -> Result<OprInfo, ProtoError> {
    let opr = opr.trim().to_uppercase();
    if opr.len() != 5 {
        return Err(ProtoError::VinOpr("OPR must be 5 characters".into()));
    }
    if !opr.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ProtoError::VinOpr("OPR contains invalid characters".into()));
    }

    let days = u16::from_str_radix(&opr[0..4], 16).map_err(|e| ProtoError::VinOpr(e.to_string()))?;
    let factory_code = opr.chars().nth(4).unwrap();
    let factory_name = OPR_FACTORY_TABLE.iter()
        .find(|(c, _)| *c == factory_code.to_string())
        .map(|(_, n)| n.to_string())
        .unwrap_or_else(|| "Unknown".to_string());

    let epoch = chrono::NaiveDate::from_ymd_opt(1976, 11, 8).unwrap();
    let date = epoch + chrono::Duration::days(days as i64);
    let date_str = date.format("%Y-%m-%d").to_string();

    let sequence = days % 10000;

    Ok(OprInfo {
        opr,
        days_since_epoch: days,
        date: date_str,
        factory_code,
        factory_name,
        sequence,
    })
}

pub fn encode_opr(date: chrono::NaiveDate, factory_code: char, _sequence: u16) -> String {
    let epoch = chrono::NaiveDate::from_ymd_opt(1976, 11, 8).unwrap();
    let days = (date - epoch).num_days() as u16;
    format!("{:04X}{}", days, factory_code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode_vin_peugeot() {
        let vin = "VF38C5HZB81234567";
        let info = decode_vin(vin).unwrap();
        assert_eq!(info.vin, "VF38C5HZB81234567");
        assert_eq!(info.wmi, "VF3");
        assert_eq!(info.manufacturer, "Peugeot");
        assert_eq!(info.vds, "8C5HZB");
        assert_eq!(info.vis, "81234567");
    }

    #[test]
    fn test_decode_vin_citroen() {
        let vin = "VF7XXXXXXXXXXXXXX";
        let info = decode_vin(vin).unwrap();
        assert_eq!(info.manufacturer, "Citroën");
    }

    #[test]
    fn test_decode_vin_invalid_length() {
        assert!(decode_vin("VF38C5HZB8123456").is_err());
        assert!(decode_vin("VF38C5HZB812345678").is_err());
    }

    #[test]
    fn test_vin_checksum() {
        assert!(validate_vin_checksum("VF38C5HZ681234567"));
    }

    #[test]
    fn test_decode_opr() {
        let opr = "1234A";
        let info = decode_opr(opr).unwrap();
        assert_eq!(info.opr, "1234A");
        assert_eq!(info.days_since_epoch, 0x1234);
        assert_eq!(info.factory_code, 'A');
        assert_eq!(info.factory_name, "Kaluga");
    }

    #[test]
    fn test_decode_opr_invalid() {
        assert!(decode_opr("1234").is_err());
        assert!(decode_opr("123456").is_err());
    }

    #[test]
    fn test_opr_known_factory() {
        for (code, name) in OPR_FACTORY_TABLE {
            let opr = format!("0000{}", code);
            let info = decode_opr(&opr).unwrap();
            assert_eq!(info.factory_code, code.chars().next().unwrap());
            assert_eq!(info.factory_name, *name);
        }
    }
}