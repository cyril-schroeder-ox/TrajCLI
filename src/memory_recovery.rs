//! Explicit saved-state handoff to the login-side launcher, never nested srun.
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

static RESTART: AtomicBool = AtomicBool::new(false);
pub fn restart_requested() -> bool {
    RESTART.load(Ordering::Relaxed)
}
pub fn relay_restart() {
    RESTART.store(true, Ordering::Relaxed);
}

#[derive(Default)]
pub struct Menu {
    pub open: bool,
    pub waiting: bool,
    pub saving: bool,
    selected: usize,
    gib: u64,
    message: String,
    refusal: String,
    path: PathBuf,
}
impl Menu {
    pub fn show(&mut self, refusal: crate::resources::Refusal) {
        if self.waiting {
            return;
        }
        self.open = true;
        self.selected = 0;
        self.gib = refusal.suggested_gib.clamp(2, 4096);
        self.refusal = refusal.message;
        self.message.clear();
    }
    fn managed() -> Option<PathBuf> {
        crate::branding::var_os("TRAJCLI_RELAUNCH_FILE")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .and_then(|p| p.parent().map(|p| p.join("resume.pvstate.json.gz")))
    }
    pub fn handle(&mut self, key: KeyEvent) -> bool {
        if key.code == KeyCode::Esc {
            self.open = false;
            self.waiting = false;
            self.saving = false;
        } else if !self.waiting && crate::shortcuts::plain(key) {
            match key.code {
                KeyCode::Up => self.selected = crate::ui::cycle_selection(self.selected, 3, -1),
                KeyCode::Down => self.selected = crate::ui::cycle_selection(self.selected, 3, 1),
                KeyCode::Left if self.selected == 1 => self.gib = self.gib.saturating_sub(1).max(1),
                KeyCode::Right if self.selected == 1 => self.gib = (self.gib + 1).min(4096),
                KeyCode::Enter if self.selected == 0 => self.open = false,
                KeyCode::Enter if self.selected == 2 => {
                    self.saving = false;
                    self.path = Self::managed().unwrap_or_else(|| {
                        crate::backup::state_path().with_file_name(format!(
                            "memory-recovery-{}.pvstate.json.gz",
                            std::process::id()
                        ))
                    });
                    self.waiting = true;
                    self.message =
                        "Waiting for background work, then saving the complete session…".into();
                    return true;
                }
                _ => {}
            }
        }
        false
    }
    pub fn path(&self) -> PathBuf {
        self.path.clone()
    }
    pub fn fail(&mut self, message: String) {
        self.waiting = false;
        self.saving = false;
        self.message = format!("Session kept: {message}");
    }
    pub fn saved(&mut self) -> anyhow::Result<bool> {
        self.waiting = false;
        self.saving = false;
        if Self::managed().is_some() {
            let path = PathBuf::from(crate::branding::var_os("TRAJCLI_RELAUNCH_FILE").unwrap());
            let temp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
            std::fs::write(
                temp.path(),
                serde_json::to_vec(&serde_json::json!({"version":1,"memory_gib":self.gib}))?,
            )?;
            temp.as_file().sync_all()?;
            temp.persist(path).map_err(|e| e.error)?;
            RESTART.store(true, Ordering::Relaxed);
            Ok(true)
        } else {
            // A local run or an existing allocation has no login-side parent.
            // Keep it alive and provide a shell-quoted, data-only resume command.
            let quoted = self.path.to_string_lossy().replace('\'', "'\\''");
            self.message = format!(
                "Saved. In a fresh login shell run:\npv --mem {}G --load-state '{quoted}'\nThis viewer stays open; no allocation was submitted.",
                self.gib
            );
            Ok(false)
        }
    }
    pub fn render(&self, frame: &mut Frame) {
        if !self.open {
            return;
        }
        let area = crate::ui::layout::right_panel(
            frame.area(),
            frame.area().width.min(78),
            frame.area().height.min(24),
        );
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" More memory needed ")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let mut lines = vec![Line::raw(&self.refusal), Line::raw("")];
        for (i, label) in [
            "Continue viewing".into(),
            format!("Requested memory: {} GiB (Left/Right)", self.gib),
            if Self::managed().is_some() {
                "Save session and restart with more memory".into()
            } else {
                "Save session and show recovery command".into()
            },
        ]
        .iter()
        .enumerate()
        {
            lines.push(Line::styled(
                format!("{} {label}", if self.selected == i { ">" } else { " " }),
                Style::default().fg(if self.selected == i {
                    Color::Cyan
                } else {
                    Color::White
                }),
            ));
            lines.push(Line::raw(""));
        }
        lines.push(Line::raw(if Self::managed().is_some() {
            "Restart saves first, releases this allocation and requests a new one. Queueing may take time. Other sessions are unchanged. Retry the refused operation after restoring."
        } else {
            "An existing job cannot grow its memory. Save a recovery view and start a larger viewer from a login shell. Retry the refused operation there."
        }));
        lines.push(Line::raw(
            "The suggestion is an estimate; arrows let you adjust it.",
        ));
        lines.push(Line::raw(&self.message));
        lines.push(Line::raw(
            "Up/Down: choose · Enter: confirm · Esc: keep current session",
        ));
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovery_is_explicit_adjustable_and_cancellable() {
        let mut menu = Menu::default();
        menu.show(crate::resources::Refusal {
            message: "refused".into(),
            suggested_gib: 3,
        });
        assert!(!menu.handle(KeyCode::Enter.into()));
        assert!(!menu.open);
        menu.show(crate::resources::Refusal {
            message: "refused".into(),
            suggested_gib: 3,
        });
        menu.handle(KeyCode::Down.into());
        menu.handle(KeyCode::Right.into());
        assert_eq!(menu.gib, 4);
        menu.handle(KeyCode::Down.into());
        assert!(menu.handle(KeyCode::Enter.into()));
        assert!(menu.waiting);
        menu.handle(KeyCode::Esc.into());
        assert!(!menu.waiting && !menu.open);
        assert!(!restart_requested());
    }
}
