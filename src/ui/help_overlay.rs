use crate::{keybindings::KeyBindings, shortcuts};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::{Rect, Size},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Clear, Paragraph, Wrap},
};

#[derive(Default)]
pub struct Guide {
    scroll: usize,
    find: Option<Find>,
}
#[derive(Default)]
struct Find {
    query: String,
    editing: bool,
    selected: usize,
}
struct Hit {
    section: String,
    text: String,
    score: usize,
    marked: Vec<usize>,
}

// Case folding retains original character indices for highlighting Unicode keys.
fn folded(text: &str) -> Vec<(char, usize)> {
    text.chars()
        .enumerate()
        .flat_map(|(i, c)| c.to_lowercase().map(move |c| (c, i)))
        .collect()
}

/// Contiguous matches rank first; otherwise allow missing letters between the
/// query's characters. The guide is small and needs no index or search library.
fn match_word(text: &str, word: &str) -> Option<(usize, Vec<usize>)> {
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
    let mut best = None;
    for start in 0..text.len() {
        if text[start].0 != word[0] {
            continue;
        }
        let mut matched = vec![text[start].1];
        let mut next = 1;
        let mut end = start;
        for (i, &(c, original)) in text.iter().enumerate().skip(start + 1) {
            if next == word.len() {
                break;
            }
            if c == word[next] {
                matched.push(original);
                next += 1;
                end = i;
            }
        }
        if next == word.len() {
            let gaps = end + 1 - start - word.len();
            let score =
                8 + gaps * 2 + usize::from(start > 0 && text[start - 1].0.is_alphanumeric());
            if best.as_ref().is_none_or(|(previous, _)| score < *previous) {
                best = Some((score, matched));
            }
        }
    }
    best
}

fn hits(bindings: &KeyBindings, query: &str) -> Vec<Hit> {
    let mut section = String::new();
    let mut hits = Vec::new();
    // The one-column guide is the source of truth, including remapped keys and
    // shared menu hints. Searching never maintains a second shortcut catalogue.
    for line in bindings.help_groups(0) {
        let text = line.to_string();
        if line
            .spans
            .iter()
            .any(|span| span.style.add_modifier.contains(Modifier::BOLD))
        {
            section = text;
            continue;
        }
        if text.is_empty() {
            continue;
        }
        let mut score = 0;
        let mut marked = Vec::new();
        let matches = query.split_whitespace().all(|word| {
            if let Some((rank, positions)) = match_word(&text, word) {
                score += rank;
                marked.extend(positions);
                true
            } else if let Some((rank, _)) = match_word(&section, word) {
                score += 64 + rank;
                true
            } else {
                false
            }
        });
        if matches {
            marked.sort_unstable();
            marked.dedup();
            hits.push(Hit {
                section: section.clone(),
                text,
                score,
                marked,
            });
        }
    }
    hits.sort_by_key(|hit| hit.score); // Stable ties retain guide order.
    hits
}

impl Guide {
    /// Returns true only when the guide itself should close. Esc from Find
    /// restores the full guide, leaving any underlying editor intact.
    pub fn handle(&mut self, key: KeyEvent, bindings: &KeyBindings, size: Size) -> bool {
        if shortcuts::ctrl(key, 'f') {
            self.find.get_or_insert_with(Find::default).editing = true;
            return false;
        }
        if let Some(find) = self.find.as_mut() {
            if shortcuts::plain(key) && key.code == KeyCode::Esc {
                self.find = None;
                return false;
            }
            if shortcuts::plain(key) && key.code == KeyCode::Enter {
                find.editing = false;
                return false;
            }
            let changed = if find.editing {
                match key.code {
                    KeyCode::Char('u') if shortcuts::ctrl(key, 'u') => {
                        find.query.clear();
                        true
                    }
                    KeyCode::Backspace if shortcuts::plain(key) => {
                        find.query.pop();
                        true
                    }
                    KeyCode::Char(c)
                        if shortcuts::plain(key)
                            && !c.is_control()
                            && find.query.chars().count() < 128 =>
                    {
                        find.query.push(c);
                        true
                    }
                    _ => false,
                }
            } else {
                false
            };
            if changed {
                find.selected = 0;
                return false;
            }
            if !find.query.trim().is_empty() {
                let count = hits(bindings, &find.query).len();
                find.selected = navigate(
                    find.selected,
                    count,
                    key,
                    usize::from(size.height.saturating_sub(3)),
                );
                return false;
            }
        } else if shortcuts::plain(key) && key.code == KeyCode::Esc {
            return true;
        }
        if shortcuts::plain(key)
            && matches!(key.code, KeyCode::Left | KeyCode::Right)
            && self.find.is_none()
        {
            let lines = bindings.help_groups(size.width.saturating_sub(4));
            let sections: Vec<usize> = lines
                .iter()
                .enumerate()
                .filter_map(|(i, line)| {
                    line.spans
                        .iter()
                        .any(|span| span.style.add_modifier.contains(Modifier::BOLD))
                        .then_some(i)
                })
                .collect();
            let current = sections
                .iter()
                .rposition(|&i| i <= self.scroll)
                .unwrap_or(0);
            if !sections.is_empty() {
                self.scroll = sections[crate::ui::cycle_selection(
                    current,
                    sections.len(),
                    if key.code == KeyCode::Left { -1 } else { 1 },
                )];
            }
            return false;
        }
        let positions = bindings.help_groups(size.width.saturating_sub(4)).len();
        self.scroll = navigate(self.scroll, positions, key, 10);
        false
    }

    pub fn render(&mut self, frame: &mut Frame, bindings: &KeyBindings) {
        let whole = frame.area();
        if whole.height < 4 {
            return;
        }
        frame.render_widget(Clear, whole);
        frame.render_widget(
            Paragraph::new("ProteinView guide - tasks, downloads and controls")
                .style(Style::default().fg(Color::Cyan)),
            Rect::new(whole.x, whole.y, whole.width, 1),
        );
        let body = Rect::new(
            whole.x + 2.min(whole.width),
            whole.y + 2,
            whole.width.saturating_sub(4),
            whole.height.saturating_sub(3),
        );
        frame.render_widget(
            Paragraph::new("Search any feature: Ctrl+F · alphafold / glow / backup / colours"),
            Rect::new(whole.x, whole.y + 1, whole.width, 1),
        );
        let mut filtered = false;
        if let Some(find) = self.find.as_mut() {
            let results = hits(bindings, &find.query);
            filtered = !find.query.trim().is_empty();
            let count = if filtered {
                format!("{} matches", results.len())
            } else {
                "type to search".into()
            };
            frame.render_widget(
                Paragraph::new(format!(
                    "Find: {}{} | {count} (fuzzy)",
                    find.query,
                    if find.editing { "_" } else { "" }
                ))
                .style(Style::default().fg(Color::Yellow)),
                Rect::new(whole.x, whole.y + 1, whole.width, 1),
            );
            if filtered {
                find.selected = find.selected.min(results.len().saturating_sub(1));
                let top = find.selected;
                let lines: Vec<Line> = results
                    .iter()
                    .enumerate()
                    .skip(top)
                    .take(usize::from(body.height))
                    .map(|(i, hit)| {
                        let selected = i == find.selected;
                        let mut spans = vec![Span::styled(
                            if selected { "> " } else { "  " },
                            Style::default().fg(Color::Cyan),
                        )];
                        spans.extend(hit.text.chars().enumerate().map(|(i, c)| {
                            let style = if hit.marked.binary_search(&i).is_ok() {
                                Style::default()
                                    .fg(Color::Yellow)
                                    .add_modifier(Modifier::BOLD)
                            } else {
                                Style::default()
                            };
                            Span::styled(c.to_string(), style)
                        }));
                        spans.push(Span::styled(
                            format!("  ({})", hit.section),
                            Style::default().fg(Color::DarkGray),
                        ));
                        Line::from(spans)
                    })
                    .collect();
                if lines.is_empty() {
                    frame.render_widget(
                        Paragraph::new("No matches. Shorten the search, or Esc to clear."),
                        body,
                    );
                } else {
                    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
                }
            }
        }
        if !filtered {
            let lines = bindings.help_groups(body.width);
            self.scroll = self.scroll.min(lines.len().saturating_sub(1));
            frame.render_widget(
                Paragraph::new(lines).scroll((self.scroll.min(u16::MAX as usize) as u16, 0)),
                body,
            );
        }
        let footer = if self.find.is_some() {
            "Esc: clear search | Ctrl+F: edit | Enter: browse | Up/Down: results | Ctrl+C: quit"
                .into()
        } else {
            format!(
                "Ctrl+F: find | Left/Right: section | Up/Down/PgUp/PgDn: scroll | Esc: close | {}: quit",
                bindings.label("quit")
            )
        };
        frame.render_widget(
            Paragraph::new(footer),
            Rect::new(whole.x, whole.bottom() - 1, whole.width, 1),
        );
    }
}

fn navigate(current: usize, count: usize, key: KeyEvent, page: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let current = current.min(count - 1);
    if !shortcuts::plain(key) {
        return current;
    }
    match key.code {
        KeyCode::Up => crate::ui::cycle_selection(current, count, -1),
        KeyCode::Down => crate::ui::cycle_selection(current, count, 1),
        KeyCode::PageUp => current.saturating_sub(page.max(1)),
        KeyCode::PageDown => current.saturating_add(page.max(1)).min(count - 1),
        KeyCode::Home => 0,
        KeyCode::End => count - 1,
        _ => current,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;
    use ratatui::{Terminal, backend::TestBackend};

    fn bindings(layout: crate::keybindings::KeyboardLayout, overrides: &[String]) -> KeyBindings {
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), "{}").unwrap();
        KeyBindings::for_layout(layout, Some(file.path()), overrides).unwrap()
    }
    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }
    fn control(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }
    fn type_query(guide: &mut Guide, bindings: &KeyBindings, text: &str) {
        guide.handle(control('f'), bindings, Size::new(80, 24));
        for c in text.chars() {
            guide.handle(key(KeyCode::Char(c)), bindings, Size::new(80, 24));
        }
    }

    #[test]
    fn fuzzy_matching_prefers_contiguous_words_and_preserves_unicode_highlights() {
        let exact = match_word("Mesh Quality", "quality").unwrap();
        let fuzzy = match_word("Mesh Quality", "qlty").unwrap();
        assert!(exact.0 < fuzzy.0);
        assert_eq!(fuzzy.1, vec![5, 8, 10, 11]);
        assert_eq!(match_word("Ä: Rotate", "ä").unwrap().1, vec![0]);
        assert!(match_word("Mesh Quality", "xyz").is_none());
        assert!(match_word("a", "aaa").is_none());
        assert!(match_word("a", "").is_none());
    }

    #[test]
    fn guide_search_uses_current_keys_menu_hints_and_section_context() {
        let english = bindings(crate::keybindings::KeyboardLayout::English, &[]);
        let swiss = bindings(
            crate::keybindings::KeyboardLayout::Swiss,
            &["zoom_in=e".into()],
        );
        assert!(hits(&english, "previous chain")[0].text.starts_with("[:"));
        assert!(hits(&swiss, "previous chain")[0].text.starts_with("j:"));
        assert!(hits(&swiss, "zoom in")[0].text.starts_with("e:"));
        assert!(hits(&swiss, "mesh qlty")[0].text.contains("Ctrl+Q"));
        assert!(
            hits(&swiss, "appearance layers")
                .iter()
                .any(|hit| hit.text.contains("Representation layers"))
        );
        assert!(hits(&swiss, "zzzzzzzzzzzzzz").is_empty());
    }

    #[test]
    fn public_downloads_are_findable_and_sections_wrap() {
        let bindings = bindings(Default::default(), &[]);
        assert!(
            hits(&bindings, "alphafold")
                .iter()
                .any(|h| h.text.contains("pv --fetch P69905 --local"))
        );
        assert!(
            hits(&bindings, "rcsb")
                .iter()
                .any(|h| h.text.contains("pv --fetch 1UBQ --local"))
        );
        let mut guide = Guide::default();
        let size = Size::new(80, 24);
        guide.handle(key(KeyCode::Right), &bindings, size);
        let lines = bindings.help_groups(76);
        assert!(lines[guide.scroll].to_string().contains("AlphaFold"));
        guide.handle(key(KeyCode::Left), &bindings, size);
        assert_eq!(guide.scroll, 0);
        guide.handle(key(KeyCode::Left), &bindings, size);
        assert!(guide.scroll > 0);
        guide.handle(key(KeyCode::Right), &bindings, size);
        assert_eq!(guide.scroll, 0);
    }

    #[test]
    fn find_edit_browse_wrap_and_escape_leave_underlying_guide_state_intact() {
        let bindings = bindings(Default::default(), &[]);
        let mut guide = Guide {
            scroll: 12,
            ..Default::default()
        };
        let size = Size::new(80, 12);
        type_query(&mut guide, &bindings, "rotation");
        let count = hits(&bindings, "rotation").len();
        assert!(count > 2);
        guide.handle(key(KeyCode::Up), &bindings, size);
        assert_eq!(guide.find.as_ref().unwrap().selected, count - 1);
        guide.handle(key(KeyCode::Down), &bindings, size);
        assert_eq!(guide.find.as_ref().unwrap().selected, 0);
        guide.handle(key(KeyCode::Enter), &bindings, size);
        guide.handle(key(KeyCode::Char('x')), &bindings, size);
        assert_eq!(guide.find.as_ref().unwrap().query, "rotation");
        guide.handle(control('f'), &bindings, size);
        guide.handle(control('u'), &bindings, size);
        assert_eq!(guide.find.as_ref().unwrap().query, "");
        assert!(!guide.handle(key(KeyCode::Esc), &bindings, size));
        assert!(guide.find.is_none());
        assert_eq!(guide.scroll, 12);
        assert!(guide.handle(key(KeyCode::Esc), &bindings, size));
    }

    #[test]
    fn result_rendering_tracks_selection_across_resize_and_zero_matches() {
        let bindings = bindings(Default::default(), &[]);
        let mut guide = Guide::default();
        type_query(&mut guide, &bindings, "rotation");
        guide.handle(key(KeyCode::End), &bindings, Size::new(80, 12));
        for (width, height) in [(80, 12), (50, 8), (24, 4), (10, 2), (120, 36)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| guide.render(frame, &bindings))
                .unwrap();
            let buffer = terminal.backend().buffer();
            if height >= 4 {
                let screen: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
                assert!(screen.contains("> "));
            }
        }
        guide.handle(control('u'), &bindings, Size::new(80, 24));
        type_query(&mut guide, &bindings, "zzzzzzzzzzzzzz");
        guide.handle(key(KeyCode::Down), &bindings, Size::new(80, 24));
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| guide.render(frame, &bindings))
            .unwrap();
        let screen: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(screen.contains("No matches."));
        assert_eq!(guide.find.as_ref().unwrap().selected, 0);
    }
}
