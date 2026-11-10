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
    previous: Option<(&'static str, u64, u64, u64)>,
    download_request: u64,
    export_ready: u64,
}
impl<W: Write> Session<W> {
    pub fn new(output: W, enabled: bool) -> Self {
        Self {
            output,
            enabled,
            pushed: false,
            started: Instant::now(),
            previous: None,
            download_request: 0,
            export_ready: 0,
        }
    }
    /// A fixed local-companion request; no host, path or command crosses it.
    pub fn configure_downloads(&mut self) {
        self.download_request = self.download_request.wrapping_add(1);
    }
    /// Announce only a completed export, never an in-progress recording.
    pub fn export_saved(&mut self) {
        self.export_ready = self.export_ready.wrapping_add(1);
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
            RenderMode::FineDots => "FineDots",
            RenderMode::Octant => "Octant",
            RenderMode::Ascii => "ASCII",
            RenderMode::Quadrant => "Quadrant",
            RenderMode::HalfBlock => "Shaded",
            RenderMode::FullHD => "FullHD",
        };
        self.update_name(name, elapsed);
    }
    fn update_name(&mut self, name: &'static str, elapsed: Duration) {
        if !self.enabled {
            return;
        }
        let seconds = elapsed.as_secs();
        if self.previous == Some((name, seconds, self.download_request, self.export_ready)) {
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
        let title = if self.download_request > 0 {
            format!("{title} · downloads {}", self.download_request)
        } else {
            title
        };
        let title = if self.export_ready > 0 {
            format!("{title} · export {}", self.export_ready)
        } else {
            title
        };
        if execute!(self.output, SetTitle(title)).is_ok() {
            self.previous = Some((name, seconds, self.download_request, self.export_ready));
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
/// Startup heartbeat returns the same title session before raw-mode rendering.
/// This preserves one title/font lifetime without concurrent TUI/title writers.
pub struct Loading {
    stop: Option<std::sync::mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<Session<std::io::Stdout>>>,
    local: Option<Session<std::io::Stdout>>,
}
impl Loading {
    pub fn new(enabled: bool) -> Self {
        if !enabled {
            return Self {
                stop: None,
                thread: None,
                local: Some(Session::new(std::io::stdout(), false)),
            };
        }
        let (stop, receive) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let mut session = Session::new(std::io::stdout(), true);
            loop {
                session.update_name("Starting", session.started.elapsed());
                if !matches!(
                    receive.recv_timeout(Duration::from_secs(1)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
            session
        });
        Self {
            stop: Some(stop),
            thread: Some(thread),
            local: None,
        }
    }
    pub fn finish(mut self) -> Session<std::io::Stdout> {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        self.thread
            .take()
            .map(|t| t.join().expect("title heartbeat"))
            .or_else(|| self.local.take())
            .expect("title session")
    }
}
impl Drop for Loading {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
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
    fn export_signals_are_fixed_counters_and_do_not_repeat_within_a_second() {
        let mut output = Vec::new();
        let mut session = Session::new(&mut output, true);
        session.update_at(RenderMode::Ascii, Duration::ZERO);
        assert!(!String::from_utf8_lossy(session.output).contains("export"));
        session.export_saved();
        session.configure_downloads();
        session.update_at(RenderMode::Ascii, Duration::ZERO);
        assert!(String::from_utf8_lossy(session.output).contains(" · downloads 1 · export 1"));
        let length = session.output.len();
        session.update_at(RenderMode::Ascii, Duration::ZERO);
        assert_eq!(length, session.output.len());
        session.export_saved();
        session.update_at(RenderMode::Quadrant, Duration::ZERO);
        assert!(String::from_utf8_lossy(session.output).contains(" · export 2"));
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
