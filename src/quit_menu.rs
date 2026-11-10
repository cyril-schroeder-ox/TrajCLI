//! Explicit quit choices; the immediate-exit action bypasses this modal.
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
#[derive(Default)]
pub struct Menu {
    pub open: bool,
    pub waiting: bool,
    selected: usize,
    pub message: String,
}
pub enum Action {
    Save,
    Discard,
}
impl Menu {
    pub fn show(&mut self) {
        if !self.open {
            self.open = true;
            self.selected = 0;
            self.message.clear();
        }
    }
    pub fn handle(&mut self, key: KeyEvent) -> Option<Action> {
        if self.waiting {
            if key.code == KeyCode::Esc {
                self.waiting = false;
                self.open = false;
            }
            return None;
        }
        if !crate::shortcuts::plain(key) {
            return None;
        }
        match key.code {
            KeyCode::Esc => self.open = false,
            KeyCode::Up => self.selected = crate::ui::cycle_selection(self.selected, 3, -1),
            KeyCode::Down => self.selected = crate::ui::cycle_selection(self.selected, 3, 1),
            KeyCode::Enter => match self.selected {
                0 => return Some(Action::Save),
                1 => return Some(Action::Discard),
                _ => self.open = false,
            },
            _ => {}
        }
        None
    }
    pub fn render(&self, frame: &mut Frame, immediate: &str) {
        if !self.open {
            return;
        }
        let whole = frame.area();
        let w = whole.width.min(72);
        let h = whole.height.min(17);
        if w < 12 || h < 5 {
            return;
        }
        let area = Rect::new(
            whole.x + (whole.width - w) / 2,
            whole.y + (whole.height - h) / 2,
            w,
            h,
        );
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Quit ProteinView? ")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let mut lines = vec![
            Line::raw("Save the current complete view to the latest session backup?"),
            Line::raw(""),
        ];
        for (i, label) in [
            "Save latest backup and quit",
            "Quit without saving",
            "Cancel — continue viewing",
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
        lines.push(Line::raw(&self.message));
        lines.push(Line::raw(""));
        lines.push(Line::raw(format!(
            "Up/Down: choose · Enter: confirm · Esc: cancel · {immediate}: exit immediately"
        )));
        if self.waiting {
            lines[0] =
                Line::raw("Saving the current view; the session stays open if saving fails.");
        }
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
    }
}
