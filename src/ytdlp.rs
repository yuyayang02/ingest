use std::{
    path::PathBuf,
    process::{Command, Output},
};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::{srt, video::Video};

pub(crate) struct YtDlp {
    cookies: Option<PathBuf>,
}

impl YtDlp {
    pub(crate) fn new(cookies: Option<PathBuf>) -> Self {
        Self { cookies }
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new("yt-dlp");
        cmd.args(["--ignore-config", "--no-playlist", "--simulate"])
            .args(["--write-subs", "--write-auto-subs"])
            .args(["--sub-langs", "ai-zh", "--sub-format", "srt"])
            .args(["--output-na-placeholder", "null"])
            .args(["--print", "%(requested_subtitles)j"]);
        if let Some(cookies) = &self.cookies {
            cmd.arg("--cookies").arg(cookies);
        }
        cmd
    }

    pub(crate) fn transcript(&self, video: &Video) -> Result<String> {
        let out = self
            .command()
            .arg("--")
            .arg(video.url())
            .output()
            .context("failed to start yt-dlp; check PATH")?;
        decode(&out)
    }
}

#[derive(Deserialize)]
struct Subtitles {
    #[serde(rename = "ai-zh")]
    chinese: Option<Subtitle>,
}

#[derive(Deserialize)]
struct Subtitle {
    ext: String,
    data: Option<String>,
}

fn decode(out: &Output) -> Result<String> {
    ensure!(
        out.status.success(),
        "yt-dlp exited with {}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr).trim()
    );
    parse(&out.stdout)
}

fn parse(json: &[u8]) -> Result<String> {
    let subtitles: Option<Subtitles> =
        serde_json::from_slice(json).context("invalid yt-dlp subtitle JSON")?;
    let subtitle = subtitles
        .and_then(|s| s.chinese)
        .context("no ai-zh subtitles found; check subtitle availability and login cookies")?;
    ensure!(
        subtitle.ext == "srt",
        "unsupported ai-zh subtitle format: {}",
        subtitle.ext
    );
    let data = subtitle
        .data
        .context("invalid yt-dlp subtitle JSON: missing inline ai-zh data")?;
    let text = srt::extract_text(&data).context("failed to parse SRT subtitles")?;
    ensure!(!text.is_empty(), "ai-zh subtitles contain no text");
    Ok(text)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn extracts_inline_srt() {
        let json = r#"{"ai-zh":{"ext":"srt","data":"1\n00:00:00,000 --> 00:00:01,000\n字幕"}}"#;
        assert_eq!(parse(json.as_bytes()).unwrap(), "字幕");
    }

    #[test]
    fn rejects_unusable_subtitles() {
        for json in [
            "not JSON",
            "null",
            r#"{"en":{}}"#,
            r#"{"ai-zh":{"data":"text"}}"#,
            r#"{"ai-zh":{"ext":"srt","url":"link"}}"#,
            r#"{"ai-zh":{"ext":"srt","data":""}}"#,
            r#"{"ai-zh":{"ext":"srt","data":"broken"}}"#,
            r#"{"ai-zh":{"ext":"vtt","data":"WEBVTT"}}"#,
        ] {
            assert!(parse(json.as_bytes()).is_err(), "{json}");
        }
    }

    #[test]
    #[ignore = "requires a local yt-dlp installation; no network or credentials"]
    fn offline_subtitle_protocol() -> Result<()> {
        let srt = json!({"ext": "srt", "data": "1\n00:00:00,000 --> 00:00:01,000\n字幕"});
        let vtt = json!({"ext": "vtt", "data": "WEBVTT"});
        for field in ["subtitles", "automatic_captions"] {
            let info = json!({
                "id": "demo", "title": "offline", "url": "https://example.invalid/demo.mp4",
                (field): {"ai-zh": [srt, vtt]}
            });
            let file = tempfile::NamedTempFile::new()?;
            serde_json::to_writer(&file, &info)?;

            let out = YtDlp::new(None)
                .command()
                .args(["--no-plugin-dirs", "--no-cache-dir", "--load-info-json"])
                .arg(file.path())
                .output()?;
            assert_eq!(decode(&out)?, "字幕");
        }
        Ok(())
    }
}
