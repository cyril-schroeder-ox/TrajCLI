//! Discoverable, keyboard-accessible selection form; expressions remain data.
use crate::trajectory::SelectionGroup;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::{Constraint, Layout},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};

pub struct Request {
    pub source: Option<String>,
    pub expression: String,
    pub mode: String,
    pub name: Option<String>,
    pub recompute: Option<bool>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum Field {
    Expression,
    Name,
    Recompute,
    Operation,
}
impl Field {
    const ALL: [Self; 4] = [
        Self::Expression,
        Self::Name,
        Self::Recompute,
        Self::Operation,
    ];
    fn cycle(self, direction: isize) -> Self {
        Self::ALL[crate::ui::cycle_selection(self as usize, Self::ALL.len(), direction)]
    }
}
struct Editor {
    cursors: [crate::text_input::Cursor; 2],
    source: Option<String>,
    expression: String,
    name: String,
    field: Field,
    recompute: bool,
}
pub struct Menu {
    pub open: bool,
    pub groups: Vec<SelectionGroup>,
    pub error: String,
    pub loading: bool,
    pub progress: String,
    pub completion_values: crate::completion::Values,
    selected: usize,
    finder: Option<crate::fuzzy::Finder>,
    edit: Option<Editor>,
    mode: usize,
    pending_focus: Option<String>,
    pending_recompute: Option<(String, bool)>,
    notice: String,
}
impl Menu {
    pub fn new(groups: Vec<SelectionGroup>, loading: bool) -> Self {
        Self {
            open: true,
            groups,
            error: String::new(),
            loading,
            progress: String::new(),
            completion_values: Default::default(),
            selected: 0,
            finder: None,
            edit: None,
            mode: 0,
            pending_focus: None,
            pending_recompute: None,
            notice: String::new(),
        }
    }
    pub fn update_groups(&mut self, groups: Vec<SelectionGroup>) {
        self.groups = groups;
        if let Some(label) = self.pending_focus.take()
            && let Some(index) = self.groups.iter().position(|g| g.label == label)
        {
            self.selected = index + 1;
        }
        self.selected = self.selected.min(self.groups.len());
        if let Some((label, enabled)) = self.pending_recompute.take()
            && self
                .groups
                .iter()
                .any(|g| g.label == label && g.recompute == enabled)
        {
            self.notice = format!(
                "Recompute each frame {}: {label}",
                if enabled { "ON" } else { "OFF" }
            );
        }
    }
    fn create(&mut self) {
        self.notice.clear();
        self.edit = Some(Editor {
            cursors: Default::default(),
            source: None,
            expression: String::new(),
            name: String::new(),
            field: Field::Expression,
            recompute: false,
        });
        self.mode = 0;
        self.error.clear();
    }
    pub fn create_picked(&mut self, expression: String) {
        self.create();
        self.mode = 3;
        if let Some(edit) = &mut self.edit {
            edit.expression = expression;
            edit.name = "Visual selection".into();
            edit.field = Field::Name;
        }
    }
    fn edit_group(&mut self, duplicate: bool) {
        let Some(group) = self.groups.get(self.selected.wrapping_sub(1)).cloned() else {
            self.create();
            return;
        };
        let source = group.custom.then(|| {
            group
                .label
                .strip_prefix("Custom: ")
                .unwrap_or(&group.label)
                .to_owned()
        });
        let duplicate = duplicate || !group.custom;
        let original = source.clone().unwrap_or_else(|| group.label.clone());
        let name = if duplicate {
            crate::ui::copy_name(&original, |name| {
                self.groups
                    .iter()
                    .any(|g| g.label == format!("Custom: {name}"))
            })
        } else {
            original
        };
        self.edit = Some(Editor {
            cursors: Default::default(),
            source,
            expression: group.expression,
            name,
            field: Field::Expression,
            recompute: group.recompute,
        });
        self.mode = if duplicate { 3 } else { 4 };
        self.notice.clear();
        self.error.clear();
    }
    pub fn handle(&mut self, key: KeyEvent) -> Option<Request> {
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice {
                    self.selected = i.min(self.groups.len());
                }
                self.finder = None;
            }
            return None;
        }
        if self.edit.is_none() && !self.loading && crate::shortcuts::ctrl(key, 'f') {
            let labels = std::iter::once("+ New custom selection".into())
                .chain(
                    self.groups
                        .iter()
                        .map(|g| format!("{}  {}", g.label, g.expression)),
                )
                .collect();
            self.finder = Some(crate::fuzzy::Finder::new("groups", labels));
            return None;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.open = false;
            return None;
        }
        let key = if self.edit.is_some() {
            crate::shortcuts::form_key(key)
        } else {
            key
        };
        if let Some(edit) = &mut self.edit {
            let has_expression = !edit.expression.trim().is_empty();
            let text = if edit.field == Field::Name {
                &mut edit.name
            } else {
                &mut edit.expression
            };
            if matches!(edit.field, Field::Expression | Field::Name) {
                let i = usize::from(edit.field == Field::Name);
                if edit.cursors[i]
                    .handle(text, key, if i == 1 { 256 } else { 65536 }, |_| true)
                    .is_some()
                {
                    return None;
                }
            }
            match key.code {
                KeyCode::Esc => self.edit = None,
                KeyCode::Tab if edit.field == Field::Expression => {
                    edit.cursors[0].complete(text, &self.completion_values)
                }
                KeyCode::Down => edit.field = edit.field.cycle(1),
                KeyCode::Up => edit.field = edit.field.cycle(-1),
                KeyCode::Left | KeyCode::Right
                    if edit.field == Field::Operation && self.mode < 3 =>
                {
                    self.mode = crate::ui::cycle_selection(
                        self.mode,
                        3,
                        if key.code == KeyCode::Left { -1 } else { 1 },
                    );
                }
                KeyCode::Char('r') if crate::shortcuts::ctrl(key, 'r') => match edit.field {
                    Field::Expression | Field::Name => {}
                    Field::Recompute => edit.recompute = false,
                    Field::Operation if self.mode < 3 => self.mode = 0,
                    _ => {}
                },
                KeyCode::Left | KeyCode::Right | KeyCode::Char(' ')
                    if edit.field == Field::Recompute =>
                {
                    edit.recompute = !edit.recompute;
                }
                KeyCode::Char('u')
                    if key.modifiers.contains(KeyModifiers::CONTROL)
                        && matches!(edit.field, Field::Expression | Field::Name) =>
                {
                    text.clear()
                }
                KeyCode::Backspace if matches!(edit.field, Field::Expression | Field::Name) => {
                    text.pop();
                }
                KeyCode::Enter if !self.loading && has_expression => {
                    let request = Request {
                        source: edit.source.clone(),
                        expression: edit.expression.trim().into(),
                        mode: ["replace", "add", "remove", "duplicate", "edit"][self.mode].into(),
                        // Empty means use the expression itself as the group label.
                        name: Some(edit.name.trim().into()),
                        recompute: Some(edit.recompute),
                    };
                    self.pending_focus = Some(format!(
                        "Custom: {}",
                        if edit.name.trim().is_empty() {
                            edit.expression.trim()
                        } else {
                            edit.name.trim()
                        }
                    ));
                    self.edit = None;
                    self.error.clear();
                    return Some(request);
                }
                KeyCode::Char(c)
                    if !c.is_control()
                        && matches!(edit.field, Field::Expression | Field::Name)
                        && !key.modifiers.intersects(
                            KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                        )
                        && text.len()
                            < if edit.field == Field::Name {
                                256
                            } else {
                                65536
                            } =>
                {
                    text.push(c);
                }
                _ => {}
            }
            return None;
        }
        let key = crate::shortcuts::list_key(key)?;
        match key.code {
            KeyCode::Esc => self.open = false,
            KeyCode::Up => {
                self.selected = crate::ui::cycle_selection(self.selected, self.groups.len() + 1, -1)
            }
            KeyCode::Down => {
                self.selected = crate::ui::cycle_selection(self.selected, self.groups.len() + 1, 1)
            }
            KeyCode::PageUp => {
                self.selected = if self.selected == 0 {
                    self.groups.len()
                } else {
                    self.selected.saturating_sub(10)
                }
            }
            KeyCode::PageDown => {
                self.selected = if self.selected == self.groups.len() {
                    0
                } else {
                    (self.selected + 10).min(self.groups.len())
                }
            }
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.groups.len(),
            KeyCode::Char('n') if !self.loading => self.create(),
            KeyCode::Char('d') if !self.loading => self.edit_group(true),
            KeyCode::Char('u') if !self.loading => {
                if let Some(group) = self.groups.get(self.selected.wrapping_sub(1))
                    && group.custom
                {
                    self.pending_recompute = Some((group.label.clone(), !group.recompute));
                    self.notice = format!("Updating recomputation: {}", group.label);
                    self.error.clear();
                    return Some(Request {
                        source: None,
                        expression: group.expression.clone(),
                        mode: "recompute".into(),
                        name: Some(
                            group
                                .label
                                .strip_prefix("Custom: ")
                                .unwrap_or(&group.label)
                                .into(),
                        ),
                        recompute: Some(!group.recompute),
                    });
                } else {
                    self.notice = if self.selected == 0 { "Choose a custom group first (Up/Down)." } else { "Built-in groups have fixed membership. Create a custom selection to use recomputation." }.into();
                }
            }
            KeyCode::Enter if !self.loading => self.edit_group(false),
            KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if !self.loading => {
                if let Some(group) = self.groups.get(self.selected.wrapping_sub(1)) {
                    self.error.clear();
                    return Some(Request {
                        source: None,
                        expression: group.expression.clone(),
                        mode: "toggle".into(),
                        name: group.custom.then(|| {
                            group
                                .label
                                .strip_prefix("Custom: ")
                                .unwrap_or(&group.label)
                                .into()
                        }),
                        recompute: None,
                    });
                }
            }
            _ => {}
        }
        None
    }
    pub fn selected_expression(&self) -> Option<String> {
        if self.edit.is_some() {
            return None;
        }
        self.groups
            .get(self.selected.saturating_sub(1))
            .filter(|_| self.selected > 0)
            .map(|g| g.expression.clone())
    }
    pub fn editing(&self) -> bool {
        self.edit.is_some()
    }
    fn name_width(&self, available: usize) -> usize {
        let names = self
            .groups
            .iter()
            .map(|g| Line::raw(g.label.as_str()).width())
            .max()
            .unwrap_or(5)
            .max(5);
        let counts = self
            .groups
            .iter()
            .map(|g| format!("{}/{} atoms", g.selected, g.count).len())
            .max()
            .unwrap_or(5);
        names.min(available.saturating_sub(6 + 2 + 9 + 2 + counts))
    }
    pub fn render(&self, frame: &mut Frame) {
        if let Some(finder) = &self.finder {
            finder.render(frame);
            return;
        }
        let whole = frame.area();
        let width = 110.min(whole.width);
        let expanded = crate::ui::layout::content_panel(whole, width, usize::MAX).height >= 36;
        let footer = if self.edit.is_some() {
            if expanded { 25 } else { 15 }
        } else if expanded {
            15
        } else {
            6
        };
        let rows = self.groups.len() + 6 + footer;
        let area = crate::ui::layout::content_panel(whole, width, rows);
        let height = area.height;
        if width < 25 || height < 12 {
            return;
        }
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Species and atom selection ")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let parts = Layout::vertical([
            Constraint::Length(4),
            Constraint::Min(1),
            Constraint::Length(if self.edit.is_some() {
                if expanded { 25 } else { 15 }
            } else if expanded {
                15
            } else {
                6
            }),
        ])
        .split(inner);
        let name_width = self.name_width(usize::from(inner.width));
        frame.render_widget(
            Paragraph::new(vec![
                Line::raw("Original indices; distances use the current periodic cell."),
                Line::styled(
                    format!(
                        "{} + New custom selection...",
                        if self.selected == 0 { ">" } else { " " }
                    ),
                    Style::default().fg(if self.selected == 0 {
                        Color::Cyan
                    } else {
                        Color::White
                    }),
                ),
                Line::raw(""),
                Line::raw(format!(
                    "      {}  Recompute  Atoms",
                    fit_name("Group", name_width)
                )),
            ]),
            parts[0],
        );
        let rows = usize::from(parts[1].height);
        let start = self
            .selected
            .saturating_sub(1)
            .saturating_sub(rows.saturating_sub(1));
        let lines: Vec<_> = self
            .groups
            .iter()
            .enumerate()
            .skip(start)
            .take(rows)
            .map(|(i, g)| {
                let check = if g.selected == 0 {
                    " "
                } else if g.selected == g.count {
                    "x"
                } else {
                    "-"
                };
                let row = format!(
                    "{} [{check}] {}  {:^9}  {}/{} atoms",
                    if i + 1 == self.selected { ">" } else { " " },
                    fit_name(&g.label, name_width),
                    if !g.custom {
                        "—"
                    } else if g.recompute {
                        "[x]"
                    } else {
                        "[ ]"
                    },
                    g.selected,
                    g.count
                );
                Line::styled(
                    row,
                    Style::default().fg(if i + 1 == self.selected {
                        Color::Cyan
                    } else {
                        Color::White
                    }),
                )
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), parts[1]);
        let mut footer = Vec::new();
        if let Some(edit) = &self.edit {
            footer.push(Line::raw(format!(
                "{} expression",
                ["REPLACE", "ADD", "REMOVE", "DUPLICATE GROUP", "EDIT GROUP"][self.mode]
            )));
            footer.push(Line::raw(""));
            for (i, (prefix, value, active)) in [
                (
                    "Expression: ",
                    &edit.expression,
                    edit.field == Field::Expression,
                ),
                ("Name (optional): ", &edit.name, edit.field == Field::Name),
            ]
            .into_iter()
            .enumerate()
            {
                footer.push(if active {
                    edit.cursors[i]
                        .line(prefix, value, "", inner.width)
                        .style(Style::default().fg(Color::Cyan))
                } else {
                    Line::raw(format!("{prefix}{value}"))
                });
            }
            footer.push(Line::raw(""));
            footer.push(Line::styled(
                format!(
                    "Recompute each frame: [{}]",
                    if edit.recompute { "x" } else { " " }
                ),
                Style::default().fg(if edit.field == Field::Recompute {
                    Color::Cyan
                } else {
                    Color::White
                }),
            ));
            footer.push(Line::styled(
                format!(
                    "Operation: {}{}",
                    ["Replace", "Add", "Remove", "Duplicate group", "Edit group"][self.mode],
                    if self.mode >= 3 { " (fixed)" } else { "" }
                ),
                Style::default().fg(if edit.field == Field::Operation {
                    Color::Cyan
                } else {
                    Color::White
                }),
            ));
            footer.push(Line::raw(""));
            footer.push(Line::raw(crate::shortcuts::FORM_HINT));
            footer.push(Line::raw(
                "Tab: complete expression   Ctrl+U: clear text   Ctrl+R: reset choice",
            ));
            footer.push(Line::raw(""));
            footer.push(Line::raw(crate::completion::hint(
                &edit.expression,
                &self.completion_values,
            )));
        } else {
            footer.push(Line::raw(crate::shortcuts::LIST_HINT));
            footer.push(Line::raw("Up/Down: choose   L: representation layer"));
            footer.push(Line::raw(
                "u: toggle Recompute for the selected custom group (default: off)",
            ));
        }
        if expanded {
            footer.push(Line::raw(""));
            for (i, line) in crate::completion::REFERENCE.iter().enumerate() {
                if i == 3 {
                    footer.push(Line::raw(""));
                }
                footer.push(Line::raw(*line));
            }
            footer.push(Line::raw(""));
            footer.push(Line::raw(
                "Example: resname ZN2 or (water and within 5 of (protein))",
            ));
            footer.push(Line::raw(
                "Distances: Å by default; 'within 0.5 nm of (protein)' also works",
            ));
        } else {
            footer.push(Line::raw("Ctrl+G: guide / selection syntax and examples"));
        }
        if self.loading {
            footer.push(Line::styled(
                if self.progress.is_empty() {
                    "Loading selection; current view kept...".into()
                } else {
                    self.progress.clone()
                },
                Style::default().fg(Color::Yellow),
            ));
        } else if !self.error.is_empty() {
            footer.push(Line::styled(
                self.error.clone(),
                Style::default().fg(Color::LightRed),
            ));
        } else if !self.notice.is_empty() {
            footer.push(Line::styled(
                self.notice.clone(),
                Style::default().fg(Color::Yellow),
            ));
        }
        frame.render_widget(Paragraph::new(footer), parts[2]);
    }
}

fn fit_name(name: &str, width: usize) -> String {
    let mut text = name.to_string();
    if Line::raw(text.as_str()).width() > width {
        while Line::raw(text.as_str()).width() + 1 > width && !text.is_empty() {
            text.pop();
        }
        if width > 0 {
            text.push('…');
        }
    }
    let padding = width.saturating_sub(Line::raw(text.as_str()).width());
    text.push_str(&" ".repeat(padding));
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }
    #[test]
    fn new_selection_row_and_shortcut_create_named_or_expression_labelled_groups() {
        let mut menu = Menu::new(vec![], false);
        menu.handle(key(KeyCode::Enter));
        for c in "resname ZN2".chars() {
            menu.handle(key(KeyCode::Char(c)));
        }
        menu.handle(key(KeyCode::Down));
        for c in "Zinc".chars() {
            menu.handle(key(KeyCode::Char(c)));
        }
        let request = menu.handle(key(KeyCode::Enter)).unwrap();
        assert_eq!(request.name.as_deref(), Some("Zinc"));
        assert_eq!(request.expression, "resname ZN2");
        assert_eq!(request.recompute, Some(false));
        menu.handle(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL));
        for c in "protein or nucleic".chars() {
            menu.handle(key(KeyCode::Char(c)));
        }
        let request = menu.handle(key(KeyCode::Enter)).unwrap();
        assert_eq!(request.name.as_deref(), Some(""));
        menu.groups.push(SelectionGroup {
            visible: 0,
            label: "Custom: Zinc".into(),
            expression: "resname ZN2".into(),
            count: 1,
            selected: 1,
            custom: true,
            recompute: false,
        });
        menu.handle(key(KeyCode::Down));
        let request = menu.handle(key(KeyCode::Char(' '))).unwrap();
        assert_eq!(request.mode, "toggle");
        assert_eq!(request.name.as_deref(), Some("Zinc"));
        assert_eq!(request.recompute, None);
        let request = menu.handle(key(KeyCode::Char('u'))).unwrap();
        assert_eq!(request.mode, "recompute");
        assert_eq!(request.recompute, Some(true));
        menu.handle(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::CONTROL));
        for c in "protein".chars() {
            menu.handle(key(KeyCode::Char(c)));
        }
        menu.handle(key(KeyCode::Down));
        menu.handle(key(KeyCode::Down));
        menu.handle(key(KeyCode::Char(' ')));
        let request = menu.handle(key(KeyCode::Enter)).unwrap();
        assert_eq!(request.recompute, Some(true));
    }
}
