//! One opt-in rolling session backup, using the normal state writer.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn directory(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback)
        })
        .join("proteinview")
}
pub fn state_path() -> PathBuf {
    directory("XDG_STATE_HOME", ".local/state").join("latest-session.pvstate.json.gz")
}
fn config_path() -> PathBuf {
    directory("XDG_CONFIG_HOME", ".config").join("backup.json")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub enabled: bool,
    pub minutes: u16,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            minutes: 5,
        }
    }
}
impl Settings {
    fn validate(self) -> Result<()> {
        ensure!(
            (1..=1440).contains(&self.minutes),
            "Backup interval must be 1..1440 minutes"
        );
        Ok(())
    }
    pub fn load() -> Result<Self> {
        let path = config_path();
        let value = match std::fs::read(&path) {
            Ok(bytes) => {
                ensure!(bytes.len() <= 1024, "Backup settings exceed 1 KiB");
                serde_json::from_slice(&bytes).context("Read backup settings")?
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e).context("Read backup settings"),
        };
        value.validate()?;
        Ok(value)
    }
    pub fn save(self) -> Result<()> {
        self.validate()?;
        let path = config_path();
        let parent = path.parent().context("Backup settings directory missing")?;
        std::fs::create_dir_all(parent)?;
        let file = tempfile::NamedTempFile::new_in(parent)?;
        std::fs::write(file.path(), serde_json::to_vec_pretty(&self)?)?;
        file.as_file().sync_all()?;
        file.persist(path)
            .map_err(|e| e.error)
            .context("Save backup preference")?;
        Ok(())
    }
    pub fn edit(&mut self, key: crossterm::event::KeyEvent, row: usize) {
        use crossterm::event::KeyCode;
        match (row, key.code) {
            (7, KeyCode::Left | KeyCode::Right | KeyCode::Char(' ')) => {
                self.enabled = !self.enabled
            }
            (7, KeyCode::Char('r')) => self.enabled = false,
            (8, KeyCode::Char('r')) => self.minutes = 5,
            (8, KeyCode::Left) => self.minutes = self.minutes.saturating_sub(1).max(1),
            (8, KeyCode::Right) => self.minutes = (self.minutes + 1).min(1440),
            _ => {}
        }
    }
}

/// Explicit input files must identify the backed-up session, never another dataset.
pub fn check_sources(
    source: &crate::visualization_state::Source,
    topology: Option<&str>,
    trajectory: Option<&str>,
) -> Result<()> {
    source.check_files()?;
    if let Some(path) = topology {
        ensure!(
            Path::new(path).canonicalize()? == source.topology.canonicalize()?,
            "--backup belongs to a different topology; use --apply-state for settings only"
        );
    }
    if let Some(path) = trajectory {
        ensure!(
            source.trajectory.as_ref().is_some_and(
                |saved| saved.canonicalize().ok() == Path::new(path).canonicalize().ok()
            ),
            "--backup belongs to a different trajectory"
        );
    }
    Ok(())
}

pub struct Scheduler {
    pub settings: Settings,
    pub status: String,
    last: Instant,
    requested: bool,
    inflight: bool,
}
impl Scheduler {
    pub fn new(settings: Settings, now: Instant) -> Self {
        Self {
            settings,
            status: String::new(),
            last: now,
            requested: false,
            inflight: false,
        }
    }
    pub fn configure(&mut self, settings: Settings, now: Instant) {
        self.settings = settings;
        self.last = now;
    }
    pub fn active(&self) -> bool {
        self.inflight
    }
    pub fn request(&mut self) {
        self.status = "Backup requested".into();
        self.requested = true;
    }
    pub fn due(&self, now: Instant, ready: bool) -> bool {
        ready
            && !self.inflight
            && (self.requested
                || (self.settings.enabled
                    && now.duration_since(self.last)
                        >= Duration::from_secs(u64::from(self.settings.minutes) * 60)))
    }
    pub fn started(&mut self, now: Instant, result: Result<()>) {
        self.last = now;
        self.requested = false;
        match result {
            Ok(()) => {
                self.inflight = true;
                self.status = "Saving latest session backup…".into();
            }
            Err(e) => self.status = format!("Backup failed: {e:#}"),
        }
    }
    pub fn observe(&mut self, manager: &crate::visualization_state::Manager) {
        if self.inflight && !manager.busy() {
            self.inflight = false;
            self.status = if manager.message.starts_with("Saved ") {
                "Latest session backup saved".into()
            } else {
                format!("Backup failed: {}", manager.message)
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_off_interval_and_deferral_do_not_pause_or_accumulate_jobs() {
        let now = Instant::now();
        let later = now + Duration::from_secs(300);
        let mut s = Scheduler::new(Settings::default(), now);
        assert!(!s.due(later, true));
        s.configure(
            Settings {
                enabled: true,
                minutes: 5,
            },
            now,
        );
        assert!(!s.due(later - Duration::from_millis(1), true));
        assert!(!s.due(later, false));
        assert!(s.due(later, true));
        s.started(later, Ok(()));
        assert!(!s.due(later + Duration::from_secs(600), true));
        s.observe(&crate::visualization_state::Manager::default());
        assert!(s.status.starts_with("Backup failed"));
        assert!(!s.due(later, true));
        s.request();
        assert!(s.due(later, true));
        assert!(
            Settings {
                enabled: true,
                minutes: 0
            }
            .validate()
            .is_err()
        );
        assert!(
            Settings {
                enabled: false,
                minutes: 1441
            }
            .validate()
            .is_err()
        );
    }
}
