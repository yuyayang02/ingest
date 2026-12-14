use std::{io::ErrorKind, path::PathBuf, process::Command};

use anyhow::{Context, Result, ensure};

pub struct YtDlp {
    bin: PathBuf,
    cookies: Option<PathBuf>,
}

impl YtDlp {
    pub fn new(bin: PathBuf, cookies: Option<PathBuf>) -> Self {
        Self { bin, cookies }
    }

    pub fn download_subs(&self, url: &str) -> Result<String> {
        let dir = tempfile::tempdir().context("failed to create subtitle working directory")?;

        let mut cmd = Command::new(&self.bin);
        cmd.args(["--ignore-config", "--no-warnings", "--no-playlist"]);
        if let Some(cookies) = &self.cookies {
            cmd.arg("--cookies").arg(cookies);
        }
        let out = cmd
            .args(["--skip-download", "--write-subs", "--write-auto-subs"])
            .args(["--sub-langs", "ai-zh", "--convert-subs", "srt"])
            .arg("-P")
            .arg(dir.path())
            .args(["-o", "sub.%(ext)s"])
            .arg("--")
            .arg(url)
            .output()
            .with_context(|| format!("failed to start {}; check PATH", self.bin.display()))?;
        ensure!(
            out.status.success(),
            "yt-dlp exited with {}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        );
        let path = dir.path().join("sub.ai-zh.srt");
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(text),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(String::new()),
            Err(err) => {
                Err(err).with_context(|| format!("failed to read subtitles {}", path.display()))
            }
        }
    }
}
