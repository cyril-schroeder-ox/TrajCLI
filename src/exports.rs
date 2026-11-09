//! Shared export destinations and appearance choices. No transfer runs in the renderer.
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Style {
    Viewport,
    Pixels,
}
impl Style {
    pub fn label(self) -> &'static str {
        match self {
            Self::Viewport => "Terminal view",
            Self::Pixels => "Smooth render",
        }
    }
    pub fn other(self) -> Self {
        match self {
            Self::Viewport => Self::Pixels,
            Self::Pixels => Self::Viewport,
        }
    }
}

pub fn path(name: &str, directory: Option<&Path>) -> Result<PathBuf> {
    let path = if let Some(rest) = name.strip_prefix("~/") {
        PathBuf::from(std::env::var_os("HOME").context("Home directory is unavailable")?).join(rest)
    } else {
        PathBuf::from(name)
    };
    Ok(if path.is_absolute() {
        path
    } else if let Some(directory) = directory {
        directory.join(path)
    } else {
        path
    })
}

pub fn directory(path: Option<&Path>) -> Result<Option<PathBuf>> {
    path.map(|p| {
        let destination = self::path(&p.to_string_lossy(), None)?;
        std::fs::create_dir_all(&destination).context("Create export directory")?;
        destination
            .canonicalize()
            .context("Resolve export directory")
    })
    .transpose()
}

/// Confirmation belongs to the exact destination being replaced. Default: No.
pub struct ReplacePrompt {
    pub path: PathBuf,
    yes: bool,
}
impl ReplacePrompt {
    pub fn new(path: PathBuf) -> Self {
        Self { path, yes: false }
    }
    pub fn handle(&mut self, key: crossterm::event::KeyEvent) -> Option<bool> {
        use crossterm::event::KeyCode;
        if !crate::shortcuts::plain(key) {
            return None;
        }
        match key.code {
            KeyCode::Esc => Some(false),
            KeyCode::Enter => Some(self.yes),
            KeyCode::Left | KeyCode::Right => {
                self.yes = !self.yes;
                None
            }
            _ => None,
        }
    }
    pub fn text(&self) -> &'static str {
        if self.yes {
            "Replace existing file? [Yes]  No   (Left/Right, Enter; Esc cancels)"
        } else {
            "Replace existing file?  Yes  [No]  (Left/Right, Enter; Esc cancels)"
        }
    }
}

/// Encode beside the destination, then commit atomically. Failed encoding never
/// truncates the old file; replacement is enabled only by a confirmed UI action.
pub fn commit(file: tempfile::NamedTempFile, path: &Path, replace: bool) -> Result<()> {
    if replace {
        file.persist(path)
    } else {
        file.persist_noclobber(path)
    }
    .map_err(|e| e.error)
    .context("Commit completed export")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replace_confirmation_defaults_to_no_and_atomic_commit_requires_approval() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("image.png");
        std::fs::write(&path, b"old image").unwrap();
        let mut prompt = ReplacePrompt::new(path.clone());
        assert_eq!(
            prompt.handle(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)),
            Some(false)
        );
        assert_eq!(
            {
                prompt.handle(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
                prompt.handle(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
            },
            Some(true)
        );
        let output = tempfile::NamedTempFile::new_in(temp.path()).unwrap();
        std::fs::write(output.path(), b"new image").unwrap();
        assert!(commit(output, &path, false).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"old image");
        let output = tempfile::NamedTempFile::new_in(temp.path()).unwrap();
        std::fs::write(output.path(), b"new image").unwrap();
        commit(output, &path, true).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"new image");
    }

    #[test]
    fn relative_exports_use_the_chosen_directory_and_absolute_paths_keep_their_destination() {
        assert_eq!(
            path("image.png", Some(Path::new("/exports"))).unwrap(),
            Path::new("/exports/image.png")
        );
        assert_eq!(
            path("/other/image.png", Some(Path::new("/exports"))).unwrap(),
            Path::new("/other/image.png")
        );
    }
}
