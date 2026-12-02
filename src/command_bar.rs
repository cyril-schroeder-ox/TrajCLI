//! Bottom command editor. Text focus consumes viewer shortcuts.
use crossterm::event::{KeyCode, KeyEvent, MouseEvent, MouseEventKind};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph},
};
#[derive(Default)]
pub struct Bar {
    pub open: bool,
    pub input: String,
    cursor: crate::text_input::Cursor,
    history: Vec<String>,
    history_at: Option<usize>,
    draft: String,
    scroll: u16,
}
impl Bar {
    pub fn show(&mut self) {
        self.open = true;
        self.scroll = 0;
        self.cursor.reset();
    }
    pub fn handle(&mut self, key: KeyEvent) -> Option<String> {
        match key.code {
            KeyCode::Esc => {
                self.open = false;
                self.cursor.finish();
            }
            KeyCode::Char('c') if crate::shortcuts::ctrl(key, 'c') => {
                self.input.clear();
                self.cursor.reset();
                self.history_at = None;
            }
            KeyCode::Enter => {
                let line = std::mem::take(&mut self.input);
                self.cursor.reset();
                self.history_at = None;
                self.scroll = 0;
                if !line.trim().is_empty() {
                    if self.history.last() != Some(&line) {
                        if self.history.len() == 500 {
                            self.history.remove(0);
                        }
                        self.history.push(line.clone());
                    }
                    return Some(line);
                }
            }
            KeyCode::Up => {
                if !self.history.is_empty() {
                    let i = self.history_at.map_or_else(
                        || {
                            self.draft = self.input.clone();
                            self.history.len() - 1
                        },
                        |i| i.saturating_sub(1),
                    );
                    self.history_at = Some(i);
                    self.input = self.history[i].clone();
                    self.cursor.reset();
                }
            }
            KeyCode::Down => {
                if let Some(i) = self.history_at {
                    if i + 1 < self.history.len() {
                        self.history_at = Some(i + 1);
                        self.input = self.history[i + 1].clone();
                    } else {
                        self.history_at = None;
                        self.input = self.draft.clone();
                    }
                    self.cursor.reset();
                }
            }
            KeyCode::PageUp => self.scroll = self.scroll.saturating_sub(3),
            KeyCode::PageDown => self.scroll = self.scroll.saturating_add(3),
            KeyCode::Tab => {
                if !self.input.chars().any(char::is_whitespace) {
                    let matches = crate::commands::HELP
                        .iter()
                        .map(|(n, _)| *n)
                        .filter(|n| n.starts_with(&self.input))
                        .collect::<Vec<_>>();
                    if matches.len() == 1 {
                        self.input = format!("{} ", matches[0]);
                        self.cursor.reset();
                    }
                }
            }
            _ => {
                self.cursor
                    .handle(&mut self.input, key, crate::commands::MAX_LINE, |_| true);
            }
        }
        None
    }
    pub fn mouse(&mut self, event: MouseEvent, whole: Rect) -> bool {
        if !self.open || event.row < self.area(whole).bottom() {
            return false;
        }
        match event.kind {
            MouseEventKind::ScrollDown => self.scroll = self.scroll.saturating_add(3),
            MouseEventKind::ScrollUp => self.scroll = self.scroll.saturating_sub(3),
            _ => return false,
        }
        true
    }
    pub fn area(&self, whole: Rect) -> Rect {
        if self.open {
            Rect {
                height: whole
                    .height
                    .saturating_sub(10.min(whole.height.saturating_sub(2))),
                ..whole
            }
        } else {
            whole
        }
    }
    pub fn render(&mut self, frame: &mut Frame, message: &str, failed: bool, busy: bool) {
        if !self.open {
            return;
        }
        let whole = frame.area();
        let main = self.area(whole);
        let area = Rect::new(
            whole.x,
            main.bottom(),
            whole.width,
            whole.height - main.height,
        );
        if area.height == 0 {
            return;
        }
        frame.render_widget(Clear, area);
        let result = Rect::new(area.x, area.y, area.width, area.height.saturating_sub(3));
        let welcome = format!(
            "Command bar · {} commands available.\nEnter help for the complete list, or help NAME for syntax.",
            crate::commands::HELP.len()
        );
        let message = if message.is_empty() {
            &welcome
        } else {
            message
        };
        let lines = output_lines(message, area.width);
        let max_scroll = lines.len().saturating_sub(usize::from(result.height));
        self.scroll = self
            .scroll
            .min(u16::try_from(max_scroll).unwrap_or(u16::MAX));
        let start = usize::from(self.scroll);
        let end = (start + usize::from(result.height)).min(lines.len());
        frame.render_widget(
            Paragraph::new(lines[start..end].to_vec()).style(Style::default().fg(if failed {
                Color::Red
            } else {
                Color::Gray
            })),
            result,
        );
        if area.height >= 3 {
            let position = if lines.len() > usize::from(result.height) {
                format!(
                    "Output {}–{}/{} · PgUp/PgDn or wheel · Mac: Fn+↑/↓",
                    start + 1,
                    end,
                    lines.len()
                )
            } else {
                "Output complete · help NAME: syntax · help all: full reference".into()
            };
            frame.render_widget(
                Paragraph::new(position).style(Style::default().fg(Color::Cyan)),
                Rect::new(area.x, area.bottom() - 3, area.width, 1),
            );
        }
        if area.height >= 2 {
            frame.render_widget(
                Paragraph::new(if busy {
                    "Running · commands queue in order · Esc: close"
                } else {
                    "Enter: run · Tab: complete command · ↑↓: history · Esc: close"
                })
                .style(Style::default().fg(Color::DarkGray)),
                Rect::new(area.x, area.bottom() - 2, area.width, 1),
            );
        }
        frame.render_widget(
            Paragraph::new(self.cursor.line("> ", &self.input, "", area.width)),
            Rect::new(area.x, area.bottom() - 1, area.width, 1),
        );
    }
}
// Hard wrapping keeps the scroll position consistent with the rows shown.
fn output_lines(message: &str, width: u16) -> Vec<Line<'static>> {
    let width = usize::from(width).max(1);
    let mut rows = Vec::new();
    for line in message.split('\n') {
        let mut row = String::new();
        let mut used = 0;
        for c in line.chars() {
            let mut utf8 = [0; 4];
            let cells = Span::raw(&*c.encode_utf8(&mut utf8)).width();
            if used + cells > width && !row.is_empty() {
                rows.push(Line::raw(std::mem::take(&mut row)));
                used = 0;
            }
            row.push(c);
            used += cells;
        }
        rows.push(Line::raw(row));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typing_and_history_never_reach_viewer_shortcuts() {
        let mut b = Bar::default();
        b.show();
        for c in "color nucleotide".chars() {
            assert!(b.handle(KeyCode::Char(c).into()).is_none());
        }
        assert_eq!(b.handle(KeyCode::Enter.into()).unwrap(), "color nucleotide");
        b.handle(KeyCode::Up.into());
        assert_eq!(b.input, "color nucleotide");
        b.handle(KeyCode::Down.into());
        assert_eq!(b.input, "");
        b.input = "rot".into();
        b.handle(KeyCode::Tab.into());
        assert_eq!(b.input, "rotate ");
        b.handle(KeyCode::Esc.into());
        assert!(!b.open);
    }
    #[test]
    fn small_terminal_keeps_molecule_area() {
        let mut b = Bar::default();
        b.show();
        for h in 0..25 {
            let a = b.area(Rect::new(0, 0, 30, h));
            assert!(a.height <= h);
            if h >= 2 {
                assert!(a.height >= 2);
            }
        }
    }
    #[test]
    fn overview_and_scroll_controls_remain_visible_and_paging_reaches_the_end() {
        let mut b = Bar::default();
        b.show();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(207, 49)).unwrap();
        let overview = crate::commands::help_text("").unwrap();
        terminal
            .draw(|f| b.render(f, &overview, false, false))
            .unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        for name in [
            "group-live",
            "material",
            "projection",
            "source",
            "state",
            "Output complete",
        ] {
            assert!(text.contains(name), "{name}");
        }
        let all = crate::commands::help_text("all").unwrap();
        b.scroll = u16::MAX;
        terminal.draw(|f| b.render(f, &all, false, false)).unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect::<String>();
        assert!(
            text.contains("source PATH") && text.contains("PgUp/PgDn") && text.contains("Fn+↑/↓")
        );
        let end = b.scroll;
        assert!(end > 0);
        b.handle(KeyCode::PageUp.into());
        terminal.draw(|f| b.render(f, &all, false, false)).unwrap();
        assert!(b.scroll < end);
        assert!(
            output_lines("12345\nαβγδε", 3)
                .iter()
                .all(|line| line.width() <= 3)
        );
    }
}
