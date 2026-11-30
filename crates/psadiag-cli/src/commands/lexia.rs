use crate::commands::AppContext;
use crate::output::print_output;
use anyhow::Result;
use psadiag_proto::dbz::DbzFile;
use psadiag_proto::zcl::ZclFile;
use serde::Serialize;
use std::fs;

#[derive(Serialize)]
struct LexiaInspectOutput {
    format: String,
    file: String,
    record_count: usize,
    data_offset: u32,
    tag: String,
    sample: Vec<String>,
}

#[derive(Serialize)]
struct LexiaSearchOutput {
    index: usize,
    offset: u32,
    text: String,
}

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::LexiaCommands) -> Result<i32> {
    use crate::cli::LexiaSubCommands;

    match cmd.command {
        LexiaSubCommands::Inspect { file } => {
            let data = fs::read(&file)?;
            let (format, record_count, data_offset, tag, sample) = if data.len() >= 4 && &data[0..4] == b"1B1B" || file.to_lowercase().ends_with(".zcl") {
                let zcl = ZclFile::open(std::path::Path::new(&file))?;
                let header = zcl.header();
                let sample: Vec<String> = zcl.iter()
                    .filter(|s| !s.is_empty())
                    .take(10)
                    .map(|s| s.to_string())
                    .collect();
                ("ZCL".to_string(), zcl.len(), header.data_start, header.tag_str(), sample)
            } else {
                let dbz = DbzFile::open(std::path::Path::new(&file))?;
                let header = dbz.header();
                let sample: Vec<String> = dbz.iter()
                    .filter(|s| !s.is_empty())
                    .take(10)
                    .map(|s| s.to_string())
                    .collect();
                let tag = format!("{:02X}{:02X}{:02X}{:02X}", header.magic[0], header.magic[1], header.magic[2], header.magic[3]);
                ("DBZ".to_string(), dbz.len(), header.data_start, tag, sample)
            };

            let output = LexiaInspectOutput {
                format,
                file,
                record_count,
                data_offset,
                tag,
                sample,
            };
            print_output(&output, ctx.output_format())?;
            Ok(0)
        }
        LexiaSubCommands::Search { file, query, limit } => {
            let data = fs::read(&file)?;
            let results: Vec<LexiaSearchOutput> = if data.len() >= 4 && &data[0..4] == b"1B1B" || file.to_lowercase().ends_with(".zcl") {
                let zcl = ZclFile::open(std::path::Path::new(&file))?;
                zcl.find(&query)
                    .take(limit)
                    .map(|(i, s)| LexiaSearchOutput {
                        index: i,
                        offset: 0,
                        text: s.to_string(),
                    })
                    .collect()
            } else {
                let dbz = DbzFile::open(std::path::Path::new(&file))?;
                dbz.find(&query)
                    .take(limit)
                    .map(|(i, s)| LexiaSearchOutput {
                        index: i,
                        offset: 0,
                        text: s.to_string(),
                    })
                    .collect()
            };

            print_output(&results, ctx.output_format())?;
            Ok(0)
        }
    }
}