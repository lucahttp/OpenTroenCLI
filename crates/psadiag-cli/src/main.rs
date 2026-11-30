use clap::Parser;
use psadiag_cli::cli::Cli;
use psadiag_cli::commands::run;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let exit_code = run(cli).await?;
    std::process::exit(exit_code);
}