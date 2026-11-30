use crate::commands::AppContext;
use crate::output::print_output;
use psadiag_proto::vin::{decode_vin, decode_opr};
use anyhow::Result;
use serde::Serialize;

#[derive(Serialize)]
struct VinInfoOutput {
    vin: String,
    wmi: String,
    manufacturer: String,
    vds: String,
    vis: String,
    check_digit: char,
    model_year: char,
    plant: char,
    serial: String,
}

#[derive(Serialize)]
struct OprInfoOutput {
    opr: String,
    days_since_epoch: u16,
    date: String,
    factory_code: char,
    factory_name: String,
    sequence: u16,
}

#[derive(Serialize)]
struct VinDecodeOutput {
    vin: VinInfoOutput,
    opr: Option<OprInfoOutput>,
}

pub async fn run(ctx: &mut AppContext, vin: &str, opr: Option<String>) -> Result<i32> {
    let vin_info = decode_vin(vin)?;
    let opr_info = opr.as_deref().map(decode_opr).transpose()?;

    let output = VinDecodeOutput {
        vin: VinInfoOutput {
            vin: vin_info.vin,
            wmi: vin_info.wmi,
            manufacturer: vin_info.manufacturer,
            vds: vin_info.vds,
            vis: vin_info.vis,
            check_digit: vin_info.check_digit,
            model_year: vin_info.model_year,
            plant: vin_info.plant,
            serial: vin_info.serial,
        },
        opr: opr_info.map(|o| OprInfoOutput {
            opr: o.opr,
            days_since_epoch: o.days_since_epoch,
            date: o.date,
            factory_code: o.factory_code,
            factory_name: o.factory_name,
            sequence: o.sequence,
        }),
    };

    print_output(&output, ctx.output_format())?;
    Ok(0)
}