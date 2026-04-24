use clap::Parser as _;
use rootcause::Result;
use trace_kit::{TraceConfig, init_tracing};

use crate::cli::Cli;

mod app;
mod cli;
mod scheduler;
mod server;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[tokio::main]
async fn main() -> Result<()> {
    dotenvy::dotenv_override().ok();
    let cli: Cli = Cli::parse();
    let _guard = init_tracing(TraceConfig::new(
        &cli.log_level,
        &cli.otlp_service_name,
        &cli.otlp_endpoint,
        &cli.otlp_metadata,
    ));
    server::serve(cli).await?;
    Ok(())
}
