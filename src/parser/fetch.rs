//! Public archive downloads reuse the existing Python interpreter, without an
//! additional HTTP/TLS runtime in the viewer. Cached files survive saved views.
use anyhow::{Context, Result, ensure};
use std::{path::PathBuf, process::Command};
#[derive(serde::Deserialize)]
pub struct Fetched {
    pub path: PathBuf,
    pub provider: String,
    pub accession: String,
    pub metadata: serde_json::Value,
}
pub fn fetch_structure(identifier: &str, python: &str) -> Result<Fetched> {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".cache")
        })
        .join("proteinview/structures");
    let output = Command::new(python)
        .arg("-c")
        .arg(include_str!("../structure_fetch.py"))
        .arg(identifier)
        .arg("--cache")
        .arg(&cache)
        .output()
        .context("Start structure downloader with --python")?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let fetched: Fetched =
        serde_json::from_slice(&output.stdout).context("Read downloaded structure metadata")?;
    ensure!(fetched.path.is_file(), "Downloaded structure is missing");
    Ok(fetched)
}
