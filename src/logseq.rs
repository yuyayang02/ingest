use std::{fmt::Write as _, io::Write as _, path::PathBuf};

use anyhow::Context;
use chrono::NaiveDate;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LogseqConfig {
    pub graph_dir: PathBuf,
}

impl LogseqConfig {
    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            self.graph_dir.join("pages").is_dir(),
            "{} is not a valid Logseq graph directory (no pages/); \
             check [logseq] graph_dir (use an absolute path, `~` is not expanded)",
            self.graph_dir.display()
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
    fn to_logseq_page(&self) -> String {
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
}

pub(crate) fn write_page(page: &Page, config: &LogseqConfig) -> anyhow::Result<PathBuf> {
    let pages_dir = config.graph_dir.join("pages");
    let name = page_name(page.title)?;
    let target = pages_dir.join(format!("{name}.md"));
    let mut tmp = tempfile::NamedTempFile::new_in(&pages_dir)
        .with_context(|| format!("failed to create temporary page in {}", pages_dir.display()))?;
    tmp.write_all(page.to_logseq_page().as_bytes())
        .with_context(|| format!("failed to write page {}", target.display()))?;
    tmp.persist_noclobber(&target).map_err(|err| {
        if err.error.kind() == std::io::ErrorKind::AlreadyExists {
            anyhow::anyhow!(
                "page already exists, refusing to overwrite {}",
                target.display()
            )
        } else {
            anyhow::Error::new(err.error).context(format!("failed to publish {}", target.display()))
        }
    })?;
    Ok(target)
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
    use std::path::Path;

    use super::*;

    const SOURCE: &str = "https://www.bilibili.com/video/BV1xx";

    fn page<'a>(tags: &'a [String], body: &'a str) -> Page<'a> {
        Page {
            title: "标题",
            source: SOURCE,
            tags,
            date: NaiveDate::from_ymd_opt(2026, 11, 22).unwrap(),
            body,
        }
    }

    fn cfg(graph: &Path) -> LogseqConfig {
        LogseqConfig {
            graph_dir: graph.to_path_buf(),
        }
    }

    fn empty_graph() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("pages")).unwrap();
        dir
    }

    // ---- 页面文本 ----

    #[test]
    fn to_logseq_page_full() {
        let tags = vec!["rust".to_string(), "笔记".to_string()];
        let md = page(&tags, "- ## 摘要\n  - 内容\n").to_logseq_page();

        assert_eq!(
            md,
            "tags:: rust, 笔记\n\
date:: [[2026-11-22]]\n\
source:: https://www.bilibili.com/video/BV1xx\n\
\n\
- ## 摘要\n  - 内容\n"
        );
    }

    #[test]
    fn to_logseq_page_without_tags_starts_with_date() {
        let md = page(&[], "- ## 摘要").to_logseq_page();

        assert!(md.starts_with("date:: [[2026-11-22]]\nsource:: "));
        assert!(!md.contains("tags::"));
    }

    #[test]
    fn source_is_a_page_property_before_the_body() {
        let md = page(&[], "- body").to_logseq_page();

        assert!(md.contains(&format!("\nsource:: {SOURCE}\n")));
        assert!(!md.contains("- Source:"));
        assert!(md.find("source::").unwrap() < md.find("- body").unwrap());
    }

    #[test]
    fn to_logseq_page_trims_body_trailing_whitespace() {
        let md = page(&[], "- a\n\n\n").to_logseq_page();

        assert!(md.ends_with("\n\n- a\n"));
        assert!(!md.ends_with("\n\n\n"));
    }

    #[test]
    fn to_logseq_page_flattens_multiline_values() {
        let tags = vec!["a\nb".to_string()];
        let mut p = page(&tags, "- x");
        p.source = "https://example.com/a\nb";
        let md = p.to_logseq_page();

        assert!(md.starts_with("tags:: a b\n"));
        assert!(md.contains("\nsource:: https://example.com/a b\n"));
    }

    #[test]
    fn date_is_zero_padded() {
        let mut p = page(&[], "- x");
        p.date = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();

        assert!(p.to_logseq_page().starts_with("date:: [[2026-01-05]]\n"));
    }

    // ---- 页面名 ----

    #[test]
    fn page_name_replaces_illegal_chars() {
        assert_eq!(page_name("a/b: c?").unwrap(), "a b c");
        assert_eq!(page_name("[[x]] #y").unwrap(), "x y");
        assert_eq!(page_name("  多   空格  ").unwrap(), "多 空格");
    }

    #[test]
    fn rejects_invalid_page_names() {
        assert!(page_name("///").is_err());
        assert!(page_name(&"字".repeat(51)).is_err());
    }

    // ---- 图谱校验 ----

    #[test]
    fn validate_accepts_graph_with_pages() {
        let dir = empty_graph();

        cfg(dir.path()).validate().unwrap();
    }

    #[test]
    fn validate_rejects_missing_dir() {
        let dir = tempfile::tempdir().unwrap();

        let err = cfg(&dir.path().join("typo")).validate().unwrap_err();

        assert!(format!("{err:#}").contains("no pages"));
    }

    #[test]
    fn validate_rejects_dir_without_pages_subdir() {
        let dir = tempfile::tempdir().unwrap(); // 存在，但不是图谱

        assert!(cfg(dir.path()).validate().is_err());
    }

    // ---- 写入 ----

    #[test]
    fn write_page_creates_file_and_leaves_no_tmp() {
        let dir = empty_graph();
        let graph = dir.path();

        let tags = vec!["t".to_string()];
        let path = write_page(&page(&tags, "- ## 摘要"), &cfg(graph)).unwrap();

        assert_eq!(path, graph.join("pages").join("标题.md"));
        let content = std::fs::read_to_string(&path).unwrap();
        assert!(content.starts_with("tags:: t\n"));
        assert!(content.contains(&format!("source:: {SOURCE}\n")));

        assert_eq!(std::fs::read_dir(graph.join("pages")).unwrap().count(), 1);
    }

    #[test]
    fn never_overwrites_an_existing_page_even_after_title_cleaning() {
        let dir = empty_graph();
        let cfg = cfg(dir.path());
        let path = write_page(&page(&[], "- old"), &cfg).unwrap();
        std::fs::write(&path, "我的手写笔记").unwrap();
        let mut other = page(&[], "- new");
        other.source = "https://www.bilibili.com/video/BV1xxxxxxxxx";
        other.title = "标题?";
        for candidate in [page(&[], "- new"), other] {
            let err = write_page(&candidate, &cfg).unwrap_err();
            assert!(err.to_string().contains("already exists"));
            assert_eq!(std::fs::read_to_string(&path).unwrap(), "我的手写笔记");
        }
        assert_eq!(
            std::fs::read_dir(dir.path().join("pages")).unwrap().count(),
            1
        );
    }

    #[test]
    fn write_page_does_not_create_missing_pages_dir() {
        let dir = tempfile::tempdir().unwrap(); // 没有 pages/

        assert!(write_page(&page(&[], "- x"), &cfg(dir.path())).is_err());
        assert!(!dir.path().join("pages").exists());
    }
}
