use crate::trajectory::Trajectory;
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use std::time::{Duration, Instant};

/// Controls change rarely; frame/time counters refresh at most ten times a second.
/// The terminal still receives only changed cells through Ratatui's diff.
#[derive(Default)]
pub struct TrajectoryHeader {
    pub text: String,
    key: Option<[u64; 8]>,
    frame: usize,
    last_refresh: Option<Instant>,
    error: Option<String>,
    present_window: Option<Instant>,
    presented: usize,
    sent_fps: f64,
}

impl TrajectoryHeader {
    pub fn update(&mut self, reader: &Trajectory, force: bool) -> bool {
        let key = [
            reader.playing as u64,
            reader.reverse as u64,
            reader.looping as u64,
            reader.speed as u64,
            reader.stride as u64,
            reader.aligned as u64,
            reader.topology.frames as u64,
            reader.error.is_some() as u64,
        ];
        let elapsed = self
            .last_refresh
            .map(|t| t.elapsed())
            .unwrap_or(Duration::MAX);
        if force
            || self.key != Some(key)
            || self.error != reader.error
            || ((reader.playing || reader.frame != self.frame)
                && elapsed >= Duration::from_millis(100))
        {
            if self.key.map(|k| k[0]) != Some(reader.playing as u64) {
                self.present_window = None;
                self.presented = 0;
                self.sent_fps = 0.0;
            }
            self.text = format!(
                "{} | achieved {:.0} fps",
                reader.status(),
                if reader.playing { self.sent_fps } else { 0.0 }
            );
            self.key = Some(key);
            self.frame = reader.frame;
            self.last_refresh = Some(Instant::now());
            self.error.clone_from(&reader.error);
            true
        } else {
            false
        }
    }

    /// Measures completed terminal writes, not the remote terminal's paint rate.
    pub fn presented(&mut self) {
        let now = Instant::now();
        let start = self.present_window.get_or_insert(now);
        self.presented += 1;
        if start.elapsed() >= Duration::from_millis(500) {
            self.sent_fps = self.presented as f64 / start.elapsed().as_secs_f64();
            self.presented = 0;
            self.present_window = Some(now);
        }
    }
}

/// Render the retro-styled header with protein name
pub fn render_header(frame: &mut Frame, area: Rect, protein_name: &str) {
    let title_text = format!(" ProteinView ─── {} ", protein_name);
    let fill = " ─".repeat((area.width as usize).saturating_sub(title_text.len() + 4) / 2);
    let header = Paragraph::new(Line::from(vec![
        Span::styled("╭─── ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            "ProteinView",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ─── ", Style::default().fg(Color::DarkGray)),
        Span::styled(protein_name, Style::default().fg(Color::Yellow)),
        Span::styled(fill, Style::default().fg(Color::DarkGray)),
        Span::styled("╮", Style::default().fg(Color::DarkGray)),
    ]));
    frame.render_widget(header, area);
}
