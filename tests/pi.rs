use ingest::pi::{self, PiConfig};

#[test]
#[ignore = "需要本机安装 pi、有效的模型凭据，并会产生一次真实调用的费用"]
fn generate_follows_output_contract() {
    let transcript = std::fs::read_to_string("tests/fixtures/transcript.txt")
        .expect("provide tests/fixtures/transcript.txt for the live pi test");
    let cfg = PiConfig {
        model: "deepseek-flash".into(),
        thinking: None,
    };
    let note = pi::generate(&transcript, &cfg).expect("note generation failed");
    assert!(!note.title.is_empty());
    assert!(!note.tags.is_empty());
    assert!(note.body.starts_with("- "));
}
