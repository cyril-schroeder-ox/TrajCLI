//! New installations use TrajCLI paths; existing installations keep their data.
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub fn compatible_directory(root: &Path, current: &str, previous: &str) -> PathBuf {
    let path = root.join(current);
    let legacy = root.join(previous);
    if !path.exists() && legacy.is_dir() {
        legacy
    } else {
        path
    }
}

pub fn directory(variable: &str, fallback: &str) -> PathBuf {
    let root = std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback)
        });
    compatible_directory(&root, "trajcli", "proteinview")
}

pub fn views_directory() -> PathBuf {
    compatible_directory(Path::new(""), "trajcli-views", "proteinview-views")
}

/// Explicit new variables take precedence, including an explicitly empty value.
pub fn var_os(name: &str) -> Option<OsString> {
    std::env::var_os(name).or_else(|| {
        name.strip_prefix("TRAJCLI_")
            .and_then(|suffix| std::env::var_os(format!("PROTEINVIEW_{suffix}")))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_preferences_are_reused_without_creating_or_moving_files() {
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(
            compatible_directory(temp.path(), "trajcli", "proteinview"),
            temp.path().join("trajcli")
        );
        let legacy = temp.path().join("proteinview");
        std::fs::create_dir(&legacy).unwrap();
        std::fs::write(legacy.join("keyboard.json"), "swiss").unwrap();
        assert_eq!(
            compatible_directory(temp.path(), "trajcli", "proteinview"),
            legacy
        );
        assert!(!temp.path().join("trajcli").exists());
        std::fs::create_dir(temp.path().join("trajcli")).unwrap();
        assert_eq!(
            compatible_directory(temp.path(), "trajcli", "proteinview"),
            temp.path().join("trajcli")
        );
        assert_eq!(
            std::fs::read_to_string(legacy.join("keyboard.json")).unwrap(),
            "swiss"
        );
    }
}
