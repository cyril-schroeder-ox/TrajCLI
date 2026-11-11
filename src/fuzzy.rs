//! Shared, dependency-free fuzzy matching and modal list finder.
// Case folding retains original character indices for highlighting Unicode keys.
fn folded(text: &str) -> Vec<(char, usize)> {
    text.chars()
        .enumerate()
        .flat_map(|(i, c)| c.to_lowercase().map(move |c| (c, i)))
        .collect()
}

/// Contiguous matches rank first; otherwise allow missing letters between the
/// query's characters. The guide is small and needs no index or search library.
pub fn match_word(text: &str, word: &str) -> Option<(usize, Vec<usize>)> {
    let text = folded(text);
    let word: Vec<char> = word.chars().flat_map(char::to_lowercase).collect();
    if word.is_empty() || word.len() > text.len() {
        return None;
    }
    if let Some(start) = text
        .windows(word.len())
        .position(|slice| slice.iter().map(|(c, _)| *c).eq(word.iter().copied()))
    {
        let boundary = start == 0 || !text[start - 1].0.is_alphanumeric();
        return Some((
            usize::from(!boundary),
            text[start..start + word.len()]
                .iter()
                .map(|(_, i)| *i)
                .collect(),
        ));
    }
    // Latest starts give the tightest subsequence window. O(text * query),
    // including long selection expressions; never rescan every possible start.
    let mut starts = vec![None; word.len()];
    let mut best: Option<(usize, usize, usize)> = None;
    for (end, &(c, _)) in text.iter().enumerate() {
        for j in (0..word.len()).rev() {
            if c != word[j] {
                continue;
            }
            let start = if j == 0 { Some(end) } else { starts[j - 1] };
            if let Some(start) = start {
                starts[j] = Some(start);
                if j + 1 == word.len() {
                    let gaps = end + 1 - start - word.len();
                    let score = 8
                        + gaps * 2
                        + usize::from(start > 0 && text[start - 1].0.is_alphanumeric());
                    if best.is_none_or(|(old, _, _)| score < old) {
                        best = Some((score, start, end));
                    }
                }
            }
        }
    }
    best.map(|(score, start, end)| {
        let mut next = 0;
        let marked = text[start..=end]
            .iter()
            .filter_map(|&(c, original)| {
                if next < word.len() && c == word[next] {
                    next += 1;
                    Some(original)
                } else {
                    None
                }
            })
            .collect();
        (score, marked)
    })
}

pub fn score(text: &str, query: &str) -> Option<usize> {
    let words = query.split_whitespace().collect::<Vec<_>>();
    let mut rank = 0;
    for word in words {
        rank += match_word(text, word)?.0;
    }
    Some(
        rank + usize::from(!text.eq_ignore_ascii_case(query))
            + usize::from(!text.to_lowercase().starts_with(&query.to_lowercase())),
    )
}

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};
pub struct Finder {
    title: String,
    cursor: crate::text_input::Cursor,
    labels: Vec<String>,
    query: String,
    selected: usize,
    matches: Vec<usize>,
}
impl Finder {
    pub fn text_entry(&self) -> bool {
        self.cursor.editing()
    }
    pub fn new(title: &str, labels: Vec<String>) -> Self {
        let matches = (0..labels.len()).collect();
        Self {
            title: title.into(),
            cursor: Default::default(),
            labels,
            query: String::new(),
            selected: 0,
            matches,
        }
    }
    fn filter(&mut self) {
        let mut ranked = self
            .labels
            .iter()
            .enumerate()
            .filter_map(|(i, name)| score(name, &self.query).map(|rank| (rank, i)))
            .collect::<Vec<_>>();
        ranked.sort_by_key(|&(rank, i)| (rank, i));
        self.matches = ranked.into_iter().map(|(_, i)| i).collect();
        self.selected = 0;
    }
    /// None means keep editing; Some(None) cancels; Some(Some(i)) selects.
    pub fn handle(&mut self, key: KeyEvent) -> Option<Option<usize>> {
        if crate::shortcuts::ctrl(key, 'f') {
            return Some(None);
        }
        if let Some(changed) = self.cursor.handle(&mut self.query, key, 128, |_| true) {
            if changed {
                self.filter();
            }
            return None;
        }
        if !crate::shortcuts::plain(key) {
            return None;
        }
        match key.code {
            KeyCode::Esc => return Some(None),
            KeyCode::Enter => return self.matches.get(self.selected).copied().map(Some),
            KeyCode::Up | KeyCode::Down => {
                self.selected = crate::ui::cycle_selection(
                    self.selected,
                    self.matches.len(),
                    if key.code == KeyCode::Up { -1 } else { 1 },
                )
            }
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.matches.len().saturating_sub(1),
            KeyCode::PageUp => self.selected = self.selected.saturating_sub(10),
            KeyCode::PageDown => {
                self.selected = (self.selected + 10).min(self.matches.len().saturating_sub(1))
            }
            KeyCode::Backspace => {
                self.query.pop();
                self.filter();
            }
            KeyCode::Char(c) if !c.is_control() && self.query.len() < 128 => {
                self.query.push(c);
                self.filter();
            }
            _ => {}
        }
        None
    }
    pub fn render(&self, frame: &mut Frame) {
        let whole = frame.area();
        let width = whole.width.min(90);
        let height = whole.height.min(26);
        if width < 6 || height < 4 {
            return;
        }
        let area = crate::ui::layout::right_panel(whole, width, height);
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(format!(" Find {} ", self.title))
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let rows = usize::from(inner.height.saturating_sub(4));
        let top = self.selected.saturating_sub(rows.saturating_sub(1));
        let mut lines = vec![
            self.cursor.line(
                "Find: ",
                &self.query,
                &format!("  ({} matches; fuzzy)", self.matches.len()),
                inner.width,
            ),
            Line::raw(""),
        ];
        for (row, &i) in self.matches.iter().enumerate().skip(top).take(rows) {
            lines.push(Line::styled(
                format!(
                    "{} {}",
                    if row == self.selected { ">" } else { " " },
                    self.labels[i]
                ),
                Style::default().fg(if row == self.selected {
                    Color::Cyan
                } else {
                    Color::White
                }),
            ));
        }
        if self.matches.is_empty() {
            lines.push(Line::raw("No matches. Shorten the search."));
        }
        frame.render_widget(Paragraph::new(lines), inner);
        frame.render_widget(
            Paragraph::new("Up/Down: choose · Enter: select · Ctrl+U: clear · Esc: cancel"),
            Rect::new(inner.x, inner.bottom().saturating_sub(1), inner.width, 1),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_names_rank_first_fuzzy_unicode_and_empty_lists_work() {
        assert!(score("Neon", "neon") < score("Neon halo", "neon"));
        assert!(
            score("selection · G · Select atoms", "selection")
                < score("pick · Ctrl+E · Mouse selection", "selection")
        );
        assert!(score("Light Sky Blue", "lght bl").is_some());
        assert_eq!(match_word("Ä: Rotate", "ä").unwrap().1, vec![0]);
        let mut f = Finder::new("test", vec!["Tube".into(), "NewCartoon".into()]);
        for c in "ncrt".chars() {
            f.handle(KeyEvent::from(KeyCode::Char(c)));
        }
        assert_eq!(f.handle(KeyEvent::from(KeyCode::Enter)), Some(Some(1)));
        f.handle(KeyEvent::from(KeyCode::Char('z')));
        assert_eq!(f.handle(KeyEvent::from(KeyCode::Enter)), None);
        assert_eq!(f.handle(KeyEvent::from(KeyCode::Esc)), Some(None));
    }
}
