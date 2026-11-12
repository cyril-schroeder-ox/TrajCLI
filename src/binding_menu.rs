//! Live, validated viewport bindings with reviewed import and atomic persistence.
use crate::{
    keybindings::{KeyBindings, KeyboardLayout},
    shortcuts,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};
use std::path::{Path, PathBuf};
struct Row {
    action: String,
    section: String,
    description: String,
}
enum Kind {
    Binding(String),
    Import,
    Export,
}
struct Edit {
    kind: Kind,
    text: String,
    cursor: crate::text_input::Cursor,
}
pub struct Menu {
    rows: Vec<Row>,
    selected: usize,
    layout: KeyboardLayout,
    destination: Option<PathBuf>,
    edit: Option<Edit>,
    finder: Option<(crate::fuzzy::Finder, bool)>,
    files: Vec<String>,
    review: Option<KeyBindings>,
    review_scroll: usize,
    confirm: Option<crate::exports::ReplacePrompt>,
    notice: String,
    pub open: bool,
}
impl Menu {
    pub fn new(layout: KeyboardLayout) -> Self {
        Self::at(layout, KeyBindings::default_path())
    }
    fn at(layout: KeyboardLayout, destination: Option<PathBuf>) -> Self {
        let rows = crate::guide_reference::catalogue()
            .shortcuts
            .iter()
            .flat_map(|s| {
                s.entries.iter().filter_map(|e| {
                    e.action.as_ref().map(|a| Row {
                        action: a.clone(),
                        section: s.title.clone(),
                        description: e.description.clone(),
                    })
                })
            })
            .collect();
        Self {
            rows,
            selected: 0,
            layout,
            destination,
            edit: None,
            finder: None,
            files: Vec::new(),
            review: None,
            review_scroll: 0,
            confirm: None,
            notice: String::new(),
            open: true,
        }
    }
    fn apply(&mut self, next: KeyBindings) -> Option<KeyBindings> {
        let result = self
            .destination
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Cannot locate keyboard preferences"))
            .and_then(|path| next.write_map(path, self.layout, false, true));
        match result {
            Ok(()) => {
                self.notice = "Bindings applied and remembered.".into();
                Some(next)
            }
            Err(e) => {
                self.notice = format!("Bindings unchanged: {e:#}");
                None
            }
        }
    }
    fn changes(&self, current: &KeyBindings, next: &KeyBindings) -> Vec<String> {
        self.rows
            .iter()
            .filter(|r| current.label(&r.action) != next.label(&r.action))
            .map(|r| {
                format!(
                    "{}: {} → {}",
                    r.action.replace('_', " "),
                    shown(current.label(&r.action)),
                    shown(next.label(&r.action))
                )
            })
            .collect()
    }
    fn export(&mut self, current: &KeyBindings, path: &Path, replace: bool) -> bool {
        match current.write_map(path, self.layout, true, replace) {
            Ok(()) => {
                self.notice = format!("Exported {}", path.display());
                true
            }
            Err(e) => {
                self.notice = format!("Export failed: {e:#}");
                false
            }
        }
    }
    pub fn handle(&mut self, key: KeyEvent, current: &KeyBindings) -> Option<KeyBindings> {
        if let Some((finder, files)) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice {
                    if *files {
                        if let Some(edit) = &mut self.edit {
                            edit.text.clone_from(&self.files[i]);
                            edit.cursor.reset();
                        }
                    } else {
                        self.selected = i;
                    }
                }
                self.finder = None;
            }
            return None;
        }
        if let Some(confirm) = &mut self.confirm {
            if let Some(yes) = confirm.handle(key) {
                let path = confirm.path.clone();
                self.confirm = None;
                if yes {
                    if self.export(current, &path, true) {
                        self.edit = None;
                    }
                } else {
                    self.notice = "Existing file kept.".into();
                }
            }
            return None;
        }
        if let Some(next) = self.review.as_ref() {
            if shortcuts::plain(key) {
                match key.code {
                    KeyCode::Esc => {
                        self.review = None;
                        self.notice = "Import cancelled; bindings unchanged.".into();
                    }
                    KeyCode::Enter => {
                        let next = next.clone();
                        let applied = self.apply(next);
                        if applied.is_some() {
                            self.review = None;
                        }
                        return applied;
                    }
                    KeyCode::Up => self.review_scroll = self.review_scroll.saturating_sub(1),
                    KeyCode::Down => {
                        self.review_scroll = (self.review_scroll + 1)
                            .min(self.changes(current, next).len().saturating_sub(1))
                    }
                    KeyCode::PageUp => self.review_scroll = self.review_scroll.saturating_sub(10),
                    KeyCode::PageDown => {
                        self.review_scroll = (self.review_scroll + 10)
                            .min(self.changes(current, next).len().saturating_sub(1))
                    }
                    KeyCode::Home => self.review_scroll = 0,
                    KeyCode::End => {
                        self.review_scroll = self.changes(current, next).len().saturating_sub(1)
                    }
                    _ => {}
                }
            }
            return None;
        }
        if let Some(mut edit) = self.edit.take() {
            if (matches!(edit.kind, Kind::Import) && shortcuts::ctrl(key, 'o'))
                || (matches!(edit.kind, Kind::Export) && shortcuts::ctrl(key, 's'))
            {
                return None;
            }
            if shortcuts::ctrl(key, 'f') && !matches!(edit.kind, Kind::Binding(_)) {
                self.files = local_files(&edit.text);
                self.finder = Some((
                    crate::fuzzy::Finder::new("binding JSON files", self.files.clone()),
                    true,
                ));
                self.edit = Some(edit);
                return None;
            }
            if edit
                .cursor
                .handle(&mut edit.text, key, 4096, |_| true)
                .is_some()
            {
                self.edit = Some(edit);
                return None;
            }
            if shortcuts::plain(key) && key.code == KeyCode::Esc {
                return None;
            }
            if shortcuts::plain(key) && key.code == KeyCode::Enter {
                let result = match &edit.kind {
                    Kind::Binding(action) => {
                        let mut map = current.overrides(self.layout);
                        map.insert(action.clone(), edit.text.trim().to_owned());
                        match KeyBindings::from_map(self.layout, map) {
                            Ok(next) => {
                                if let Some(applied) = self.apply(next) {
                                    return Some(applied);
                                }
                                Ok(false)
                            }
                            Err(e) => Err(e),
                        }
                    }
                    Kind::Import => crate::exports::path(edit.text.trim(), None)
                        .and_then(|path| KeyBindings::read_map(&path))
                        .and_then(|map| KeyBindings::from_map(self.layout, map))
                        .map(|next| {
                            self.review = Some(next);
                            self.review_scroll = 0;
                            self.notice.clear();
                            true
                        }),
                    Kind::Export => crate::exports::path(edit.text.trim(), None).map(|path| {
                        if path.exists() {
                            self.confirm = Some(crate::exports::ReplacePrompt::new(path));
                            false
                        } else {
                            self.export(current, &path, false)
                        }
                    }),
                };
                match result {
                    Ok(true) => return None,
                    Ok(false) => {}
                    Err(e) => self.notice = format!("Bindings unchanged: {e:#}"),
                }
            }
            self.edit = Some(edit);
            return None;
        }
        if shortcuts::ctrl(key, 'f') {
            self.finder = Some((
                crate::fuzzy::Finder::new(
                    "keyboard actions",
                    self.rows
                        .iter()
                        .map(|r| {
                            format!(
                                "{} · {} · {}",
                                r.action.replace('_', " "),
                                shown(current.label(&r.action)),
                                r.description
                            )
                        })
                        .collect(),
                ),
                false,
            ));
            return None;
        }
        let key = shortcuts::list_key(key)?;
        match key.code {
            KeyCode::Esc => self.open = false,
            KeyCode::Up => {
                self.selected = crate::ui::cycle_selection(self.selected, self.rows.len(), -1)
            }
            KeyCode::Down => {
                self.selected = crate::ui::cycle_selection(self.selected, self.rows.len(), 1)
            }
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.rows.len().saturating_sub(1),
            KeyCode::PageUp => self.selected = self.selected.saturating_sub(10),
            KeyCode::PageDown => {
                self.selected = (self.selected + 10).min(self.rows.len().saturating_sub(1))
            }
            KeyCode::Enter | KeyCode::Right => {
                let action = &self.rows[self.selected].action;
                if KeyBindings::shared(action) {
                    self.notice =
                        "Shared guide/quit/cancel controls keep their standard keys.".into();
                } else {
                    self.edit = Some(Edit {
                        kind: Kind::Binding(action.clone()),
                        text: current.label(action).into(),
                        cursor: Default::default(),
                    });
                    self.notice.clear();
                }
            }
            KeyCode::Char('r') => {
                let action = &self.rows[self.selected].action;
                let mut map = current.overrides(self.layout);
                map.remove(action);
                match KeyBindings::from_map(self.layout, map) {
                    Ok(next) => return self.apply(next),
                    Err(e) => self.notice = format!("Bindings unchanged: {e:#}"),
                }
            }
            KeyCode::Char('o' | 's') => {
                self.edit = Some(Edit {
                    kind: if key.code == KeyCode::Char('o') {
                        Kind::Import
                    } else {
                        Kind::Export
                    },
                    text: if key.code == KeyCode::Char('s') {
                        "trajcli-keys.json".into()
                    } else {
                        String::new()
                    },
                    cursor: Default::default(),
                });
                self.notice.clear();
            }
            _ => {}
        }
        None
    }
    pub fn render(&self, frame: &mut Frame, current: &KeyBindings) {
        if let Some((finder, _)) = &self.finder {
            finder.render(frame);
            return;
        }
        let whole = frame.area();
        let w = whole.width.min(96);
        let rows = if let Some(next) = &self.review {
            self.changes(current, next).len() + 10
        } else if self.edit.is_some() {
            16
        } else {
            self.rows.len() + 15
        };
        let area = crate::ui::layout::content_panel(whole, w, rows);
        let h = area.height;
        if w < 12 || h < 8 {
            return;
        }
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Keyboard bindings ")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let mut lines = Vec::new();
        if let Some(next) = &self.review {
            let changes = self.changes(current, next);
            lines.extend([
                Line::raw(format!("Review import: {} changed bindings", changes.len())),
                Line::raw(format!(
                    "Unspecified actions use {} layout defaults.",
                    self.layout.label()
                )),
                Line::raw(""),
                Line::raw("Enter: apply and remember   Esc: cancel   Up/Down/PgUp/PgDn: scroll"),
                Line::raw(""),
            ]);
            lines.extend(
                changes
                    .into_iter()
                    .skip(self.review_scroll)
                    .take(inner.height.saturating_sub(8) as usize)
                    .map(Line::raw),
            );
        } else if let Some(edit) = &self.edit {
            let title = match &edit.kind {
                Kind::Binding(a) => format!("Edit {}", a.replace('_', " ")),
                Kind::Import => "Import bindings file".into(),
                Kind::Export => "Export bindings file".into(),
            };
            lines.extend([
                Line::raw(title),
                Line::raw(""),
                edit.cursor.line(
                    if matches!(edit.kind, Kind::Binding(_)) {
                        "Key: "
                    } else {
                        "Path: "
                    },
                    &edit.text,
                    "",
                    inner.width,
                ),
                Line::raw(""),
            ]);
            if matches!(edit.kind, Kind::Binding(_)) {
                lines.push(Line::raw(
                    "Use a character, Ctrl+letter, named arrow/navigation key or F1–F12.",
                ));
                lines.push(Line::raw(
                    "Uppercase means Shift+letter; empty disables the action.",
                ));
            } else {
                lines.push(Line::raw(
                    "JSON object: action name → one key name; Ctrl+F browses local JSON files.",
                ));
            }
            lines.push(Line::raw(""));
            lines.push(Line::raw("Enter: validate   Ctrl+U: clear   Esc: cancel"));
            if let Some(confirm) = &self.confirm {
                lines.push(Line::raw(""));
                lines.push(Line::raw(confirm.text()));
            }
        } else {
            lines.extend([
                Line::raw(format!(
                    "Viewport actions · {} profile",
                    self.layout.label()
                )),
                Line::raw("Shared menu/text keys keep their standard controls."),
                Line::raw(""),
                Line::raw(self.rows[self.selected].section.clone()),
                Line::raw(""),
            ]);
            let rows = inner.height.saturating_sub(13) as usize;
            let start = self.selected.saturating_sub(rows.saturating_sub(1));
            for (i, row) in self.rows.iter().enumerate().skip(start).take(rows) {
                lines.push(Line::styled(
                    format!(
                        "{} {:<25} {:<15}{}",
                        if i == self.selected { ">" } else { " " },
                        row.action.replace('_', " "),
                        shown(current.label(&row.action)),
                        if KeyBindings::shared(&row.action) {
                            "shared"
                        } else {
                            ""
                        }
                    ),
                    Style::default().fg(if i == self.selected {
                        Color::Cyan
                    } else {
                        Color::White
                    }),
                ));
            }
            lines.extend([
                Line::raw(""),
                Line::raw(self.rows[self.selected].description.clone()),
                Line::raw(""),
                Line::raw("Enter/Right: edit   Ctrl+R: reset   Ctrl+F: find"),
                Line::raw("Ctrl+O: import   Ctrl+S: export   Esc: settings"),
            ]);
        }
        lines.push(Line::raw(""));
        lines.push(Line::raw(&self.notice));
        frame.render_widget(Paragraph::new(lines), inner);
    }
}
fn shown(s: &str) -> &str {
    if s.is_empty() { "Unbound" } else { s }
}
fn local_files(text: &str) -> Vec<String> {
    let path = crate::exports::path(text, None).unwrap_or_else(|_| PathBuf::from("."));
    let folder = if path.is_dir() {
        path.as_path()
    } else {
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    };
    let mut files = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
        })
        .take(256)
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;
    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }
    fn ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }
    fn type_text(menu: &mut Menu, bindings: &KeyBindings, text: &str) {
        for c in text.chars() {
            assert!(menu.handle(key(KeyCode::Char(c)), bindings).is_none());
        }
    }
    #[test]
    fn live_edits_reset_and_failed_edits_are_atomic() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("keys.json");
        let mut bindings =
            KeyBindings::from_map(KeyboardLayout::Swiss, Default::default()).unwrap();
        let mut menu = Menu::at(KeyboardLayout::Swiss, Some(path.clone()));
        menu.selected = menu
            .rows
            .iter()
            .position(|r| r.action == "appearance")
            .unwrap();
        menu.handle(key(KeyCode::Enter), &bindings);
        menu.handle(ctrl('u'), &bindings);
        type_text(&mut menu, &bindings, "e");
        bindings = menu.handle(key(KeyCode::Enter), &bindings).unwrap();
        assert_eq!(bindings.label("appearance"), "e");
        assert!(
            bindings.hints().medium.contains("e:colours")
                || bindings.hints().full.contains("e:colours")
        );
        let saved = std::fs::read(&path).unwrap();
        menu.handle(key(KeyCode::Enter), &bindings);
        menu.handle(ctrl('u'), &bindings);
        type_text(&mut menu, &bindings, "M");
        assert!(menu.handle(key(KeyCode::Enter), &bindings).is_none());
        assert!(menu.notice.contains("already assigned"));
        assert_eq!(std::fs::read(&path).unwrap(), saved);
        menu.handle(key(KeyCode::Esc), &bindings);
        bindings = menu.handle(ctrl('r'), &bindings).unwrap();
        assert_eq!(bindings.label("appearance"), "E");
    }
    #[test]
    fn import_is_reviewed_and_cancelled_or_applied_without_modifying_the_source() {
        let folder = tempfile::tempdir().unwrap();
        let source = folder.path().join("shared.json");
        let target = folder.path().join("keys.json");
        std::fs::write(&source, r#"{"zoom_in":"e"}"#).unwrap();
        let bindings = KeyBindings::from_map(KeyboardLayout::Swiss, Default::default()).unwrap();
        let mut menu = Menu::at(KeyboardLayout::Swiss, Some(target.clone()));
        for cancel in [true, false] {
            menu.handle(ctrl('o'), &bindings);
            type_text(&mut menu, &bindings, source.to_str().unwrap());
            menu.handle(key(KeyCode::Enter), &bindings);
            assert!(menu.review.is_some());
            assert!(!target.exists());
            if cancel {
                menu.handle(key(KeyCode::Esc), &bindings);
                assert!(!target.exists());
            } else {
                let next = menu.handle(key(KeyCode::Enter), &bindings).unwrap();
                assert_eq!(next.label("zoom_in"), "e");
                assert_eq!(KeyBindings::read_map(&target).unwrap()["zoom_in"], "e");
            }
        }
        assert_eq!(
            std::fs::read_to_string(source).unwrap(),
            r#"{"zoom_in":"e"}"#
        );
    }
}
