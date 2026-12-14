use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::{logseq::LogseqConfig, pi::PiConfig};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub pi: PiConfig,
    pub logseq: LogseqConfig,
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read config file: {}", path.display()))?;
        Self::parse(&text)
            .with_context(|| format!("failed to parse config file: {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Self> {
        Ok(toml::from_str(text)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const FULL: &str = r#"
[pi]
model = "deepseek-flash"

[logseq]
graph_dir = "/path/to/your/graph"
"#;

    #[test]
    fn load_reads_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.toml");
        std::fs::write(&path, FULL).unwrap();
        let c = Config::load(&path).unwrap();
        assert_eq!(c.pi.model, "deepseek-flash");
        assert!(c.pi.thinking.is_none());
        assert_eq!(c.logseq.graph_dir, Path::new("/path/to/your/graph"));
    }

    #[test]
    fn optional_thinking_is_passed_through() {
        let text = FULL.replace("[pi]", "[pi]\nthinking = \"medium\"");
        assert_eq!(
            Config::parse(&text).unwrap().pi.thinking.as_deref(),
            Some("medium")
        );
    }

    #[test]
    fn every_field_is_required() {
        // 逐行删掉每个 `key = value`，都应该解析失败
        for line in FULL.lines().filter(|l| l.contains(" = ")) {
            let text = FULL.replacen(&format!("{line}\n"), "", 1);
            let err = Config::parse(&text).unwrap_err();
            assert!(err.to_string().contains(line.split_once(' ').unwrap().0));
        }
    }

    #[test]
    fn rejects_incomplete_or_unknown_config() {
        for text in ["", "[pi]\nmodel='a'", "[logseq]\ngraph_dir='x'"] {
            assert!(Config::parse(text).is_err());
        }
        for text in [
            FULL.replace("\"deepseek-flash\"", "123"),
            format!("{FULL}\n[whisper]"),
        ] {
            assert!(Config::parse(&text).is_err());
        }
    }

    #[test]
    fn unknown_field_is_error_in_every_section() {
        // 只加一个多余字段，不动必填字段，才能单独验证 deny_unknown_fields
        for header in ["[pi]", "[logseq]"] {
            let text = FULL.replace(header, &format!("{header}\nextra = 1"));
            let err = Config::parse(&text).unwrap_err();
            assert!(err.to_string().contains("extra"), "{header}: {err}");
        }
    }

    #[test]
    fn load_missing_file_is_error() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("nope.toml");
        let err = Config::load(&path).unwrap_err();
        assert!(format!("{err:#}").contains("nope.toml"), "{err:#}");
    }

    #[test]
    fn example_config_is_valid() {
        // 路径相对 src/config.rs，编译期嵌入
        Config::parse(include_str!("../config.example.toml")).unwrap();
    }
}
