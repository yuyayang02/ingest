use std::{fs, path::Path, process::Command};

use anyhow::Result;
use tempfile::{TempDir, tempdir};

const URL: &str = "https://www.bilibili.com/video/BV1X9sA6FEjZ";
const LINK: &str = "links/BV1X9sA6FEjZ";

fn setup() -> Result<TempDir> {
    let home = tempdir()?;
    let pages = home.path().join("notes");
    fs::create_dir(&pages)?;
    let mut config: toml::Table = include_str!("../config.example.toml").parse()?;
    config["logseq"]["pages_dir"] = pages.to_str().unwrap().into();
    fs::write(home.path().join("config.toml"), config.to_string())?;
    Ok(home)
}

fn ingest(home: &Path) -> Command {
    // Cargo 提供本次编译的 ingest 的绝对路径，替换 PATH 不影响它的启动。
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_ingest"));
    cmd.env("INGEST_HOME", home).arg(URL);
    cmd
}

// 页面目录不存在时，应在获取字幕前报错退出，不自动创建目录。
#[test]
fn missing_pages_dir_stops_before_download() -> Result<()> {
    let home = setup()?;
    let pages = home.path().join("notes");
    fs::remove_dir(&pages)?;

    // 临时目录里没有 yt-dlp，即使误把下载放到目录检查之前，也不会真的联网。
    let out = ingest(home.path()).env("PATH", home.path()).output()?;
    assert!(!out.status.success());
    assert!(String::from_utf8(out.stderr)?.contains("logseq.pages_dir"));
    assert!(!pages.exists());
    Ok(())
}

#[cfg(unix)]
mod offline {
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::process::Output;

    use super::*;

    const SRT: &str = r#"{"ai-zh":{"ext":"srt","data":"1\n00:00:00,000 --> 00:00:01,000\n字幕"}}"#;

    fn stub(path: &Path, script: &str) -> std::io::Result<()> {
        fs::write(path, format!("#!/bin/sh\n{script}\n"))?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))
    }

    fn run_offline(home: &Path, subtitles: &str) -> std::io::Result<Output> {
        // yt-dlp 返回测试指定的字幕，pi 把收到的输入存到 prompt，方便检查是否被调用、收到了什么。
        stub(&home.join("yt-dlp"), r#"printf '%s\n' "$SUBTITLES""#)?;
        stub(
            &home.join("pi"),
            "/bin/cat > prompt\necho 'title:: Rust\ntags:: 编程\n- 内容'",
        )?;

        // 让 prompt 写在临时目录里，并让 ingest 只从这里查找两个替身。
        ingest(home)
            .current_dir(home)
            .env("PATH", home)
            .env("SUBTITLES", subtitles)
            .output()
    }

    fn subtitle_json(lines: usize) -> String {
        let body = (0..lines)
            .map(|i| format!("字幕行{i:04}"))
            .collect::<Vec<_>>()
            .join("\n");
        let srt = format!("1\n00:00:00,000 --> 00:00:01,000\n{body}");
        serde_json::json!({"ai-zh": {"ext": "srt", "data": srt}}).to_string()
    }

    // 有字幕时，应去掉时间轴再把正文交给 pi，并将生成的笔记写入页面目录、建立去重链接。
    #[test]
    fn delivers_a_note_from_subtitles() -> Result<()> {
        let home = setup()?;
        let out = run_offline(home.path(), SRT)?;
        assert!(out.status.success(), "{out:?}");

        let prompt = fs::read_to_string(home.path().join("prompt"))?;
        assert!(prompt.contains("\n字幕\n"));
        assert!(!prompt.contains("00:00:00,000"));

        let page = home.path().join("notes/Rust.md");
        assert_eq!(fs::read_link(home.path().join(LINK))?, page);
        assert!(fs::read_to_string(page)?.ends_with("- 内容\n"));
        Ok(())
    }

    // 清洗后的正文行数为 999 和 1000 时不应触发长字幕警告。
    #[test]
    fn no_warning_at_or_below_line_limit() -> Result<()> {
        for lines in [999, 1000] {
            let home = setup()?;
            let out = run_offline(home.path(), &subtitle_json(lines))?;
            assert!(out.status.success(), "{out:?}");
            let stderr = String::from_utf8(out.stderr)?;
            assert!(!stderr.contains("WARN"), "{lines} lines: {stderr}");
        }
        Ok(())
    }

    // 正文超过 1000 行时，应在调用模型前警告一次，并把完整正文交给模型生成笔记。
    #[test]
    fn warns_before_generating_for_long_transcript() -> Result<()> {
        let home = setup()?;
        let lines = 1001;
        let out = run_offline(home.path(), &subtitle_json(lines))?;
        assert!(out.status.success(), "{out:?}");
        let stderr = String::from_utf8(out.stderr)?;

        let warnings: Vec<_> = stderr
            .lines()
            .filter(|line| line.contains("WARN"))
            .collect();
        assert_eq!(warnings.len(), 1, "{stderr}");
        let warning = warnings[0];
        assert!(warning.contains("BV1X9sA6FEjZ"), "{warning}");
        assert!(warning.contains("1001"), "{warning}");
        assert!(warning.contains("cost"), "{warning}");

        let warn_at = stderr.find("WARN").unwrap();
        let generate_at = stderr.find("generating note with pi").unwrap();
        assert!(warn_at < generate_at, "{stderr}");

        let prompt = fs::read_to_string(home.path().join("prompt"))?;
        let expected = (0..lines)
            .map(|i| format!("字幕行{i:04}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(prompt.contains(&expected));

        let page = home.path().join("notes/Rust.md");
        assert_eq!(fs::read_link(home.path().join(LINK))?, page);
        assert!(fs::read_to_string(page)?.ends_with("- 内容\n"));
        Ok(())
    }

    // 已有有效链接时，应在读取配置和调用外部工具之前跳过生成，避免重复付费。
    #[test]
    fn skips_linked_video_even_without_config() -> Result<()> {
        let home = tempdir()?;
        let page = home.path().join("existing.md");
        fs::write(&page, "用户笔记")?;
        fs::create_dir(home.path().join("links"))?;
        symlink(&page, home.path().join(LINK))?;

        let out = ingest(home.path()).env("PATH", home.path()).output()?;
        assert!(out.status.success(), "{out:?}");
        Ok(())
    }

    // 没有 AI 中文字幕时，应报错退出，不调用 pi，也不创建页面或去重链接。
    #[test]
    fn no_subtitles_means_no_model_call() -> Result<()> {
        let home = setup()?;
        let out = run_offline(home.path(), "null")?;

        assert!(!out.status.success());
        assert!(String::from_utf8(out.stderr)?.contains("no ai-zh subtitles"));
        assert!(!home.path().join("prompt").exists());
        assert!(!home.path().join("links").exists());
        assert_eq!(fs::read_dir(home.path().join("notes"))?.count(), 0);
        Ok(())
    }

    // 普通文件占用链接位置时，应保留原文件和新笔记，建链失败不影响交付成功。
    #[test]
    fn link_failure_keeps_the_page() -> Result<()> {
        let home = setup()?;
        fs::create_dir(home.path().join("links"))?;
        fs::write(home.path().join(LINK), "keep")?;

        let out = run_offline(home.path(), SRT)?;
        assert!(out.status.success(), "{out:?}");
        assert!(home.path().join("notes/Rust.md").is_file());
        assert_eq!(fs::read_to_string(home.path().join(LINK))?, "keep");
        Ok(())
    }
}

// 用真实 yt-dlp 和 pi 验证从 B 站视频到 Logseq 笔记的完整流程，检查链接指向、来源和大纲正文。
#[test]
#[ignore = "requires network, cookies, yt-dlp and pi; incurs a model charge"]
fn pipeline_end_to_end() -> Result<()> {
    let home = setup()?;
    fs::copy(
        "tests/fixtures/cookies.txt",
        home.path().join("cookies.txt"),
    )?;
    assert!(ingest(home.path()).status()?.success());

    let page = fs::read_link(home.path().join(LINK))?;
    assert!(page.starts_with(home.path().join("notes")));
    let markdown = fs::read_to_string(page)?;
    assert!(markdown.contains(&format!("source:: {URL}\n\n- ")));
    Ok(())
}
