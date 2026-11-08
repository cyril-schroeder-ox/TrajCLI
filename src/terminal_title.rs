//! A terminal-only presence signal: no coordinates or client commands cross it.
//!
//! The optional Mac companion observes this title through Terminal's local API.
//! A one-second elapsed-time update lets it release the font if SSH/the viewer
//! dies and leaves a stale title. This never invalidates the molecular raster.
use crate::app::RenderMode;
use crossterm::{execute, terminal::SetTitle};
use std::{
    io::Write,
    time::{Duration, Instant},
};

pub struct Session<W: Write> {
    output: W,
    enabled: bool,
    pushed: bool,
    started: Instant,
    previous: Option<(&'static str, u64)>,
}
impl<W: Write> Session<W> {
    pub fn new(output: W, enabled: bool) -> Self {
        Self {
            output,
            enabled,
            pushed: false,
            started: Instant::now(),
            previous: None,
        }
    }
    pub fn update(&mut self, mode: RenderMode) {
        self.update_at(mode, self.started.elapsed());
    }
    fn update_at(&mut self, mode: RenderMode, elapsed: Duration) {
        if !self.enabled {
            return;
        }
        let name = match mode {
            RenderMode::Braille => "Braille",
            RenderMode::Octant => "Octant",
            RenderMode::Ascii => "ASCII",
            RenderMode::Blocks => "Blocks",
            RenderMode::HalfBlock => "Shaded",
            RenderMode::FullHD => "FullHD",
        };
        let seconds = elapsed.as_secs();
        if self.previous == Some((name, seconds)) {
            return;
        }
        if !self.pushed {
            if self.output.write_all(b"\x1b[22;0t").is_err() {
                return;
            }
            self.pushed = true;
        }
        let title = format!(
            "ProteinView · {name} · {:02}:{:02}",
            seconds / 60,
            seconds % 60
        );
        if execute!(self.output, SetTitle(title)).is_ok() {
            self.previous = Some((name, seconds));
        }
    }
}
impl<W: Write> Drop for Session<W> {
    fn drop(&mut self) {
        if self.pushed {
            // The explicit end title releases the lease even on a terminal that
            // ignores the title stack. Supporting terminals restore the shell's
            // own title without reporting it to the remote application.
            let _ = execute!(self.output, SetTitle("ProteinView · stopped"));
            let _ = self.output.write_all(b"\x1b[23;0t");
            let _ = self.output.flush();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn title_lifetime_is_scoped_and_does_not_write_per_frame() {
        let mut output = Vec::new();
        {
            let mut session = Session::new(&mut output, true);
            session.update_at(RenderMode::Braille, Duration::ZERO);
            let first = session.output.len();
            for ms in 1..1000 {
                session.update_at(RenderMode::Braille, Duration::from_millis(ms));
            }
            assert_eq!(session.output.len(), first);
            session.update_at(RenderMode::Octant, Duration::from_secs(1));
            assert!(session.output.len() > first);
        }
        let text = String::from_utf8(output).unwrap();
        assert_eq!(text.matches("\x1b[22;0t").count(), 1);
        assert!(text.contains("ProteinView · Braille · 00:00"));
        assert!(text.contains("ProteinView · Octant · 00:01"));
        assert!(text.ends_with("\x1b[23;0t"));
    }
    #[test]
    fn disabled_title_has_no_output() {
        let mut output = Vec::new();
        {
            let mut session = Session::new(&mut output, false);
            session.update_at(RenderMode::Braille, Duration::from_secs(5));
        }
        assert!(output.is_empty());
    }
}
