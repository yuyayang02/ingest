use std::process::ExitCode;

use clap::Parser;
use ingest::{config::Config, home::Home, pipeline, ytdlp::YtDlp};

#[derive(Parser)]
#[command(about = "Turn bilibili videos into Logseq notes")]
struct Cli {
    /// bilibili video URL, e.g. https://www.bilibili.com/video/BV...
    url: String,
}

const CONFIG_FILE: &str = "config.toml";
const COOKIES_FILE: &str = "cookies.txt";

fn main() -> ExitCode {
    init_tracing();
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            tracing::error!("{err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> anyhow::Result<()> {
    let home = Home::init()?;
    let root = home.root();
    let config = Config::load(&root.join(CONFIG_FILE))?;
    let yt = YtDlp::new(
        "yt-dlp".into(),
        Some(root.join(COOKIES_FILE)).filter(|f| f.is_file()),
    );

    pipeline::run(&cli.url, &yt, &home, &config)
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
