use ingest::ytdlp::YtDlp;

const VIDEO_URL: &str = "https://www.bilibili.com/video/BV1X9sA6FEjZ";

#[test]
#[ignore = "需要网络、本机 yt-dlp 和有效 cookies"]
fn download_subs_with_cookies() {
    let yt = YtDlp::new("yt-dlp".into(), Some("tests/fixtures/cookies.txt".into()));
    let subs = yt.download_subs(VIDEO_URL).unwrap();
    assert!(subs.contains("-->"), "expected SRT subtitles with cookies");
}
