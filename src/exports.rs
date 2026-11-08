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
            Self::Viewport => "viewport",
            Self::Pixels => "pixels",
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

#[cfg(test)]
mod tests {
    use super::*;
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
