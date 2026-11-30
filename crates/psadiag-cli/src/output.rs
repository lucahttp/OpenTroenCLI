use crate::cli::OutputFormat;
use comfy_table::{Cell, CellAlignment, ContentArrangement, Table, presets};
use csv::WriterBuilder;
use serde::Serialize;
use std::io::stdout;

pub fn print_output<T: Serialize>(data: &T, format: OutputFormat) -> anyhow::Result<()> {
    match format {
        OutputFormat::Json => {
            let json = serde_json::to_string_pretty(data)?;
            println!("{json}");
        }
        OutputFormat::Ndjson => {
            let json = serde_json::to_string(data)?;
            println!("{json}");
        }
        OutputFormat::Table => {
            print_table(data)?;
        }
        OutputFormat::Csv => {
            print_csv(data)?;
        }
    }
    Ok(())
}

pub fn print_output_iter<T: Serialize>(
    items: impl Iterator<Item = T>,
    format: OutputFormat,
) -> anyhow::Result<()> {
    match format {
        OutputFormat::Json => {
            let vec: Vec<T> = items.collect();
            let json = serde_json::to_string_pretty(&vec)?;
            println!("{json}");
        }
        OutputFormat::Ndjson => {
            for item in items {
                let json = serde_json::to_string(&item)?;
                println!("{json}");
            }
        }
        OutputFormat::Table => {
            let vec: Vec<T> = items.collect();
            if !vec.is_empty() {
                print_table(&vec)?;
            }
        }
        OutputFormat::Csv => {
            let mut wtr = WriterBuilder::new().from_writer(stdout());
            for item in items {
                wtr.serialize(item)?;
            }
            wtr.flush()?;
        }
    }
    Ok(())
}

fn print_table<T: Serialize>(data: &T) -> anyhow::Result<()> {
    let value = serde_json::to_value(data)?;
    match value {
        serde_json::Value::Array(arr) => {
            if arr.is_empty() {
                return Ok(());
            }
            let mut table = Table::new();
            table
                .load_preset(presets::UTF8_FULL)
                .set_content_arrangement(ContentArrangement::Dynamic)
                .set_header(vec![""]);

            for (i, item) in arr.iter().enumerate() {
                if let serde_json::Value::Object(obj) = item {
                    if i == 0 {
                        let headers: Vec<String> = obj.keys().cloned().collect();
                        table.set_header(headers.iter().map(|h| Cell::new(h).set_alignment(CellAlignment::Center)).collect::<Vec<_>>());
                    }
                    let row: Vec<Cell> = obj
                        .values()
                        .map(|v| Cell::new(format_json_value(v)).set_alignment(CellAlignment::Left))
                        .collect();
                    table.add_row(row);
                }
            }
            println!("{table}");
        }
        serde_json::Value::Object(obj) => {
            let mut table = Table::new();
            table.load_preset(presets::UTF8_FULL).set_content_arrangement(ContentArrangement::Dynamic);
            for (k, v) in obj {
                table.add_row(vec![Cell::new(k).set_alignment(CellAlignment::Right), Cell::new(format_json_value(&v))]);
            }
            println!("{table}");
        }
        _ => {
            println!("{}", format_json_value(&value));
        }
    }
    Ok(())
}

fn print_csv<T: Serialize>(data: &T) -> anyhow::Result<()> {
    let mut wtr = WriterBuilder::new().from_writer(stdout());
    wtr.serialize(data)?;
    wtr.flush()?;
    Ok(())
}

fn format_json_value(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => String::new(),
        serde_json::Value::Array(arr) => {
            let items: Vec<String> = arr.iter().map(format_json_value).collect();
            items.join(", ")
        }
        serde_json::Value::Object(obj) => {
            let items: Vec<String> = obj.iter().map(|(k, v)| format!("{k}: {}", format_json_value(v))).collect();
            items.join("; ")
        }
    }
}

pub fn print_error(message: &str) {
    eprintln!("Error: {message}");
}

pub fn print_warning(message: &str) {
    eprintln!("Warning: {message}");
}

pub fn print_info(message: &str) {
    eprintln!("{message}");
}

pub fn print_verbose(message: &str, verbose: bool) {
    if verbose {
        eprintln!("[verbose] {message}");
    }
}