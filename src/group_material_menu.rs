//! VMD-style group material assignments, sharing the library with layer controls.
use crate::{
    app::App,
    layers::{Layer, State, Style as Representation},
    materials::{Library, Material},
    trajectory::Trajectory,
};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};
use std::path::PathBuf;
#[derive(Clone, PartialEq, Eq)]
enum Target {
    Group {
        expression: String,
        group: Option<String>,
    },
    Layer(u64, usize),
    General,
    Defaults(usize),
}
#[derive(Clone)]
struct Row {
    name: String,
    target: Target,
    material: Option<Material>,
}
struct Edit {
    menu: crate::material_menu::Menu,
    library: Library,
    target: Target,
}
pub struct Menu {
    pub open: bool,
    pub pending: Option<State>,
    working: Option<State>,
    revision: u64,
    rows: Vec<Row>,
    selected: usize,
    path: PathBuf,
    edit: Option<Edit>,
    finder: Option<crate::fuzzy::Finder>,
    message: String,
}
impl Menu {
    pub fn new(path: PathBuf, app: &App) -> Self {
        let mut m = Self {
            open: true,
            pending: None,
            working: None,
            revision: app.layers.revision,
            rows: vec![],
            selected: 0,
            path,
            edit: None,
            finder: None,
            message: String::new(),
        };
        m.refresh(None, app);
        m
    }
    pub fn refresh(&mut self, trajectory: Option<&Trajectory>, app: &App) {
        if app.layers.revision != self.revision {
            self.working = None;
            self.revision = app.layers.revision;
        }
        let selected_name = self
            .rows
            .get(self.selected)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "General".into());
        let state = self.working.as_ref().unwrap_or(&app.layers);
        let mut rows = vec![Row {
            name: "General".into(),
            target: Target::General,
            material: None,
        }];
        for (target, name) in [
            "Protein defaults",
            "Ligand defaults",
            "Ion defaults",
            "Surface defaults",
        ]
        .into_iter()
        .enumerate()
        {
            rows.push(Row {
                name: name.into(),
                target: Target::Defaults(target),
                material: None,
            });
        }
        if let Some(reader) = trajectory {
            for group in &reader.topology.catalog {
                let group_name = group.label.strip_prefix("Custom: ").map(str::to_owned);
                let material = state
                    .items
                    .iter()
                    .find(|l| {
                        l.material_only
                            && l.expression == group.expression
                            && l.selection_group == group_name
                            && l.visible
                    })
                    .map(|l| l.material);
                rows.push(Row {
                    name: group.label.clone(),
                    target: Target::Group {
                        expression: group.expression.clone(),
                        group: group_name,
                    },
                    material,
                });
            }
        } else {
            rows.push(Row {
                name: "Protein".into(),
                target: Target::Group {
                    expression: "protein".into(),
                    group: None,
                },
                material: None,
            });
        }
        for layer in state.items.iter().filter(|l| !l.material_only) {
            for (index, r) in layer.representations().enumerate() {
                rows.push(Row {
                    name: if layer.additional_representations.is_empty() {
                        format!("Layer: {}", layer.name)
                    } else {
                        format!("Layer: {} / {}", layer.name, r.style.label())
                    },
                    target: Target::Layer(layer.id, index),
                    material: (!r.inherit_material).then_some(r.material),
                });
            }
        }
        self.selected = rows
            .iter()
            .position(|r| r.name == selected_name)
            .or_else(|| rows.iter().position(|r| r.name == "Protein"))
            .unwrap_or(0);
        self.rows = rows;
    }
    fn assign(&mut self, target: &Target, material: Option<Material>, app: &App) {
        let mut state = self.working.clone().unwrap_or_else(|| app.layers.clone());
        match target {
            Target::Layer(id, index) => {
                if let Some(l) = state.items.iter_mut().find(|l| l.id == *id) {
                    let mut r = l.representation(*index);
                    r.inherit_material = material.is_none();
                    if let Some(material) = material {
                        r.material = material;
                    }
                    l.set_representation(*index, r);
                }
            }
            Target::Group { expression, group } => {
                if let Some(l) = state.items.iter_mut().find(|l| {
                    l.material_only && l.expression == *expression && l.selection_group == *group
                }) {
                    if let Some(m) = material {
                        l.material = m;
                        l.visible = true;
                    } else {
                        state.items.retain(|l| {
                            !l.material_only
                                || l.expression != *expression
                                || l.selection_group != *group
                        });
                    }
                } else if let Some(material) = material {
                    if state.items.len() >= 16 {
                        self.message =
                            "At most 16 layers and group assignments; reset an assignment first."
                                .into();
                        return;
                    }
                    state.items.push(Layer {
                        inherit_material: false,
                        colour_scheme: None,
                        id: state.next_id(),
                        name: format!("Material: {}", self.rows[self.selected].name),
                        expression: expression.clone(),
                        style: Representation::Cartoon,
                        additional_representations: Vec::new(),
                        material,
                        colour: None,
                        element_colours: false,
                        visible: true,
                        material_only: true,
                        selection_group: group.clone(),
                        radius_scale: 1.,
                        bond_scale: None,
                    });
                }
            }
            Target::Defaults(_) | Target::General => return,
        }
        // Input bursts can contain several arrows before the next refresh.
        // Keep the local row current so every toggle starts from the last value.
        for row in self.rows.iter_mut().filter(|row| row.target == *target) {
            row.material = material;
        }
        self.working = Some(state.clone());
        self.pending = Some(state);
    }
    pub fn text_entry(&self) -> bool {
        self.finder.is_some() || self.edit.is_some()
    }
    pub fn handle(&mut self, key: KeyEvent, library: &mut Library, app: &mut App) {
        if let Some(edit) = &mut self.edit {
            if matches!(edit.target, Target::Defaults(_) | Target::General) {
                edit.menu.handle(key, library, app);
                if !edit.menu.open {
                    self.edit = None;
                }
                return;
            }
            let previous = edit.library.active.protein;
            let options = app.render_options;
            edit.menu.handle(key, &mut edit.library, app);
            let quality = app.render_options.quality;
            app.render_options = options;
            app.render_options.quality = quality;
            // Custom materials are global; group assignments live in the saved view.
            let custom_changed = library.custom != edit.library.custom;
            library.custom.clone_from(&edit.library.custom);
            if (custom_changed || crate::shortcuts::ctrl(key, 's'))
                && let Err(e) = library.save(&self.path)
            {
                self.message = e.to_string();
            }
            let changed = previous != edit.library.active.protein;
            let target = edit.target.clone();
            let material = edit.library.active.protein;
            let closed = !edit.menu.open;
            if changed {
                self.assign(&target, Some(material), app);
            }
            if closed {
                self.edit = None;
            }
            return;
        }
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice {
                    self.selected = i;
                }
                self.finder = None;
            }
            return;
        }
        if crate::shortcuts::ctrl(key, 'f') {
            self.finder = Some(crate::fuzzy::Finder::new(
                "material groups",
                self.rows.iter().map(|r| r.name.clone()).collect(),
            ));
            return;
        }
        if crate::shortcuts::ctrl(key, 'q') {
            app.render_options.quality = app.render_options.quality.next();
            return;
        }
        if crate::shortcuts::ctrl(key, 'c') {
            app.should_quit = true;
            self.open = false;
            return;
        }
        let Some(key) = crate::shortcuts::list_key(key) else {
            return;
        };
        match key.code {
            KeyCode::Esc => self.open = false,
            KeyCode::Up | KeyCode::Down => {
                self.selected = crate::ui::cycle_selection(
                    self.selected,
                    self.rows.len(),
                    if key.code == KeyCode::Down { 1 } else { -1 },
                )
            }
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.rows.len() - 1,
            KeyCode::Char('r') => {
                let target = self.rows[self.selected].target.clone();
                self.assign(&target, None, app);
            }
            KeyCode::Left | KeyCode::Right
                if !matches!(
                    self.rows[self.selected].target,
                    Target::Defaults(_) | Target::General
                ) =>
            {
                let row = self.rows[self.selected].clone();
                let choices = library.choices();
                let i = row
                    .material
                    .and_then(|m| choices.iter().position(|(_, p)| *p == m))
                    .map_or(0, |i| i + 1);
                let next = crate::ui::cycle_selection(
                    i,
                    choices.len() + 1,
                    if key.code == KeyCode::Right { 1 } else { -1 },
                );
                self.assign(&row.target, next.checked_sub(1).map(|i| choices[i].1), app);
            }
            KeyCode::Enter | KeyCode::Right => {
                let row = self.rows[self.selected].clone();
                let mut temporary = library.clone();
                let menu = if matches!(row.target, Target::Defaults(_) | Target::General) {
                    match row.target {
                        Target::General => crate::material_menu::Menu::general(self.path.clone()),
                        Target::Defaults(target) => {
                            crate::material_menu::Menu::defaults(self.path.clone(), target)
                        }
                        _ => unreachable!(),
                    }
                } else {
                    let material = row.material.unwrap_or(library.active.protein);
                    temporary.active.protein = material;
                    temporary.selected[0] = library
                        .choices()
                        .into_iter()
                        .find(|(_, m)| *m == material)
                        .map_or("Custom".into(), |(n, _)| n);
                    crate::material_menu::Menu::group(self.path.clone(), row.name)
                };
                self.edit = Some(Edit {
                    menu,
                    library: temporary,
                    target: row.target,
                });
            }
            _ => {}
        }
    }
    pub fn mouse(
        &mut self,
        event: crossterm::event::MouseEvent,
        whole: Rect,
        library: &mut Library,
        app: &mut App,
    ) {
        let Some(edit) = &mut self.edit else {
            return;
        };
        if matches!(edit.target, Target::Defaults(_) | Target::General) {
            edit.menu.mouse(event, whole, library, app);
            return;
        }
        let previous = edit.library.active.protein;
        let options = app.render_options;
        edit.menu.mouse(event, whole, &mut edit.library, app);
        app.render_options = options;
        let material = edit.library.active.protein;
        let target = edit.target.clone();
        if material != previous {
            self.assign(&target, Some(material), app);
        }
    }
    pub fn render(
        &self,
        frame: &mut Frame,
        library: &Library,
        quality: crate::render::quality::Quality,
    ) {
        if let Some(edit) = &self.edit {
            edit.menu.render(
                frame,
                if matches!(edit.target, Target::Defaults(_) | Target::General) {
                    library
                } else {
                    &edit.library
                },
                quality,
            );
            return;
        }
        if let Some(finder) = &self.finder {
            finder.render(frame);
            return;
        }
        let whole = frame.area();
        let width = whole.width.min(100);
        let area = crate::ui::layout::content_panel(whole, width, self.rows.len() + 11);
        let height = area.height;
        if width < 25 || height < 10 {
            return;
        }
        frame.render_widget(Clear, area);
        let block = Block::default()
            .title(" Materials by group ")
            .borders(Borders::ALL)
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let count = inner.height.saturating_sub(9) as usize;
        let start = self.selected.saturating_sub(count.saturating_sub(1));
        let mut lines = vec![
            Line::raw("General / molecule defaults / group             Material"),
            Line::raw(""),
        ];
        for (i, row) in self.rows.iter().enumerate().skip(start).take(count) {
            let name = row
                .material
                .map(|m| {
                    library
                        .choices()
                        .into_iter()
                        .find(|(_, p)| *p == m)
                        .map_or("Custom".into(), |(n, _)| n)
                })
                .unwrap_or_else(|| {
                    if matches!(row.target, Target::Defaults(_) | Target::General) {
                        "".into()
                    } else {
                        "Inherit".into()
                    }
                });
            lines.push(Line::styled(
                format!(
                    "{} {:<44.44} {}",
                    if i == self.selected { ">" } else { " " },
                    row.name,
                    name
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
            Line::raw(
                if matches!(
                    self.rows[self.selected].target,
                    Target::Defaults(_) | Target::General
                ) {
                    "Up/Down: choose   Enter/Right: open"
                } else {
                    "Up/Down: choose   Enter: open   Left/Right: group preset"
                },
            ),
            Line::raw("Ctrl+F: find   Ctrl+R: inherit   Esc: close"),
            Line::raw(""),
            Line::raw("Overlapping group assignments: later assignments take precedence."),
            Line::raw("Saved views include these assignments; material presets are shared with L."),
            Line::raw(self.message.clone()),
        ]);
        frame.render_widget(Paragraph::new(lines), inner);
    }
}
