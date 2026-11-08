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
            self.text = reader.status();
            self.key = Some(key);
            self.frame = reader.frame;
            self.last_refresh = Some(Instant::now());
            self.error.clone_from(&reader.error);
            true
        } else {
            false
        }
    }
}

/// Keep playback counters centred on the viewport, retaining the brand at left.
pub fn render_header(frame: &mut Frame, area: Rect, protein_name: &str) {
    if area.width < 2 {
        return;
    }
    let border = Paragraph::new(Line::from(vec![
        Span::styled("╭─── ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            "ProteinView",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "─".repeat(usize::from(area.width).saturating_sub(17)),
            Style::default().fg(Color::DarkGray),
        ),
        Span::raw("╮"),
    ]));
    frame.render_widget(border, area);
    let text = format!(" {protein_name} ");
    let width = Line::raw(text.as_str()).width();
    let offset = usize::from(area.width).saturating_sub(width) / 2;
    let start = offset
        .max(18)
        .min(usize::from(area.width.saturating_sub(1)));
    let available = usize::from(area.width).saturating_sub(start + 1);
    let text_area = Rect::new(
        area.x + start as u16,
        area.y,
        available.min(width) as u16,
        area.height,
    );
    frame.render_widget(
        Paragraph::new(text).style(Style::default().fg(Color::Yellow)),
        text_area,
    );
}
