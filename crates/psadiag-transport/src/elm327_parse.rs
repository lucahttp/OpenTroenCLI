pub fn compute_can_filter_mask(ids: &[u16]) -> (u16, u16) {
    match ids {
        [] => (0x000, 0x000),
        [id] => (*id & 0x7FF, 0x7FF),
        [first, rest @ ..] => {
            let mut diff = 0u16;
            for id in rest {
                diff |= first ^ id;
            }
            let mask = (!diff) & 0x7FF;
            let flt = first & mask;
            (flt, mask)
        }
    }
}

pub fn detect_elm_error(response: &str) -> Option<String> {
    let first_line = response
        .lines()
        .find(|l| !l.trim().is_empty())?
        .trim()
        .to_uppercase();

    if first_line.contains('?')
        || first_line.contains("NO DATA")
        || first_line.contains("CAN ERROR")
        || first_line.contains("BUFFER FULL")
        || first_line.contains("UNABLE TO CONNECT")
        || first_line.contains("FB ERROR")
        || first_line.contains("DATA ERROR")
        || first_line.contains("ACT ALERT")
        || first_line.contains("STOPPED")
        || first_line == "ERROR"
        || first_line.starts_with("BUS INIT")
        || (first_line.len() == 5 && first_line.starts_with("ERR"))
    {
        Some(first_line)
    } else {
        None
    }
}

pub fn parse_native_response(response: &str) -> String {
    let lines: Vec<String> = response
        .lines()
        .map(|l| l.trim().replace(' ', ""))
        .filter(|l| !l.is_empty())
        .collect();

    let mut indexed = Vec::new();
    let mut plain = Vec::new();

    for line in &lines {
        if let Some((idx_str, payload)) = line.split_once(':') {
            if idx_str.chars().all(|c| c.is_ascii_digit()) {
                indexed.push(payload.to_string());
                continue;
            }
        }
        plain.push(line.clone());
    }

    if !indexed.is_empty() {
        let total_len: usize = plain
            .iter()
            .filter(|l| l.len() <= 4 && l.chars().all(|c| c.is_ascii_hexdigit()))
            .map(|l| l.len())
            .sum();
        let mut result = indexed.concat();
        if total_len > 0 && result.len() > total_len * 2 {
            result.truncate(total_len * 2);
        }
        return result;
    }

    for line in &plain {
        if line.len() % 2 == 0
            && line.chars().all(|c| c.is_ascii_hexdigit())
            && !line.starts_with("7F")
        {
            return line.clone();
        }
    }

    for line in plain.iter().rev() {
        if line.starts_with("7F") && line.len() >= 6 && line.chars().all(|c| c.is_ascii_hexdigit()) {
            return line.clone();
        }
    }

    String::new()
}

pub fn parse_flow_control_hex(response: &str) -> Result<(u8, u64), String> {
    let line = response
        .lines()
        .find(|l| {
            let t = l.trim().replace(' ', "");
            t.len() >= 6 && t.starts_with('3') && t.chars().all(|c| c.is_ascii_hexdigit())
        })
        .ok_or_else(|| "No flow control line found".to_string())?;

    let line = line.trim().replace(' ', "");
    if !line.starts_with("30") {
        return Err("Flow control does not start with 30".to_string());
    }

    if line.len() < 6 {
        return Err("Flow control line too short".to_string());
    }

    let bs = u8::from_str_radix(&line[2..4], 16).map_err(|_| "Invalid BS".to_string())?;
    let st = u8::from_str_radix(&line[4..6], 16).map_err(|_| "Invalid ST".to_string())?;

    let st_us = if st <= 0x7F {
        st as u64 * 1000
    } else if (0xF1..=0xF9).contains(&st) {
        (st - 0xF0) as u64 * 100
    } else {
        return Err(format!("Invalid ST value: 0x{:02X}", st));
    };

    Ok((bs, st_us))
}

pub fn parse_monitor_can_line(line: &str) -> Option<(u32, Vec<u8>)> {
    let parts: Vec<&str> = line.trim().split_whitespace().collect();
    if parts.is_empty() {
        return None;
    }

    let can_id = u32::from_str_radix(parts[0], 16).ok()?;
    let data_start = if parts.len() >= 3 && parts[1].len() <= 2 && u8::from_str_radix(parts[1], 16).is_ok() {
        2
    } else {
        1
    };

    let mut payload = Vec::new();
    for part in &parts[data_start..] {
        if let Ok(byte) = u8::from_str_radix(part, 16) {
            payload.push(byte);
        }
    }

    if (1..=8).contains(&payload.len()) {
        Some((can_id, payload))
    } else {
        None
    }
}

pub fn parse_voltage(response: &str) -> Option<f32> {
    let line = response.lines().find(|l| !l.trim().is_empty())?.trim();
    let line = line.strip_suffix('V').or_else(|| line.strip_suffix(" V"))?;
    line.trim().parse().ok()
}