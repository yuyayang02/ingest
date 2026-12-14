use std::{fmt::Write as _, io::Write as _, path::PathBuf};

use anyhow::Context;
use chrono::NaiveDate;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Config {
    pub pages_dir: PathBuf,
}

impl Config {
    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.pages_dir.is_dir(),
            "logseq.pages_dir must be an existing directory: {}",
            self.pages_dir.display()
        );
        Ok(())
    }
}

pub(crate) struct Page<'a> {
    pub title: &'a str,
    pub source: &'a str,
    pub tags: &'a [String],
    pub date: NaiveDate,
    pub body: &'a str,
}

impl Page<'_> {
    fn render(&self) -> String {
        let mut s = String::new();

        if !self.tags.is_empty() {
            let tags = self
                .tags
                .iter()
                .map(|t| one_line(t))
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(s, "tags:: {tags}").unwrap();
        }
        writeln!(s, "date:: [[{}]]", self.date.format("%Y-%m-%d")).unwrap();
        writeln!(s, "source:: {}", one_line(self.source)).unwrap();
        writeln!(s).unwrap();

        writeln!(s, "{}", self.body.trim_end()).unwrap();

        s
    }

    pub(crate) fn write(&self, config: &Config) -> anyhow::Result<PathBuf> {
        let pages_dir = &config.pages_dir;
        let name = page_name(self.title)?;
        let target = pages_dir.join(format!("{name}.md"));
        let mut tmp = tempfile::NamedTempFile::new_in(pages_dir).with_context(|| {
            format!("failed to create temporary page in {}", pages_dir.display())
        })?;
        tmp.write_all(self.render().as_bytes())
            .with_context(|| format!("failed to write page {}", target.display()))?;
        tmp.persist_noclobber(&target).map_err(|err| {
            if err.error.kind() == std::io::ErrorKind::AlreadyExists {
                anyhow::anyhow!(
                    "page already exists, refusing to overwrite {}",
                    target.display()
                )
            } else {
                anyhow::Error::new(err.error)
                    .context(format!("failed to publish {}", target.display()))
            }
        })?;
        Ok(target)
    }
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn page_name(title: &str) -> anyhow::Result<String> {
    let cleaned: String = title
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '[' | ']' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let name = one_line(&cleaned);
    anyhow::ensure!(!name.is_empty(), "title is empty after cleaning");
    anyhow::ensure!(name.chars().count() <= 50, "title is too long: {name}");
    Ok(name)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn page(tags: &[String]) -> Page<'_> {
        Page {
            title: "Rust 所有权",
            source: "https://www.bilibili.com/video/BV1X9sA6FEjZ",
            tags,
            date: NaiveDate::from_ymd_opt(2026, 1, 5).unwrap(),
            body: "- 摘要\n  - 内容\n\n",
        }
    }

    #[test]
    fn renders_logseq_page() {
        let expected = "tags:: Rust, 笔记
date:: [[2026-01-05]]
source:: https://www.bilibili.com/video/BV1X9sA6FEjZ

- 摘要
  - 内容
";
        assert_eq!(page(&["Rust".into(), "笔记".into()]).render(), expected);
    }

    #[test]
    fn cleans_page_names() {
        assert_eq!(page_name("[[Rust]] / 所有权?").unwrap(), "Rust 所有权");
        assert!(page_name("///").is_err());
        assert!(page_name(&"字".repeat(51)).is_err());
    }

    #[test]
    fn writes_to_the_configured_directory() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let config = Config {
            pages_dir: dir.path().to_owned(),
        };
        let path = page(&[]).write(&config)?;

        assert_eq!(path, dir.path().join("Rust 所有权.md"));
        assert_eq!(fs::read_dir(dir.path())?.count(), 1);
        Ok(())
    }

    #[test]
    fn never_overwrites_a_page_after_title_cleaning() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let config = Config {
            pages_dir: dir.path().to_owned(),
        };
        let path = dir.path().join("Rust 所有权.md");
        fs::write(&path, "我的手写笔记")?;

        let mut note = page(&[]);
        note.title = "Rust 所有权?";
        assert!(note.write(&config).is_err());
        assert_eq!(fs::read_to_string(path)?, "我的手写笔记");
        Ok(())
    }
}
