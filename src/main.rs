use std::process::ExitCode;

use clap::{
    Parser,
    builder::styling::{AnsiColor, Styles},
};

const HELP_STYLES: Styles = Styles::styled()
    .header(AnsiColor::BrightGreen.on_default().bold())
    .usage(AnsiColor::Yellow.on_default())
    .placeholder(AnsiColor::Cyan.on_default())
    .literal(AnsiColor::BrightCyan.on_default().bold());

#[derive(Parser)]
#[command(version, about = "Turn bilibili videos into Logseq notes", styles = HELP_STYLES)]
struct Cli {
    /// bilibili video URL, e.g. https://www.bilibili.com/video/BV...
    url: String,
}

fn main() -> ExitCode {
    init_tracing();
    let cli = Cli::parse();
    match ingest::run(&cli.url) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!("{err:#}");
            ExitCode::FAILURE
        }
    }
}

fn init_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter("ingest=info")
        .with_timer(tracing_subscriber::fmt::time::ChronoLocal::new(
            "%H:%M:%S".into(),
        ))
        .with_target(false)
        .with_writer(std::io::stderr)
        .init();
}
