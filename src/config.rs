use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::{logseq, pi};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Config {
    pub pi: pi::Config,
    pub logseq: logseq::Config,
}

impl Config {
    pub(crate) fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("failed to read config file: {}", path.display()))?;
        Self::parse(&text)
            .with_context(|| format!("failed to parse config file: {}", path.display()))
    }

    fn parse(text: &str) -> Result<Self> {
        let config: Self = toml::from_str(text)?;
        ensure!(
            !config.pi.model.trim().is_empty(),
            "pi.model cannot be blank"
        );
        ensure!(
            config.logseq.pages_dir.is_absolute(),
            "logseq.pages_dir must be an absolute path (`~` is not expanded)"
        );
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_config() {
        for text in [
            "pi.model = '  '\nlogseq.pages_dir = '/notes'",
            "pi.model = 'test'\nlogseq.pages_dir = 'notes'",
            "pi.model = 'test'\nlogseq.graph_dir = '/graph'",
            "pi.model = 'test'\nlogseq.pages_dir = '/notes'\npi.extra = 1",
        ] {
            assert!(Config::parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn example_config_is_valid() {
        // 路径相对 src/config.rs，编译期嵌入
        Config::parse(include_str!("../config.example.toml")).unwrap();
    }
}
