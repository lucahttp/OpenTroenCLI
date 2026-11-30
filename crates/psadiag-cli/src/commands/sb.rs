use crate::commands::AppContext;
use crate::output::print_output;
use anyhow::Result;
use psadiag_sb::{Store, StoreConfig, SearchFilters, create_synthetic_dataset};
use psadiag_sb::importer::import_dataset;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
struct SbImportOutput {
    imported: usize,
    total: usize,
    source: String,
}

#[derive(Serialize)]
struct SbStatsOutput {
    path: String,
    counts: Vec<(String, usize)>,
    meta: Option<psadiag_sb::DatasetMeta>,
}

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::SbCommands) -> Result<i32> {
    use crate::cli::SbSubCommands;

    match cmd.command {
        SbSubCommands::Init { db, with_example } => {
            let config = StoreConfig::new(&db);
            let mut store = Store::open(&config)?;

            if with_example {
                let dataset = create_synthetic_dataset();
                let written = store.import_dataset(&dataset)?;
                let output = SbImportOutput {
                    imported: written,
                    total: written,
                    source: dataset.source,
                };
                print_output(&output, ctx.output_format())?;
            } else {
                let stats = get_stats(&store)?;
                print_output(&stats, ctx.output_format())?;
            }
            Ok(0)
        }

        SbSubCommands::Import { db, file } => {
            let config = StoreConfig::new(&db);
            let mut store = Store::open(&config)?;

            let dataset = import_dataset(Path::new(&file), false)?;
            let written = store.import_dataset(&dataset)?;
            let output = SbImportOutput {
                imported: written,
                total: written,
                source: dataset.source,
            };
            print_output(&output, ctx.output_format())?;
            Ok(0)
        }

        SbSubCommands::Search { db, query, limit } => {
            let config = StoreConfig::new(&db);
            let store = Store::open(&config)?;

            let filters = SearchFilters::default();
            let results = store.search(&query, &filters, limit)?;
            print_output(&results, ctx.output_format())?;
            Ok(0)
        }

        SbSubCommands::Stats { db } => {
            let config = StoreConfig::new(&db);
            let store = Store::open(&config)?;

            let stats = get_stats(&store)?;
            print_output(&stats, ctx.output_format())?;
            Ok(0)
        }
    }
}

fn get_stats(store: &Store) -> Result<SbStatsOutput> {
    let counts = store.counts()?;
    let meta = store.meta()?;
    let path = store.path().to_string_lossy().to_string();

    Ok(SbStatsOutput {
        path,
        counts,
        meta,
    })
}