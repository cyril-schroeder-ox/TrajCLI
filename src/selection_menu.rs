//! Topology-backed visibility controls. Requests are parsed by MDAnalysis.
use crate::trajectory::SelectionGroup;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};

pub struct Menu {
    pub open: bool,
    pub groups: Vec<SelectionGroup>,
    pub error: String,
    pub loading: bool,
    pub progress: String,
    selected: usize,
    expression: String,
    edit: Option<String>,
    mode: usize,
}
impl Menu {
    pub fn new(groups: Vec<SelectionGroup>, loading: bool) -> Self {
        Self {
            open: true,
            groups,
            error: String::new(),
            loading,
            progress: String::new(),
            selected: 0,
            expression: String::new(),
            edit: None,
            mode: 0,
        }
    }
    pub fn handle(&mut self, key: KeyEvent) -> Option<(String, String)> {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.open = false;
            return None;
        }
        if let Some(text) = &mut self.edit {
            match key.code {
                KeyCode::Esc => self.edit = None,
                KeyCode::Tab => self.mode = (self.mode + 1) % 3,
                KeyCode::Backspace => {
                    text.pop();
                }
                KeyCode::Enter if !self.loading && !text.trim().is_empty() => {
                    let expression = text.trim().to_owned();
                    self.expression = expression.clone();
                    self.edit = None;
                    self.error.clear();
                    return Some((expression, ["replace", "add", "remove"][self.mode].into()));
                }
                KeyCode::Char(c)
                    if !c.is_control()
                        && !key.modifiers.intersects(
                            KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                        )
                        && text.len() < 65536 =>
                {
                    text.push(c)
                }
                _ => {}
            }
            return None;
        }
        match key.code {
            KeyCode::Esc | KeyCode::Char('G') => self.open = false,
            KeyCode::Up | KeyCode::Char('k') => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                self.selected = (self.selected + 1).min(self.groups.len().saturating_sub(1))
            }
            KeyCode::PageUp => self.selected = self.selected.saturating_sub(10),
            KeyCode::PageDown => {
                self.selected = (self.selected + 10).min(self.groups.len().saturating_sub(1))
            }
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.groups.len().saturating_sub(1),
            KeyCode::Char('e') | KeyCode::Enter if !self.loading => {
                self.edit = Some(String::new());
                self.mode = 0;
            }
            KeyCode::Char(' ') if !self.loading => {
                if let Some(group) = self.groups.get(self.selected) {
                    self.error.clear();
                    return Some((group.expression.clone(), "toggle".into()));
                }
            }
            _ => {}
        }
        None
    }
    pub fn render(&self, frame: &mut Frame) {
        let whole = frame.area();
        let width = 110.min(whole.width);
        let height = whole.height.saturating_sub(2);
        if width < 25 || height < 12 {
            return;
        }
        let area = Rect::new(whole.right() - width, whole.y + 1, width, height);
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Species and atom selection ")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let rows = usize::from(inner.height.saturating_sub(9));
        let start = self.selected.saturating_sub(rows.saturating_sub(1));
        let mut lines = vec![
            Line::raw("Original atom indices; distances use the current periodic cell."),
            Line::raw(""),
        ];
        for (i, g) in self.groups.iter().enumerate().skip(start).take(rows) {
            let check = if g.selected == 0 {
                " "
            } else if g.selected == g.count {
                "x"
            } else {
                "-"
            };
            lines.push(Line::styled(
                format!(
                    "{} [{check}] {}  {}/{} atoms",
                    if i == self.selected { ">" } else { " " },
                    g.label,
                    g.selected,
                    g.count
                ),
                Style::default().fg(if i == self.selected {
                    Color::Cyan
                } else {
                    Color::White
                }),
            ));
        }
        lines.push(Line::raw(""));
        if let Some(text) = &self.edit {
            lines.push(Line::raw(format!(
                "{} expression (Tab changes mode):",
                ["REPLACE", "ADD", "REMOVE"][self.mode]
            )));
            let max = usize::from(inner.width).saturating_sub(2);
            let tail: String = text
                .chars()
                .rev()
                .take(max)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            lines.push(Line::raw(format!("{tail}_")));
            lines.push(Line::raw("Enter: apply  Esc: cancel expression"));
        } else {
            lines.push(Line::raw(
                "Up/Down: choose  Space: toggle group  Enter/e: expression",
            ));
            lines.push(Line::raw(
                "Esc/G: close; playback stays paused. O fits only when requested.",
            ));
        }
        lines.push(Line::raw("resname POPC | water and within 5 of (protein)"));
        lines.push(Line::raw(
            "Å by default; within 0.5 nm of (protein) also works",
        ));
        if self.loading {
            lines.push(Line::styled(
                if self.progress.is_empty() {
                    "Loading selection; the current view is kept...".to_owned()
                } else {
                    self.progress.clone()
                },
                Style::default().fg(Color::Yellow),
            ));
        }
        if !self.error.is_empty() {
            lines.push(Line::styled(
                self.error.clone(),
                Style::default().fg(Color::LightRed),
            ));
        }
        frame.render_widget(Paragraph::new(lines), inner);
    }
}
