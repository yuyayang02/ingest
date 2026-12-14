use std::{
    env, fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::symlink as symlink_file;
#[cfg(windows)]
use std::os::windows::fs::symlink_file;

use anyhow::{Context, Result, bail};

use crate::video::Video;

pub(crate) struct Home {
    root: PathBuf,
}

impl Home {
    const CONFIG_FILE: &str = "config.toml";
    const COOKIES_FILE: &str = "cookies.txt";
    const LINKS_DIR: &str = "links";
    const DEFAULT_DIR: &str = ".ingest";

    pub(crate) fn resolve() -> Result<Self> {
        let root = match env::var_os("INGEST_HOME").filter(|s| !s.is_empty()) {
            Some(path) => PathBuf::from(path),
            None => env::home_dir()
                .context("cannot locate home directory; set INGEST_HOME")?
                .join(Self::DEFAULT_DIR),
        };
        Ok(Self::at(root))
    }

    fn at(root: PathBuf) -> Self {
        Self { root }
    }

    pub(crate) fn config(&self) -> PathBuf {
        self.root.join(Self::CONFIG_FILE)
    }

    pub(crate) fn cookies(&self) -> Option<PathBuf> {
        let path = self.root.join(Self::COOKIES_FILE);
        path.is_file().then_some(path)
    }

    pub(crate) fn link(&self, video: &Video) -> Link {
        Link {
            path: self.root.join(Self::LINKS_DIR).join(video.bv()),
        }
    }
}

pub(crate) struct Link {
    path: PathBuf,
}

enum State {
    Missing,
    Valid,
    Stale,
    Occupied,
}

impl Link {
    fn state(&self) -> Result<State> {
        match fs::symlink_metadata(&self.path) {
            Ok(meta) if !meta.is_symlink() => return Ok(State::Occupied),
            Ok(_) => {}
            Err(err) if err.kind() == ErrorKind::NotFound => return Ok(State::Missing),
            Err(err) => {
                return Err(err).with_context(|| format!("cannot inspect {}", self.path.display()));
            }
        }
        match fs::metadata(&self.path) {
            Ok(target) if target.is_file() => Ok(State::Valid),
            Ok(target) if target.is_dir() => Ok(State::Stale),
            Ok(_) => Ok(State::Occupied),
            Err(err) if err.kind() == ErrorKind::NotFound => Ok(State::Stale),
            Err(err) => Err(err).with_context(|| format!("cannot follow {}", self.path.display())),
        }
    }

    pub(crate) fn is_valid(&self) -> Result<bool> {
        Ok(matches!(self.state()?, State::Valid))
    }

    pub(crate) fn record(&self, page: &Path) -> Result<()> {
        match self.state()? {
            State::Valid => return Ok(()),
            State::Occupied => bail!("refusing to replace {}", self.path.display()),
            State::Missing => {
                let dir = self.path.parent().context("missing link directory")?;
                fs::create_dir_all(dir)
                    .with_context(|| format!("failed to create {}", dir.display()))?;
            }
            State::Stale => fs::remove_file(&self.path)
                .with_context(|| format!("failed to remove stale link {}", self.path.display()))?,
        }
        symlink_file(page, &self.path)
            .with_context(|| format!("failed to create {}", self.path.display()))
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    fn link(dir: &Path) -> Link {
        Link {
            path: dir.join("link"),
        }
    }

    #[test]
    fn missing_link_is_created_only_on_record() -> Result<()> {
        let dir = tempdir()?;
        let home = Home::at(dir.path().join("home"));
        let video = Video::parse("https://www.bilibili.com/video/BV1X9sA6FEjZ")?;
        let link = home.link(&video);
        let page = dir.path().join("note.md");
        fs::write(&page, "note")?;

        assert!(!link.is_valid()?);
        assert!(!home.root.exists());
        link.record(&page)?;
        assert_eq!(fs::read_link(link.path)?, page);
        Ok(())
    }

    #[test]
    fn valid_link_is_kept() -> Result<()> {
        let dir = tempdir()?;
        let link = link(dir.path());
        let page = dir.path().join("original.md");
        symlink_file(&page, &link.path)?;
        assert!(!link.is_valid()?);

        fs::write(&page, "note")?;
        assert!(link.is_valid()?);
        link.record(&dir.path().join("new.md"))?;
        assert_eq!(fs::read_link(link.path)?, page);
        Ok(())
    }

    #[test]
    fn replaces_link_to_directory_but_keeps_directory() -> Result<()> {
        let dir = tempdir()?;
        let link = link(dir.path());
        let old = dir.path().join("old.md");
        let new = dir.path().join("new.md");
        fs::create_dir(&old)?;
        symlink_file(&old, &link.path)?;
        fs::write(&new, "note")?;

        assert!(!link.is_valid()?);
        link.record(&new)?;
        assert_eq!(fs::read_link(link.path)?, new);
        assert!(old.is_dir());
        Ok(())
    }

    #[test]
    fn occupied_path_is_protected() -> Result<()> {
        let dir = tempdir()?;
        let link = link(dir.path());
        fs::create_dir(&link.path)?;

        assert!(!link.is_valid()?);
        assert!(link.record(&dir.path().join("note.md")).is_err());
        assert!(link.path.is_dir());
        Ok(())
    }

    #[test]
    fn symlink_loop_is_not_deleted() -> Result<()> {
        let dir = tempdir()?;
        let link = link(dir.path());
        symlink_file(&link.path, &link.path)?;

        assert!(link.is_valid().is_err());
        assert!(link.record(&dir.path().join("note.md")).is_err());
        assert_eq!(fs::read_link(&link.path)?, link.path);
        Ok(())
    }
}
