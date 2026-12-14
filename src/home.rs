use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::symlink as symlink_file;
#[cfg(windows)]
use std::os::windows::fs::symlink_file;

use anyhow::{Context, Result};

#[derive(Debug)]
pub struct Home {
    root: PathBuf,
}

impl Home {
    pub fn init() -> Result<Self> {
        let root = match env::var_os("INGEST_HOME").filter(|s| !s.is_empty()) {
            Some(path) => PathBuf::from(path),
            None => env::home_dir()
                .context("cannot locate home directory; set INGEST_HOME")?
                .join(".ingest"),
        };
        Self::at(root)
    }

    pub fn at(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)
            .with_context(|| format!("failed to create directory {}", root.display()))?;
        Ok(Self { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn link(&self, bv: &str) -> PathBuf {
        self.root.join("links").join(bv)
    }

    pub(crate) fn has_page(&self, bv: &str) -> bool {
        let link = self.link(bv);
        link.is_symlink() && link.is_file()
    }

    pub(crate) fn link_page(&self, bv: &str, page: &Path) -> Result<()> {
        let link = self.link(bv);
        fs::create_dir_all(self.root.join("links"))?;
        if link.is_symlink() {
            if link.try_exists()? {
                return Ok(());
            }
            fs::remove_file(&link)?;
        }
        symlink_file(std::path::absolute(page)?, &link)
            .with_context(|| format!("failed to create {}", link.display()))
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn at_creates_only_the_root() {
        let t = tempdir().unwrap();
        let root = t.path().join("nested").join("ingest");
        let home = Home::at(&root).unwrap();
        assert_eq!(home.root(), root);
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    }

    #[test]
    fn at_fails_when_root_is_a_file() {
        let t = tempdir().unwrap();
        let file = t.path().join("not_a_dir");
        fs::write(&file, "").unwrap();
        let err = Home::at(&file).unwrap_err();
        assert!(format!("{err:#}").contains("failed to create directory"));
    }

    #[test]
    fn link_follows_existence_not_page_content() {
        let t = tempdir().unwrap();
        let home = Home::at(t.path()).unwrap();
        let page = t.path().join("title.md");
        fs::write(&page, "note").unwrap();
        home.link_page("BV1", &page).unwrap();
        fs::write(&page, "user edits").unwrap();
        assert!(home.has_page("BV1"));
        assert!(!home.has_page("BV2"));

        let moved = t.path().join("moved.md");
        fs::rename(&page, &moved).unwrap();
        assert!(!home.has_page("BV1"));
        let new_page = t.path().join("new.md");
        fs::write(&new_page, "replacement").unwrap();
        home.link_page("BV1", &new_page).unwrap();
        assert_eq!(fs::read_link(home.link("BV1")).unwrap(), new_page);
        assert_eq!(fs::read_to_string(moved).unwrap(), "user edits");
        fs::remove_file(new_page).unwrap();
        assert!(!home.has_page("BV1"));
    }

    #[test]
    fn ordinary_files_are_not_links_and_are_never_replaced() {
        let t = tempdir().unwrap();
        let home = Home::at(t.path()).unwrap();
        fs::create_dir(t.path().join("links")).unwrap();
        fs::write(home.link("BV1"), "keep").unwrap();
        assert!(!home.has_page("BV1"));
        assert!(home.link_page("BV1", &t.path().join("note.md")).is_err());
        assert_eq!(fs::read_to_string(home.link("BV1")).unwrap(), "keep");
    }
}
