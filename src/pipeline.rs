use std::time::Instant;

use anyhow::{Context, Result, ensure};
use url::Url;

use crate::{config::Config, home::Home, logseq, pi, srt, ytdlp::YtDlp};

pub fn run(url: &str, yt: &YtDlp, home: &Home, config: &Config) -> Result<()> {
    let bv = bv_id(url)?;
    if home.has_page(&bv) {
        tracing::info!("{bv} already linked, skipping");
        return Ok(());
    }
    config.logseq.validate()?;

    tracing::info!("{bv} fetching subtitles");
    let subtitles = yt.download_subs(url)?;
    let text = srt::extract_text(&subtitles).context("failed to parse SRT subtitles")?;
    ensure!(
        !text.is_empty(),
        "{bv} 没有可用的 ai-zh 字幕，请检查登录 cookies 或视频字幕"
    );

    tracing::info!("{bv} generating note with pi ({})", config.pi.model);
    let started = Instant::now();
    let note = pi::generate(&text, &config.pi)?;
    tracing::info!(
        "{bv} note ready in {:.0?}: {} ({} tags)",
        started.elapsed(),
        note.title,
        note.tags.len()
    );

    let page = logseq::Page {
        title: &note.title,
        source: url,
        tags: &note.tags,
        date: chrono::Local::now().date_naive(),
        body: &note.body,
    };
    let path = logseq::write_page(&page, &config.logseq)?;
    tracing::info!("written {}", path.display());
    if let Err(err) = home.link_page(&bv, &path) {
        tracing::warn!("{bv} page saved but deduplication link failed: {err:#}");
    }
    Ok(())
}

fn bv_id(input: &str) -> Result<String> {
    const INVALID: &str = "expected a full bilibili.com/video/BV... link";
    ensure!(
        (input.starts_with("https://") || input.starts_with("http://"))
            && !input.contains(['\\', '\n', '\r', '\t']),
        INVALID
    );
    let url = Url::parse(input).context(INVALID)?;
    ensure!(
        matches!(url.host_str(), Some("bilibili.com" | "www.bilibili.com"))
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none(),
        INVALID
    );
    ensure!(
        !url.query_pairs().any(|(key, _)| key == "p"),
        "不支持分 P 链接，请移除 p 参数"
    );
    let path = url.path().strip_prefix("/video/").context(INVALID)?;
    let id = path.strip_suffix('/').unwrap_or(path);
    ensure!(
        id.starts_with("BV") && id.len() == 12 && id.bytes().all(|b| b.is_ascii_alphanumeric()),
        INVALID
    );
    Ok(id.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_tracking_parameters_and_fragments() {
        for url in [
            "https://www.bilibili.com/video/BV1X9sA6FEjZ",
            "https://bilibili.com/video/BV1X9sA6FEjZ/?vd_source=x#t",
        ] {
            assert_eq!(bv_id(url).unwrap(), "BV1X9sA6FEjZ");
        }
    }

    #[test]
    fn rejects_parts_and_invalid_video_links() {
        for url in [
            "https://www.bilibili.com/video/BV1X9sA6FEjZ/?x=1&p=2",
            "https://www.bilibili.com/video/BV1X9sA6FEjZ?%70=2",
            "https://b23.tv/abc",
            "https://www.bilibili.com/video/av170001",
            "https://example.com/video/BV1X9sA6FEjZ",
            "https:www.bilibili.com/video/BV1X9sA6FEjZ",
            "https://www.bilibili.com/video/BV1X9sA6FEjZ/extra",
            "https://www.bilibili.com/video/BV",
            "https://www.bilibili.com/video/BV../x",
            "https://www.bilibili.com/video/BV12",
        ] {
            assert!(bv_id(url).is_err(), "{url}");
        }
    }
}
