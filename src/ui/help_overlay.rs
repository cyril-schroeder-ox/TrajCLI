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
    tutorial: Option<crate::tutorial::Tutorial>,
    startup_tutorial: bool,
    scroll: usize,
    find: Option<Find>,
    topic: usize,
    detail: bool,
}
#[derive(Default)]
struct Find {
    cursor: crate::text_input::Cursor,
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

use crate::fuzzy::match_word;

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

fn topics(bindings: &KeyBindings, width: u16) -> Vec<(String, Vec<Line<'static>>)> {
    let mut topics: Vec<(String, Vec<Line<'static>>)> = Vec::new();
    for line in bindings.help_groups(width) {
        if line
            .spans
            .iter()
            .any(|s| s.style.add_modifier.contains(Modifier::BOLD))
        {
            topics.push((line.to_string(), Vec::new()));
        } else if let Some((_, lines)) = topics.last_mut() {
            lines.push(line);
        }
    }
    for (_, lines) in &mut topics {
        while lines.last().is_some_and(|l| l.to_string().is_empty()) {
            lines.pop();
        }
    }
    topics
}

impl Guide {
    pub fn tutorial_active(&self) -> bool {
        self.tutorial.is_some()
    }
    pub fn start_tutorial(&mut self, startup: bool) {
        self.tutorial = Some(crate::tutorial::Tutorial::new());
        self.startup_tutorial = startup;
    }
    /// Returns true only when the guide itself should close. Esc from Find
    /// restores the full guide, leaving any underlying editor intact.
    pub fn handle(&mut self, key: KeyEvent, bindings: &KeyBindings, size: Size) -> bool {
        if bindings
            .translate(key)
            .is_some_and(|k| k.code == KeyCode::Char('?'))
        {
            self.find = None;
            self.tutorial = None;
            return true;
        }
        if let Some(tutorial) = self.tutorial.as_mut() {
            return match tutorial.handle(key) {
                crate::tutorial::Action::Stay => false,
                crate::tutorial::Action::Close => {
                    self.tutorial = None;
                    self.startup_tutorial
                }
                crate::tutorial::Action::Guide => {
                    self.tutorial = None;
                    false
                }
            };
        }
        if shortcuts::ctrl(key, 't') {
            self.find = None;
            self.start_tutorial(false);
            return false;
        }
        if shortcuts::ctrl(key, 'f') {
            if self.find.is_some() {
                self.find = None;
            } else {
                self.find = Some(Find {
                    editing: true,
                    ..Default::default()
                });
            }
            return false;
        }
        if let Some(find) = self.find.as_mut() {
            if shortcuts::plain(key) && key.code == KeyCode::Esc {
                self.find = None;
                return false;
            }
            if shortcuts::plain(key) && key.code == KeyCode::Enter {
                if let Some(hit) = hits(bindings, &find.query).get(find.selected) {
                    self.topic = topics(bindings, 0)
                        .iter()
                        .position(|(name, _)| name == &hit.section)
                        .unwrap_or(0);
                    self.detail = true;
                    let sections = topics(bindings, size.width.saturating_sub(4));
                    self.scroll = sections[self.topic]
                        .1
                        .iter()
                        .position(|line| {
                            let text = line.to_string();
                            !text.trim().is_empty() && hit.text.starts_with(text.trim())
                        })
                        .unwrap_or(0);
                    self.find = None;
                }
                return false;
            }
            if find.editing
                && let Some(changed) = find.cursor.handle(&mut find.query, key, 128, |_| true)
            {
                if changed {
                    find.selected = 0;
                }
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
            if self.detail {
                self.detail = false;
                self.scroll = 0;
                return false;
            }
            return true;
        }
        let sections = topics(bindings, size.width.saturating_sub(4));
        if !self.detail && self.find.is_none() {
            if shortcuts::plain(key) && matches!(key.code, KeyCode::Enter | KeyCode::Right) {
                self.detail = true;
                self.scroll = 0;
            } else {
                self.topic = navigate(self.topic, sections.len(), key, 5);
            }
            return false;
        }
        if shortcuts::plain(key)
            && matches!(key.code, KeyCode::Left | KeyCode::Right)
            && self.find.is_none()
        {
            self.topic = crate::ui::cycle_selection(
                self.topic,
                sections.len(),
                if key.code == KeyCode::Left { -1 } else { 1 },
            );
            self.scroll = 0;
            return false;
        }
        let positions = sections.get(self.topic).map_or(0, |(_, lines)| lines.len());
        self.scroll = navigate(self.scroll, positions, key, 10);
        false
    }

    pub fn render(&mut self, frame: &mut Frame, bindings: &KeyBindings) {
        if let Some(tutorial) = self.tutorial.as_mut() {
            tutorial.render(frame, bindings);
            return;
        }
        let whole = frame.area();
        if whole.height < 4 {
            return;
        }
        frame.render_widget(Clear, whole);
        frame.render_widget(
            Paragraph::new("TrajCLI guide - topics").style(Style::default().fg(Color::Cyan)),
            Rect::new(whole.x, whole.y, whole.width, 1),
        );
        let body = Rect::new(
            whole.x + 2.min(whole.width),
            whole.y + 2,
            whole.width.saturating_sub(4),
            whole.height.saturating_sub(3),
        );
        frame.render_widget(
            Paragraph::new(if self.detail {
                format!(
                    "Topics > {}",
                    topics(bindings, 0)
                        .get(self.topic)
                        .map_or("", |(title, _)| title.as_str())
                )
            } else {
                "Enter/Right: topic · Ctrl+F: search · Ctrl+T: beginner tutorial".into()
            }),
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
                Paragraph::new(find.cursor.line(
                    "Find: ",
                    &find.query,
                    &format!(
                        " | {count} ({})",
                        if whole.width < 80 {
                            if crate::fuzzy::wildcards() {
                                "glob"
                            } else {
                                "literal"
                            }
                        } else {
                            crate::fuzzy::search_label()
                        }
                    ),
                    whole.width,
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
                    .take((usize::from(body.height) / 3).max(1))
                    .flat_map(|(i, hit)| {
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
                        [
                            Line::from(spans),
                            Line::styled(
                                format!("  {}", hit.section),
                                Style::default().fg(Color::DarkGray),
                            ),
                            Line::raw(""),
                        ]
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
            let sections = topics(bindings, body.width);
            self.topic = self.topic.min(sections.len().saturating_sub(1));
            if self.detail {
                if let Some((_, lines)) = sections.get(self.topic) {
                    self.scroll = self.scroll.min(lines.len().saturating_sub(1));
                    frame.render_widget(
                        Paragraph::new(lines.clone())
                            .scroll((self.scroll.min(u16::MAX as usize) as u16, 0)),
                        body,
                    );
                }
            } else {
                let mut lines = vec![Line::raw("")];
                let mut selected_line = 1;
                for (i, (title, _)) in sections.iter().enumerate() {
                    if i == self.topic {
                        selected_line = lines.len();
                    }
                    lines.push(Line::styled(
                        format!("{} {}", if i == self.topic { ">" } else { " " }, title),
                        Style::default().fg(if i == self.topic {
                            Color::Cyan
                        } else {
                            Color::White
                        }),
                    ));
                    if [1, 5, 7, 9, 11, 13].contains(&i) {
                        lines.push(Line::raw(""));
                    }
                }
                let scroll =
                    selected_line.saturating_sub(usize::from(body.height).saturating_sub(1));
                frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), body);
            }
        }
        let footer: String = if self.find.is_some() {
            "Esc: clear search | Ctrl+F: edit | Enter: open topic | Up/Down: results | Ctrl+C: quit"
                .into()
        } else if self.detail {
            "Esc: topics | Left/Right: topic | Up/Down/PgUp/PgDn: scroll | Ctrl+F: find".into()
        } else {
            "Up/Down: topic | Enter/Right: details | Ctrl+F: find | Esc: close | Ctrl+C: quit"
                .into()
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
        if guide.find.is_none() {
            guide.handle(control('f'), bindings, Size::new(80, 24));
        }
        for c in text.chars() {
            guide.handle(key(KeyCode::Char(c)), bindings, Size::new(80, 24));
        }
    }

    #[test]
    fn complete_reference_pages_remap_keys_and_stay_separate_scrollable_topics() {
        let b = bindings(
            crate::keybindings::KeyboardLayout::Swiss,
            &["zoom_in=e".into()],
        );
        let sections = topics(&b, 48);
        assert_eq!(sections[sections.len() - 2].0, "All keyboard shortcuts");
        assert_eq!(sections.last().unwrap().0, "All functionalities");
        assert!(
            sections[sections.len() - 2]
                .1
                .iter()
                .any(|l| l.to_string().starts_with("e: Zoom in"))
        );
        assert!(sections.last().unwrap().1.len() > 78);
        let mut guide = Guide::default();
        let size = Size::new(48, 8);
        guide.handle(key(KeyCode::End), &b, size);
        guide.handle(key(KeyCode::Enter), &b, size);
        assert!(guide.detail);
        guide.handle(key(KeyCode::End), &b, size);
        assert!(guide.scroll > 0);
        guide.handle(key(KeyCode::Left), &b, size);
        assert_eq!(guide.topic, sections.len() - 2);
        assert_eq!(guide.scroll, 0);
        assert!(!guide.handle(key(KeyCode::Esc), &b, size));
        assert!(guide.handle(key(KeyCode::Esc), &b, size));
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
        assert!(
            hits(&swiss, "previous chain")[0]
                .text
                .starts_with("Ctrl+Left:")
        );
        assert!(hits(&swiss, "zoom in")[0].text.starts_with("e:"));
        assert!(
            hits(&swiss, "mesh qlty")
                .iter()
                .any(|h| h.text.contains("Ctrl+Q"))
        );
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
                .any(|h| h.text.contains("trajcli --fetch P69905 --local"))
        );
        assert!(
            hits(&bindings, "rcsb")
                .iter()
                .any(|h| h.text.contains("trajcli --fetch 1UBQ --local"))
        );
        let mut guide = Guide::default();
        let size = Size::new(80, 24);
        let sections = topics(&bindings, 76);
        assert_eq!(sections[0].0, "Camera framing and orientation");
        assert!(!guide.detail);
        guide.handle(key(KeyCode::Enter), &bindings, size);
        assert!(guide.detail);
        guide.handle(key(KeyCode::Left), &bindings, size);
        assert_eq!(guide.topic, sections.len() - 1);
        guide.handle(key(KeyCode::Right), &bindings, size);
        assert_eq!(guide.topic, 0);
        assert!(!guide.handle(key(KeyCode::Esc), &bindings, size));
        assert!(!guide.detail);
        assert!(guide.handle(key(KeyCode::Esc), &bindings, size));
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
        guide.handle(control('u'), &bindings, size);
        assert_eq!(guide.find.as_ref().unwrap().query, "");
        assert!(!guide.handle(key(KeyCode::Esc), &bindings, size));
        assert!(guide.find.is_none());
        assert_eq!(guide.scroll, 12);
        type_query(&mut guide, &bindings, "rotation");
        guide.handle(key(KeyCode::Enter), &bindings, size);
        assert!(guide.find.is_none() && guide.detail);
        assert!(!guide.handle(key(KeyCode::Esc), &bindings, size));
        assert!(!guide.detail);
        assert!(guide.handle(key(KeyCode::Esc), &bindings, size));
    }

    #[test]
    fn query_caret_motion_does_not_also_move_the_search_result_selection() {
        let bindings = bindings(Default::default(), &[]);
        let mut guide = Guide::default();
        type_query(&mut guide, &bindings, "rotation");
        let size = Size::new(100, 30);
        guide.handle(key(KeyCode::Down), &bindings, size);
        let selected = guide.find.as_ref().unwrap().selected;
        guide.handle(key(KeyCode::Home), &bindings, size);
        guide.handle(key(KeyCode::Right), &bindings, size);
        assert_eq!(guide.find.as_ref().unwrap().selected, selected);
        guide.handle(key(KeyCode::Char('X')), &bindings, size);
        assert_eq!(guide.find.as_ref().unwrap().query, "rXotation");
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
