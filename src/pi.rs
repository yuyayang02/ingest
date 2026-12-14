use std::{
    io::Write,
    process::{Command, Stdio},
};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PiConfig {
    pub model: String,
    pub thinking: Option<String>,
}

#[derive(Debug)]
pub struct Note {
    pub title: String,
    pub tags: Vec<String>,
    pub body: String,
}

const PROMPT: &str = include_str!("prompt.md");
const SYSTEM_PROMPT: &str =
    "你是笔记整理助手。严格按用户给出的格式要求输出，不要输出任何多余内容。";

pub fn generate(transcript: &str, cfg: &PiConfig) -> Result<Note> {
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
    fn parses_note_and_keeps_first_spelling_of_each_tag() {
        let raw = "title:: Rust 所有权\r\ntags:: #Rust, [[内存]]，rust、所有权, 内存\r\n\r\n- 摘要\n  - 内容";
        let n = parse_note(raw).unwrap();
        assert_eq!(n.title, "Rust 所有权");
        assert_eq!(n.tags, ["Rust", "内存", "所有权"]);
        assert_eq!(n.body, "- 摘要\n  - 内容");
    }

    #[test]
    fn keeps_code_block_at_end_of_body() {
        let raw = "title:: T\ntags:: a\n\n- 代码：\n  ```rust\n  let x = 1;\n  ```";
        assert!(parse_note(raw).unwrap().body.ends_with("  ```"));
    }

    #[test]
    fn rejects_incomplete_or_malformed_output() {
        for raw in [
            "好的：\ntitle:: T\ntags:: a\n- x",
            "title:: T\n- x",
            "title:: \ntags:: a\n- x",
            "title:: T\ntags:: #, []\n- x",
            "title:: T\ntags:: a\n\n",
            "title:: T\ntags:: a\n不是大纲",
        ] {
            assert!(parse_note(raw).is_err(), "{raw}");
        }
    }
}
