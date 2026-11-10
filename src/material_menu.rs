//! Live rendering controls; copying saves a new material without changing presets.
use crate::{
    app::App,
    materials::{self, Library},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};
use std::path::PathBuf;
#[derive(Clone, Copy)]
enum Parameter {
    Material(usize),
    Helix,
    Sheet,
    Grid,
    IonRadius,
    LigandRadius,
    BondWidth,
    TubeRadius,
}
impl Parameter {
    fn label(self) -> &'static str {
        match self {
            Self::Material(i) => [
                "Ambient light",
                "Diffuse shading",
                "Highlight strength",
                "Shininess",
                "Opacity",
                "Glow strength",
            ][i],
            Self::Helix => "Helix width multiplier",
            Self::Sheet => "Sheet width multiplier",
            Self::Grid => "Surface grid spacing (Å)",
            Self::IonRadius => "Ion radius multiplier",
            Self::LigandRadius => "Atom radius multiplier",
            Self::BondWidth => "Base bond width multiplier",
            Self::TubeRadius => "Tube/coil radius multiplier",
        }
    }
    fn value(self, library: &Library, target: usize) -> f64 {
        match self {
            Self::Material(i) => library.active.get(target).values()[i],
            Self::Helix => library.helix_width,
            Self::Sheet => library.sheet_width,
            Self::Grid => library.surface_spacing,
            Self::IonRadius => library.ion_radius_scale,
            Self::LigandRadius => library.ligand_radius_scale,
            Self::BondWidth => library.bond_scale,
            Self::TubeRadius => library.tube_radius_scale,
        }
    }
    fn range(self) -> (f64, f64, f64) {
        match self {
            Self::Material(3) => (1.0, 256.0, 4.0),
            Self::Material(_) => (0.0, 1.0, 0.05),
            Self::Helix | Self::Sheet => (0.1, 3.0, 0.1),
            Self::Grid => (0.75, 4.0, 0.25),
            Self::TubeRadius | Self::IonRadius | Self::LigandRadius => (0.1, 5.0, 0.1),
            Self::BondWidth => (0.1, 3.0, 0.1),
        }
    }
    fn set(self, library: &mut Library, target: usize, value: f64) -> anyhow::Result<()> {
        let (low, high, _) = self.range();
        anyhow::ensure!(
            value.is_finite() && (low..=high).contains(&value),
            "{} must be {low}..{high}",
            self.label()
        );
        match self {
            Self::Material(i) => {
                let mut material = library.active.get(target);
                material.set(i, value)?;
                library.active.set(target, material);
                if !library.custom.contains_key(&library.selected[target]) {
                    library.selected[target] = "Custom".into();
                }
            }
            Self::Helix => library.helix_width = value,
            Self::Sheet => library.sheet_width = value,
            Self::Grid => library.surface_spacing = value,
            Self::IonRadius => library.ion_radius_scale = value,
            Self::LigandRadius => library.ligand_radius_scale = value,
            Self::BondWidth => library.bond_scale = value,
            Self::TubeRadius => library.tube_radius_scale = value,
        }
        Ok(())
    }
}
fn parameters(target: usize) -> Vec<Parameter> {
    let mut items = (0..6).map(Parameter::Material).collect::<Vec<_>>();
    if target == 0 {
        items.extend([Parameter::Helix, Parameter::Sheet, Parameter::TubeRadius]);
    }
    if target == 3 {
        items.push(Parameter::Grid);
    }
    if target == 2 {
        items.push(Parameter::IonRadius);
    }
    if target == 1 {
        items.push(Parameter::LigandRadius);
    }
    if target != 2 && target != 3 {
        items.push(Parameter::BondWidth);
    }
    items
}
enum Edit {
    Value(String),
    Name(String),
}
pub struct Menu {
    pub open: bool,
    group_label: Option<String>,
    target: usize,
    finder: Option<crate::fuzzy::Finder>,
    row: usize,
    edit: Option<Edit>,
    cursor: crate::text_input::Cursor,
    message: String,
    path: PathBuf,
    clipboard: Option<materials::Material>,
    new_material: bool,
}
impl Menu {
    pub fn new(path: PathBuf) -> Self {
        Self {
            open: true,
            group_label: None,
            target: 0,
            finder: None,
            row: 0,
            edit: None,
            cursor: Default::default(),
            message: String::new(),
            path,
            clipboard: None,
            new_material: false,
        }
    }
    fn parameters(&self) -> Vec<Parameter> {
        if self.group_label.is_some() {
            (0..6).map(Parameter::Material).collect()
        } else {
            parameters(self.target)
        }
    }
    pub fn group(path: PathBuf, label: String) -> Self {
        let mut m = Self::new(path);
        m.group_label = Some(label);
        m.row = 1;
        m
    }
    pub fn handle(&mut self, key: KeyEvent, library: &mut Library, app: &mut App) {
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice {
                    let fields = self.parameters().len() + 2;
                    if i < fields {
                        self.row = if i == 0 && self.group_label.is_some() {
                            1
                        } else {
                            i
                        };
                    } else {
                        let choices = library.choices();
                        let i = i - fields;
                        library.selected[self.target] = choices[i].0.clone();
                        library.active.set(self.target, choices[i].1);
                        app.render_options.materials = library.active;
                        self.row = 1;
                    }
                }
                self.finder = None;
            }
            return;
        }
        if self.edit.is_none() && crate::shortcuts::ctrl(key, 'f') {
            let labels = ["Target".to_string(), "Preset".into()]
                .into_iter()
                .chain(self.parameters().iter().map(|p| p.label().to_owned()))
                .chain(
                    library
                        .choices()
                        .into_iter()
                        .map(|(name, _)| format!("Preset: {name}")),
                )
                .collect();
            self.finder = Some(crate::fuzzy::Finder::new(
                "material controls and presets",
                labels,
            ));
            return;
        }
        let key = crate::shortcuts::normalize(key);
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.open = false;
            app.should_quit = true;
            return;
        }
        if crate::shortcuts::ctrl(key, 'q') {
            app.render_options.quality = app.render_options.quality.next();
            return;
        }
        if self.edit.is_none()
            && crate::shortcuts::plain(key)
            && matches!(key.code, KeyCode::Up | KeyCode::Down)
        {
            self.row = crate::ui::cycle_selection(
                self.row,
                self.parameters().len() + 2,
                if key.code == KeyCode::Down { 1 } else { -1 },
            );
            if self.group_label.is_some() && self.row == 0 {
                self.row = if key.code == KeyCode::Down {
                    1
                } else {
                    self.parameters().len() + 1
                };
            }
            return;
        }
        let key = if self.edit.is_some() {
            crate::shortcuts::form_key(key)
        } else {
            let Some(key) = crate::shortcuts::list_key(key) else {
                return;
            };
            key
        };
        let edit_params = self.parameters();
        if let Some(edit) = &mut self.edit {
            let (text, numeric) = match edit {
                Edit::Value(s) => (s, true),
                Edit::Name(s) => (s, false),
            };
            if self
                .cursor
                .handle(text, key, if numeric { 32 } else { 128 }, |c| {
                    !numeric || c.is_ascii_digit() || ".-+eE".contains(c)
                })
                .is_some()
            {
                return;
            }
            match key.code {
                KeyCode::Esc => self.edit = None,
                KeyCode::Char('r') if crate::shortcuts::ctrl(key, 'r') => {
                    if let Edit::Value(s) = edit {
                        *s = edit_params[self.row - 2]
                            .value(&Library::default(), self.target)
                            .to_string();
                    }
                }
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => match edit {
                    Edit::Value(s) | Edit::Name(s) => s.clear(),
                },
                KeyCode::Backspace => match edit {
                    Edit::Value(s) | Edit::Name(s) => {
                        s.pop();
                    }
                },
                KeyCode::Char(c)
                    if !c.is_control()
                        && !key.modifiers.intersects(
                            KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                        ) =>
                {
                    match edit {
                        Edit::Value(s)
                            if s.len() < 32 && (c.is_ascii_digit() || ".-+eE".contains(c)) =>
                        {
                            s.push(c)
                        }
                        Edit::Name(s) if s.len() < 128 => s.push(c),
                        _ => {}
                    }
                }
                KeyCode::Enter => {
                    let result = (|| -> anyhow::Result<()> {
                        match self.edit.as_ref().unwrap() {
                            Edit::Value(text) => self.parameters()[self.row - 2].set(
                                library,
                                self.target,
                                text.trim().parse::<f64>()?,
                            )?,
                            Edit::Name(text) => {
                                let name = text.trim();
                                let mut candidate = library.clone();
                                let material = if self.new_material {
                                    materials::Material::MATTE
                                } else {
                                    candidate.active.get(self.target)
                                };
                                candidate.copy(name, material)?;
                                candidate.active.set(self.target, material);
                                candidate.selected[self.target] = name.into();
                                candidate.save(&self.path)?;
                                *library = candidate;
                                self.message = format!("Saved material: {name}");
                            }
                        }
                        Ok(())
                    })();
                    match result {
                        Ok(()) => self.edit = None,
                        Err(e) => self.message = e.to_string(),
                    }
                }
                _ => {}
            }
        } else {
            let params = self.parameters();
            match key.code {
                KeyCode::Home => self.row = usize::from(self.group_label.is_some()),
                KeyCode::End => self.row = params.len() + 1,
                KeyCode::Esc => self.open = false,
                KeyCode::Left | KeyCode::Right => {
                    let direction = if key.code == KeyCode::Left { -1.0 } else { 1.0 };
                    if self.row == 0 {
                        if self.group_label.is_none() {
                            self.target =
                                crate::ui::cycle_selection(self.target, 4, direction as isize);
                            self.message.clear();
                        }
                    } else if self.row == 1 {
                        let choices = library.choices();
                        let selected = choices
                            .iter()
                            .position(|(n, _)| n == &library.selected[self.target])
                            .unwrap_or(0);
                        let index = (selected as isize + direction as isize)
                            .rem_euclid(choices.len() as isize)
                            as usize;
                        library.selected[self.target] = choices[index].0.clone();
                        library.active.set(self.target, choices[index].1);
                    } else {
                        let parameter = params[self.row - 2];
                        let (low, high, step) = parameter.range();
                        let next = (parameter.value(library, self.target) + direction * step)
                            .clamp(low, high);
                        let _ = parameter.set(library, self.target, next);
                    }
                }
                KeyCode::Enter if self.row >= 2 => {
                    self.cursor.reset();
                    self.edit = Some(Edit::Value(String::new()));
                    self.message = "Type a value; Enter applies, Esc cancels.".into();
                }
                KeyCode::Char('n') => {
                    self.new_material = true;
                    self.cursor.reset();
                    self.edit = Some(Edit::Name(String::new()));
                    self.message = "Name the new Matte material; Enter saves it.".into();
                }
                KeyCode::Char('d') => {
                    self.new_material = false;
                    let name =
                        crate::ui::copy_name_limit(&library.selected[self.target], 128, |name| {
                            library.choices().iter().any(|(n, _)| n == name)
                        });
                    self.cursor.reset();
                    self.edit = Some(Edit::Name(name));
                    self.message =
                        "Edit the copy name, then Enter saves it. Parameters remain editable."
                            .into();
                }
                KeyCode::Char('c') => {
                    self.clipboard = Some(library.active.get(self.target));
                }
                KeyCode::Char('v') => {
                    if let Some(material) = self.clipboard {
                        library.active.set(self.target, material);
                        library.selected[self.target] = "Custom".into();
                    }
                }
                KeyCode::Char('s') => {
                    let mut candidate = library.clone();
                    let selected = candidate.selected[self.target].clone();
                    if candidate.custom.contains_key(&selected)
                        && let Err(error) =
                            candidate.update(&selected, candidate.active.get(self.target))
                    {
                        self.message = error.to_string();
                        return;
                    }
                    self.message = match candidate.save(&self.path) {
                        Ok(()) => {
                            *library = candidate;
                            "Saved rendering choices and custom material for future runs.".into()
                        }
                        Err(e) => e.to_string(),
                    }
                }
                KeyCode::Char('r') => {
                    if self.row >= 2 {
                        let parameter = params[self.row - 2];
                        let defaults = Library::default();
                        let _ = parameter.set(
                            library,
                            self.target,
                            parameter.value(&defaults, self.target),
                        );
                    } else if self.row == 0 {
                        self.target = 0;
                    } else {
                        library.active.set(self.target, materials::Material::MATTE);
                        library.selected[self.target] = "Matte".into();
                    }
                }
                _ => {}
            }
        }
        app.render_options.tube_radius_scale = library.tube_radius_scale;
        app.render_options.silhouette = library.silhouette;
        app.render_options.flat_colours = library.flat_colours;
        app.render_options.materials = library.active;
        app.render_options.helix_width = library.helix_width;
        app.render_options.sheet_width = library.sheet_width;
        app.render_options.surface_spacing = library.surface_spacing;
        app.render_options.ion_radius_scale = library.ion_radius_scale;
        app.render_options.ligand_radius_scale = library.ligand_radius_scale;
        app.render_options.bond_scale = library.bond_scale;
    }
    pub fn render(
        &self,
        frame: &mut Frame,
        library: &Library,
        quality: crate::render::quality::Quality,
    ) {
        if let Some(finder) = &self.finder {
            finder.render(frame);
            return;
        }
        let whole = frame.area();
        let width = whole.width.min(84);
        let height = whole.height.min(35);
        if width < 25 || height < 12 {
            return;
        }
        let area = Rect::new(
            whole.x + (whole.width - width) / 2,
            whole.y + (whole.height - height) / 2,
            width,
            height,
        );
        frame.render_widget(Clear, area);
        let mut lines = vec![
            Line::raw(format!(
                "{} Target: {}  (Left/Right changes)",
                if self.row == 0 { ">" } else { " " },
                self.group_label.as_deref().unwrap_or(
                    [
                        "Protein representations",
                        "Ligand spheres",
                        "Ion spheres",
                        "Gaussian surface"
                    ][self.target]
                )
            )),
            Line::raw(""),
        ];
        let mut rows = vec![format!("Preset: {}", library.selected[self.target])];
        rows.extend(
            self.parameters()
                .iter()
                .map(|p| format!("{}: {:.2}", p.label(), p.value(library, self.target))),
        );
        for (row, label) in rows.into_iter().enumerate() {
            if matches!(row, 1 | 5 | 6) {
                lines.push(Line::raw(""));
            }
            if row == 7 {
                lines.push(Line::raw(""));
                lines.push(Line::raw(
                    "Geometry (target settings, separate from material presets)",
                ));
            }
            lines.push(Line::styled(
                format!("{} {label}", if self.row == row + 1 { ">" } else { " " }),
                Style::default().fg(if self.row == row + 1 {
                    Color::Cyan
                } else {
                    Color::White
                }),
            ));
        }
        lines.extend([
            Line::raw(""),
            Line::raw(format!(
                "Mesh quality: {} (Ctrl+Q; independent of pixels)",
                quality.label()
            )),
            Line::raw(""),
            Line::raw("Up/Down: field   Left/Right: change   Enter: type exact value"),
            Line::raw("Ctrl+N: new   Ctrl+D: duplicate   c/v: copy/paste"),
            Line::raw("Ctrl+S: save   Ctrl+R: reset   Esc: close"),
            Line::raw(""),
            Line::raw("Opacity: 0 transparent, 1 opaque. Higher shininess = smaller highlight."),
            Line::raw("Colours: E. Pixel alpha / text dithering. All exports use these settings."),
        ]);
        if let Some(edit) = &self.edit {
            lines.push(Line::raw(""));
            let (prefix, text) = match edit {
                Edit::Value(s) => ("Value: ", s),
                Edit::Name(s) => ("Copy name: ", s),
            };
            lines.push(
                self.cursor
                    .line(prefix, text, "", width.saturating_sub(2))
                    .style(Style::default().fg(Color::Yellow)),
            );
        }
        lines.push(Line::raw(self.message.clone()));
        frame.render_widget(
            Paragraph::new(lines.clone())
                .scroll((
                    if self.edit.is_some() {
                        lines
                            .len()
                            .saturating_sub(height.saturating_sub(2) as usize)
                    } else {
                        lines
                            .iter()
                            .position(|l| l.to_string().starts_with("> "))
                            .unwrap_or(0)
                            .saturating_sub(height.saturating_sub(5) as usize)
                    } as u16,
                    0,
                ))
                .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title(" Rendering: materials and geometry "),
                ),
            area,
        );
    }
}
