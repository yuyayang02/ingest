use std::time::Instant;

use anyhow::Result;

use crate::{config::Config, home::Home, logseq::Page, pi, video::Video, ytdlp::YtDlp};

const LONG_TRANSCRIPT_LINES: usize = 1_000;

pub fn run(input: &str) -> Result<()> {
    let video = Video::parse(input)?;
    let bv = video.bv();
    let home = Home::resolve()?;
    let link = home.link(&video);
    match link.is_valid() {
        Ok(true) => {
            tracing::info!("{bv} already linked, skipping");
            return Ok(());
        }
        Ok(false) => {}
        Err(err) => tracing::warn!("{bv} failed to check deduplication link: {err:#}"),
    }

    let config = Config::load(&home.config())?;
    config.logseq.validate()?;

    tracing::info!("{bv} fetching subtitles");
    let yt = YtDlp::new(home.cookies());
    let text = yt.transcript(&video)?;
    let lines = text.lines().count();
    if lines > LONG_TRANSCRIPT_LINES {
        tracing::warn!(
            "{bv} transcript has {lines} lines (over {LONG_TRANSCRIPT_LINES}); this may increase model call costs"
        );
    }

    tracing::info!("{bv} generating note with pi ({})", config.pi.model);
    let started = Instant::now();
    let note = pi::generate(&text, &config.pi)?;
    tracing::info!(
        "{bv} note ready in {:.0?}: {} ({} tags)",
        started.elapsed(),
        note.title,
        note.tags.len()
    );

    let page = Page {
        title: &note.title,
        source: &video.url(),
        tags: &note.tags,
        date: chrono::Local::now().date_naive(),
        body: &note.body,
    };
    let path = page.write(&config.logseq)?;
    tracing::info!("written {}", path.display());
    if let Err(err) = link.record(&path) {
        tracing::warn!("{bv} page saved but deduplication link failed: {err:#}");
    }
    Ok(())
}
