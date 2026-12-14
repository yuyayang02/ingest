use std::fs;

use ingest::{config::Config, home::Home, pipeline, ytdlp::YtDlp};

const VIDEO_URL: &str = "https://www.bilibili.com/video/BV1X9sA6FEjZ";

fn setup() -> (tempfile::TempDir, Home, Config) {
    let root = tempfile::tempdir().unwrap();
    let home = Home::at(root.path().join("home")).unwrap();
    let mut config = Config::load("config.example.toml".as_ref()).unwrap();
    config.logseq.graph_dir = root.path().join("graph");
    (root, home, config)
}

#[test]
fn invalid_graph_dir_fails_before_any_work() {
    let (_root, home, config) = setup();
    let yt = YtDlp::new("yt-dlp-does-not-exist".into(), None);
    let err = pipeline::run(VIDEO_URL, &yt, &home, &config).unwrap_err();
    assert!(format!("{err:#}").contains("graph_dir"), "{err:#}");
    assert_eq!(fs::read_dir(home.root()).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn no_subtitles_logs_one_error_and_leaves_existing_files_untouched() {
    use std::{os::unix::fs::PermissionsExt, process::Command};

    let (root, home, config) = setup();
    let pages = config.logseq.graph_dir.join("pages");
    fs::create_dir_all(&pages).unwrap();
    let dir = home.root().join("cache/BV1X9sA6FEjZ");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("done"), "obsolete").unwrap();
    fs::write(dir.join("sub.ai-zh.srt"), "old").unwrap();
    fs::write(
        home.root().join("config.toml"),
        "[pi]\nmodel='offline'\n[logseq]\ngraph_dir='graph'\n",
    )
    .unwrap();
    let yt = root.path().join("yt-dlp");
    fs::write(&yt, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&yt, fs::Permissions::from_mode(0o700)).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ingest"))
        .current_dir(root.path())
        .env("INGEST_HOME", home.root())
        .env("PATH", root.path())
        .arg(VIDEO_URL)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(stderr.matches("ERROR").count(), 1, "{stderr}");
    assert_eq!(
        stderr.matches("没有可用的 ai-zh 字幕").count(),
        1,
        "{stderr}"
    );
    assert_eq!(fs::read_dir(pages).unwrap().count(), 0);
    assert!(!home.root().join("links").exists());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    assert_eq!(
        fs::read_to_string(dir.join("sub.ai-zh.srt")).unwrap(),
        "old"
    );
}

#[cfg(unix)]
#[test]
fn cli_skips_live_links_and_retries_after_a_move() {
    use std::{os::unix::fs::PermissionsExt, process::Command};

    let root = tempfile::tempdir().unwrap();
    let bin = root.path();
    let home = bin.join(".ingest");
    let pages = bin.join("graph/pages");
    let tmp = bin.join("tmp");
    for dir in [&home, &pages, &tmp] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(
        home.join("config.toml"),
        "[pi]\nmodel='offline'\n[logseq]\ngraph_dir='graph'\n",
    )
    .unwrap();
    for (name, script) in [
        (
            "yt-dlp",
            r#"while [ "$1" != '-P' ]; do shift; done
printf '1\n00:00:00,000 --> 00:00:01,000\n字幕\n' > "$2/sub.ai-zh.srt"
: > "$2/intermediate.part"
"#,
        ),
        (
            "pi",
            r#"while read -r line; do :; done
printf 'title:: %s\ntags:: 领域\n\n- 内容\n' "$TITLE"
"#,
        ),
    ] {
        let path = bin.join(name);
        fs::write(&path, format!("#!/bin/sh\nset -eu\n{script}")).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let mut cli = Command::new(env!("CARGO_BIN_EXE_ingest"));
    cli.current_dir(bin)
        .arg(VIDEO_URL)
        .env_remove("INGEST_HOME")
        .env("HOME", bin)
        .env("TMPDIR", &tmp)
        .env("PATH", bin);
    let run = |cmd: &mut Command| {
        let output = cmd.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(fs::read_dir(&tmp).unwrap().count(), 0);
    };
    run(cli.env("TITLE", "原笔记"));
    let page = pages.join("原笔记.md");
    let link = home.join("links/BV1X9sA6FEjZ");
    assert_eq!(fs::read_link(&link).unwrap(), page);
    assert!(!home.join("cache").exists());

    fs::write(&page, "用户修改").unwrap();
    run(cli
        .env("HOME", bin.join("other"))
        .env("INGEST_HOME", &home)
        .env("PATH", &tmp));
    let moved = pages.join("用户改名.md");
    fs::rename(&page, &moved).unwrap();
    run(cli.env("PATH", bin).env("TITLE", "新笔记"));
    assert_eq!(fs::read_link(link).unwrap(), pages.join("新笔记.md"));
    assert_eq!(fs::read_to_string(moved).unwrap(), "用户修改");
}

#[test]
#[ignore = "需要网络、yt-dlp、cookies、pi 和模型凭据，会产生真实调用的费用"]
fn pipeline_end_to_end() {
    let (_root, home, config) = setup();
    let pages = config.logseq.graph_dir.join("pages");
    fs::create_dir_all(&pages).unwrap();
    let yt = YtDlp::new("yt-dlp".into(), Some("tests/fixtures/cookies.txt".into()));
    pipeline::run(VIDEO_URL, &yt, &home, &config).unwrap();
    let mut files = fs::read_dir(pages).unwrap();
    let page = files.next().unwrap().unwrap().path();
    assert!(files.next().is_none());
    let markdown = fs::read_to_string(&page).unwrap();
    assert!(markdown.contains(&format!("source:: {VIDEO_URL}")));
    assert!(markdown.starts_with("tags:: "));
    assert!(markdown.contains("\ndate:: [["));
    assert_eq!(
        fs::read_link(home.root().join("links/BV1X9sA6FEjZ")).unwrap(),
        page
    );
}
