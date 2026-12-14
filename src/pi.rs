use std::{
    io::Write,
    process::{Command, Stdio},
};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Config {
    pub model: String,
    pub thinking: Option<String>,
}

#[derive(Debug)]
pub(crate) struct Note {
    pub title: String,
    pub tags: Vec<String>,
    pub body: String,
}

const PROMPT: &str = include_str!("prompt.md");
const SYSTEM_PROMPT: &str =
    "你是笔记整理助手。严格按用户给出的格式要求输出，不要输出任何多余内容。";

pub(crate) fn generate(transcript: &str, cfg: &Config) -> Result<Note> {
    ensure!(!transcript.trim().is_empty(), "transcript is empty");
    let prompt = PROMPT.replace("{{TRANSCRIPT}}", transcript);
    let mut cmd = Command::new("pi");
    cmd.args(["--print", "--no-session", "--no-tools", "--no-extensions"])
        .args([
            "--no-skills",
            "--no-prompt-templates",
            "--no-context-files",
            "--no-mcp",
        ])
        .args(["--system-prompt", SYSTEM_PROMPT])
        .args(["--model", &cfg.model]);
    if let Some(thinking) = &cfg.thinking {
        cmd.args(["--thinking", thinking]);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("failed to start pi; make sure it is installed and on PATH")?;
    let mut stdin = child.stdin.take().context("missing pi stdin")?;
    let writer = std::thread::spawn(move || stdin.write_all(prompt.as_bytes()));
    let out = child.wait_with_output().context("failed to wait for pi")?;
    let sent = writer
        .join()
        .map_err(|_| anyhow::anyhow!("pi input thread panicked"))?;
    ensure!(
        out.status.success(),
        "pi exited with {}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr).trim()
    );
    sent.context("failed to send prompt to pi")?;
    parse_note(std::str::from_utf8(&out.stdout).context("pi output is not valid UTF-8")?)
}

fn parse_note(raw: &str) -> Result<Note> {
    let mut parts = raw.trim().splitn(3, '\n');
    let title = parts
        .next()
        .and_then(|s| s.strip_prefix("title::"))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("expected `title::` with a title")?;
    let line = parts
        .next()
        .and_then(|s| s.strip_prefix("tags::"))
        .context("expected `tags::` on line 2")?;
    let mut tags = Vec::new();
    for tag in line.split([',', '，', '、']) {
        let tag = tag.trim().trim_start_matches('#').replace(['[', ']'], "");
        let tag = tag.trim();
        if !tag.is_empty() && !tags.iter().any(|t: &String| t.eq_ignore_ascii_case(tag)) {
            tags.push(tag.to_owned());
        }
    }
    ensure!(!tags.is_empty(), "note tags are empty");
    let body = parts.next().unwrap_or_default().trim();
    ensure!(
        body.starts_with("- "),
        "expected a Logseq outline starting with `- `"
    );
    Ok(Note {
        title: title.into(),
        tags,
        body: body.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_note_and_deduplicates_tags() {
        let raw = "title:: Rust 所有权
tags:: #Rust, [[内存]]，rust

- 摘要
  - 内容";
        let note = parse_note(raw).unwrap();
        assert_eq!(note.title, "Rust 所有权");
        assert_eq!(note.tags, ["Rust", "内存"]);
        assert_eq!(note.body, "- 摘要\n  - 内容");
    }

    #[test]
    fn rejects_invalid_notes() {
        for raw in [
            "tags:: 标签\n- 内容",
            "title:: 标题\ntags:: #, []\n- 内容",
            "title:: 标题\ntags:: 标签\n不是大纲",
        ] {
            assert!(parse_note(raw).is_err(), "{raw}");
        }
    }
}
