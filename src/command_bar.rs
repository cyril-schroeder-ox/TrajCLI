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
    pub reviewing: bool,
    asking: bool,
    cursor: crate::text_input::Cursor,
    history: Vec<String>,
    history_at: Option<usize>,
    draft: String,
    scroll: u16,
    choices: Vec<String>,
    cycle: Option<(Vec<String>, usize, String)>,
}
impl Bar {
    pub fn ask_mode(&mut self, enabled: bool) {
        self.show();
        self.asking = enabled;
        self.input.clear();
        self.reviewing = false;
        self.choices.clear();
        self.cycle = None;
        self.history_at = None;
    }
    pub fn review(&mut self, text: String) {
        self.show();
        self.input = text;
        self.reviewing = true;
        self.history_at = None;
        self.cycle = None;
    }
    pub fn discard_review(&mut self) {
        if self.reviewing {
            self.input.clear();
            self.reviewing = false;
            self.cursor.reset();
        }
    }
    pub fn show(&mut self) {
        self.open = true;
        self.scroll = 0;
        self.cursor.reset();
    }
    pub fn prefix(&self) -> &str {
        &self.input[..self.cursor.position(&self.input)]
    }
    pub fn refresh(&mut self, choices: Vec<String>) {
        self.choices = if self.asking && !self.reviewing {
            Vec::new()
        } else {
            choices
        };
    }
    pub fn handle(&mut self, key: KeyEvent) -> Option<String> {
        if matches!(key.code, KeyCode::Tab | KeyCode::BackTab) {
            let backwards = key.code == KeyCode::BackTab;
            let (choices, index, suffix) = if let Some((choices, index, suffix)) = self.cycle.take()
            {
                let n = choices.len();
                let next = if backwards {
                    (index + n - 1) % n
                } else {
                    (index + 1) % n
                };
                (choices, next, suffix)
            } else {
                let choices = self.choices.clone();
                if choices.is_empty() {
                    return None;
                }
                let index = if backwards { choices.len() - 1 } else { 0 };
                (
                    choices,
                    index,
                    crate::command_completion::suffix(
                        &self.input,
                        self.cursor.position(&self.input),
                    ),
                )
            };
            let separator = if suffix.is_empty() { " " } else { "" };
            self.input = format!("{}{separator}{suffix}", choices[index]);
            self.cursor
                .place(choices[index].len() + suffix.chars().next().map_or(1, char::len_utf8));

            if choices.len() > 1 {
                self.cycle = Some((choices, index, suffix));
            }
            return None;
        }
        self.cycle = None;
        match key.code {
            KeyCode::Esc => {
                self.open = false;
                self.asking = false;
                self.reviewing = false;
                self.cursor.finish();
            }
            KeyCode::Char('c' | 'u')
                if crate::shortcuts::ctrl(key, 'c') || crate::shortcuts::ctrl(key, 'u') =>
            {
                self.input.clear();
                self.reviewing = false;
                self.cursor.reset();
                self.history_at = None;
            }
            KeyCode::Enter => {
                let natural = self.asking && !self.reviewing;
                self.reviewing = false;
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
                    return Some(if natural && !line.trim_start().starts_with("ask ") {
                        format!("ask {line}")
                    } else {
                        line
                    });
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
            "Command bar · {} commands available.\nEnter help for the complete list, help NAME for syntax, or ask REQUEST for local Ollama.",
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
                Paragraph::new(if self.reviewing {
                    "Did you mean this? · Edit commands · Enter: run · Ctrl+R: retry · Esc: discard".into()
                } else if self.asking {
                    "Enter: ask · Ctrl+R: retry · Esc: leave ask mode · ask mode off: ordinary commands".into()
                } else if !self.choices.is_empty() || self.cycle.is_some() {
                    let (choices, index) = self
                        .cycle
                        .as_ref()
                        .map(|(v, i, _)| (v.as_slice(), *i))
                        .unwrap_or((&self.choices, 0));
                    format!(
                        "Tab: accept/cycle · Shift+Tab: reverse · {}/{} · {}",
                        index + 1,
                        choices.len(),
                        choices
                            .iter()
                            .take(6)
                            .map(|s| {
                                let text = s.trim();
                                let n = text.chars().count();
                                if n > 48 {
                                    format!("…{}", text.chars().skip(n - 48).collect::<String>())
                                } else {
                                    text.to_owned()
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" · ")
                    )
                } else if busy {
                    "Running · commands queue in order · Esc: close".into()
                } else {
                    "Enter: run · Tab: complete · ↑↓: history · Ctrl+R: retry ask · Esc: close, then Ctrl+Z: undo"
                        .into()
                })
                .style(Style::default().fg(Color::DarkGray)),
                Rect::new(area.x, area.bottom() - 2, area.width, 1),
            );
        }
        frame.render_widget(
            Paragraph::new(
                self.cursor.suggested_line(
                    if self.asking && !self.reviewing {
                        "Ask > "
                    } else {
                        "> "
                    },
                    &self.input,
                    self.choices
                        .first()
                        .and_then(|s| s.strip_prefix(&self.input))
                        .unwrap_or(""),
                    area.width,
                ),
            )
            .style(Style::default().fg(Color::White)),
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
    fn persistent_ask_mode_keeps_review_commands_literal_and_escape_leaves() {
        let mut bar = Bar::default();
        bar.ask_mode(true);
        bar.input = "hide the periodic box".into();
        bar.refresh(vec!["hide all".into()]);
        assert!(bar.choices.is_empty());
        assert_eq!(
            bar.handle(KeyCode::Enter.into()).as_deref(),
            Some("ask hide the periodic box")
        );
        bar.review("box off".into());
        assert_eq!(
            bar.handle(KeyCode::Enter.into()).as_deref(),
            Some("box off")
        );
        bar.input = "ask mode off".into();
        assert_eq!(
            bar.handle(KeyCode::Enter.into()).as_deref(),
            Some("ask mode off")
        );
        bar.handle(KeyCode::Esc.into());
        bar.show();
        bar.input = "box on".into();
        assert_eq!(bar.handle(KeyCode::Enter.into()).as_deref(), Some("box on"));
    }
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
        b.refresh(vec!["rotate".into()]);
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
            text.contains(crate::commands::HELP.last().unwrap().1)
                && text.contains("PgUp/PgDn")
                && text.contains("Fn+↑/↓")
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
    #[test]
    fn completion_replaces_the_token_at_the_caret_and_preserves_following_arguments() {
        let mut b = Bar::default();
        b.show();
        b.input = "layer set site style caXXX 1".into();
        b.cursor.place("layer set site style ca".len());
        b.refresh(vec!["layer set site style cartoon".into()]);
        b.handle(KeyCode::Tab.into());
        assert_eq!(b.input, "layer set site style cartoon 1");
        assert_eq!(b.prefix(), "layer set site style cartoon ");
        b.input = "layer material site 'TrXX matte' tail".into();
        b.cursor.place("layer material site 'Tr".len());
        b.refresh(vec!["layer material site 'Translucent matte'".into()]);
        b.handle(KeyCode::Tab.into());
        assert_eq!(b.input, "layer material site 'Translucent matte' tail");
    }
    #[test]
    fn tab_cycles_arguments_and_ghost_text_is_not_committed() {
        let mut b = Bar::default();
        b.show();
        b.input = "projection ".into();
        b.refresh(vec![
            "projection orthographic".into(),
            "projection perspective".into(),
        ]);
        b.handle(KeyCode::Tab.into());
        assert_eq!(b.input, "projection orthographic ");
        b.refresh(Vec::new());
        b.handle(KeyCode::Tab.into());
        assert_eq!(b.input, "projection perspective ");
        b.handle(KeyCode::BackTab.into());
        assert_eq!(b.input, "projection orthographic ");
        b.handle(KeyCode::Esc.into());
        b.show();
        b.input = "pro".into();
        b.refresh(vec!["projection".into()]);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 24)).unwrap();
        terminal.draw(|f| b.render(f, "", false, false)).unwrap();
        assert_eq!(b.input, "pro");
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(2, 23)].symbol(), "p");
        assert_eq!(buffer[(2, 23)].fg, Color::White);
        assert_eq!(buffer[(5, 23)].symbol(), "j");
        assert_eq!(buffer[(5, 23)].fg, Color::Gray);
    }
}
