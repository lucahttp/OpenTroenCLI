use crate::commands::{AppContext, build_ecu_target, exit_code_from_error};
use crate::output::{print_output, print_info, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use serde::Serialize;

#[derive(Serialize)]
pub struct EcuProfileInfo {
    pub name: String,
}

#[derive(Serialize)]
pub struct EcuSearchResult {
    pub name: String,
}

#[derive(Serialize)]
pub struct EcuInfoSummary {
    pub name: String,
    pub tx_id: String,
    pub rx_id: String,
    pub protocol: String,
    pub coding: bool,
    pub errors: bool,
    pub dtc_lookup: Option<String>,
    pub lin_id: Option<String>,
    pub tab_count: usize,
    pub zone_count: usize,
}

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::EcuCommands) -> Result<i32> {
    let i18n = crate::i18n();
    let output_format = ctx.output_format();

    match cmd.command {
        crate::cli::EcuSubCommands::List => {
            let profiles = ctx.db.list_ecu_profiles(None)?;
            let infos: Vec<EcuProfileInfo> = profiles.into_iter().map(|name| EcuProfileInfo { name }).collect();

            print_info(&format!("Found {} ECU profiles:", infos.len()));
            print_output(&infos, output_format)?;
        }
        crate::cli::EcuSubCommands::Search { query } => {
            let matches = ctx.db.search_ecus(&query, None)?;
            let infos: Vec<EcuSearchResult> = matches.into_iter().map(|name| EcuSearchResult { name }).collect();
            print_output(&infos, output_format)?;
        }
        crate::cli::EcuSubCommands::Info { ecu } => {
            let profile = ctx.db.load_ecu_profile(&ecu, None)?;
            let summary = EcuInfoSummary {
                name: profile.name.clone(),
                tx_id: profile.tx_id.clone(),
                rx_id: profile.rx_id.clone(),
                protocol: profile.protocol.clone(),
                coding: profile.coding,
                errors: profile.errors,
                dtc_lookup: profile.dtc_lookup.clone(),
                lin_id: profile.lin_id.clone(),
                tab_count: profile.tabs.len(),
                zone_count: profile.zones.len(),
            };
            print_output(&summary, output_format)?;
        }
        crate::cli::EcuSubCommands::Ident { ecu } => {
            ctx.ensure_connected().await?;

            let profile = ctx.db.load_ecu_profile(&ecu, None)?;
            let target = build_ecu_target(&profile, ctx.cli.bus, ctx.cli.protocol)?;

            let req = Req::ReadEcuIdent { target };
            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::EcuIdent(info) => {
                    print_output(&info, output_format)?;
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("ecu-ident-error", &[("error", &message)]));
                    return exit_code_from_error(code);
                }
                _ => {
                    print_error("Unexpected response from ECU ident");
                    return Ok(1);
                }
            }
        }
    }
    Ok(0)
}