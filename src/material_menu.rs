//! Live rendering controls; copying saves a new material without changing presets.
use crate::{
    app::App,
    materials::{self, Library},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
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
    Brightness,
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
            Self::Brightness => "Brightness (whole view)",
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
            Self::Brightness => library.brightness,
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
            Self::Brightness => (0.25, 3.0, 0.05),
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
            Self::Brightness => library.brightness = value,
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
    items
}
enum Edit {
    Value(String),
    Name(String),
}
pub struct Menu {
    pub open: bool,
    group_label: Option<String>,
    general: bool,
    target: usize,
    finder: Option<crate::fuzzy::Finder>,
    row: usize,
    edit: Option<Edit>,
    cursor: crate::text_input::Cursor,
    message: String,
    path: PathBuf,
    clipboard: Option<materials::Material>,
    new_material: bool,
    drag: Option<usize>,
}
impl Menu {
    pub fn new(path: PathBuf) -> Self {
        Self {
            open: true,
            group_label: None,
            general: false,
            target: 0,
            finder: None,
            row: 0,
            edit: None,
            cursor: Default::default(),
            message: String::new(),
            path,
            clipboard: None,
            new_material: false,
            drag: None,
        }
    }
    fn parameters(&self) -> Vec<Parameter> {
        if self.general {
            vec![Parameter::Brightness, Parameter::BondWidth]
        } else if self.group_label.is_some() {
            (0..6).map(Parameter::Material).collect()
        } else {
            parameters(self.target)
        }
    }
    pub fn general(path: PathBuf) -> Self {
        let mut m = Self::new(path);
        m.general = true;
        m.row = 2;
        m
    }
    pub fn defaults(path: PathBuf, target: usize) -> Self {
        let mut m = Self::new(path);
        m.target = target;
        m
    }
    fn first_row(&self) -> usize {
        if self.general {
            2
        } else {
            usize::from(self.group_label.is_some())
        }
    }
    pub fn group(path: PathBuf, label: String) -> Self {
        let mut m = Self::new(path);
        m.group_label = Some(label);
        m.row = 1;
        m
    }
    pub fn handle(&mut self, key: KeyEvent, library: &mut Library, app: &mut App) {
        self.drag = None;
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice {
                    let fields = self.parameters().len() + 2;
                    if i < fields {
                        self.row = i.max(self.first_row());
                    } else {
                        let choices = library.choices();
                        let i = i - fields;
                        library.selected[self.target] = choices[i].0.clone();
                        library.active.set(self.target, choices[i].1);
                        app.render_options.materials = library.active;
                        self.row = self.first_row().max(1);
                    }
                }
                self.finder = None;
            }
            return;
        }
        if self.edit.is_none() && crate::shortcuts::ctrl(key, 'f') {
            let labels = [
                if self.general { "General" } else { "Target" }.to_string(),
                if self.general {
                    "General settings"
                } else {
                    "Preset"
                }
                .into(),
            ]
            .into_iter()
            .chain(self.parameters().iter().map(|p| p.label().to_owned()))
            .chain(
                library
                    .choices()
                    .into_iter()
                    .filter(|_| !self.general)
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
            if self.row < self.first_row() {
                self.row = if key.code == KeyCode::Down {
                    self.first_row()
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
                KeyCode::Home => self.row = self.first_row(),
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
                        let step = step
                            * if key.modifiers.contains(KeyModifiers::SHIFT) {
                                5.0
                            } else {
                                1.0
                            };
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
                KeyCode::Char('n') if !self.general => {
                    self.new_material = true;
                    self.cursor.reset();
                    self.edit = Some(Edit::Name(String::new()));
                    self.message = "Name the new Matte material; Enter saves it.".into();
                }
                KeyCode::Char('d') if !self.general => {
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
                KeyCode::Char('c') if !self.general => {
                    self.clipboard = Some(library.active.get(self.target));
                }
                KeyCode::Char('v') if !self.general => {
                    if let Some(material) = self.clipboard {
                        library.active.set(self.target, material);
                        library.selected[self.target] = "Custom".into();
                    }
                }
                KeyCode::Char('s') => {
                    let mut candidate = library.clone();
                    let selected = candidate.selected[self.target].clone();
                    if !self.general
                        && candidate.custom.contains_key(&selected)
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
        Self::sync(library, app);
    }
    fn sync(library: &Library, app: &mut App) {
        app.render_options.tube_radius_scale = library.tube_radius_scale;
        app.render_options.silhouette = library.silhouette;
        app.render_options.flat_colours = library.flat_colours;
        app.render_options.brightness = library.brightness;
        app.render_options.materials = library.active;
        app.render_options.helix_width = library.helix_width;
        app.render_options.sheet_width = library.sheet_width;
        app.render_options.surface_spacing = library.surface_spacing;
        app.render_options.ion_radius_scale = library.ion_radius_scale;
        app.render_options.ligand_radius_scale = library.ligand_radius_scale;
        app.render_options.bond_scale = library.bond_scale;
    }
    fn area(
        &self,
        whole: Rect,
        library: &Library,
        quality: crate::render::quality::Quality,
    ) -> Option<Rect> {
        let width = whole.width.min(84);
        let rows = self
            .content(library, quality, width.saturating_sub(2))
            .0
            .len()
            + 2;
        let area = crate::ui::layout::content_panel(whole, width, rows);
        let height = area.height;
        if width < 25 || height < 12 {
            return None;
        }
        Some(area)
    }
    fn slider_widths(width: u16) -> (usize, usize) {
        let label = width.saturating_sub(27).clamp(8, 29) as usize;
        let bar = (usize::from(width).saturating_sub(label + 14)).clamp(3, 24);
        (label, bar)
    }
    fn content(
        &self,
        library: &Library,
        quality: crate::render::quality::Quality,
        width: u16,
    ) -> (Vec<Line<'static>>, Vec<(usize, usize)>) {
        let mut lines = if self.general {
            vec![
                Line::raw("General — applies to the whole view"),
                Line::raw(""),
            ]
        } else {
            vec![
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
            ]
        };
        let mut sliders = Vec::new();
        let params = self.parameters();
        let (label_width, bar_width) = Self::slider_widths(width);
        for row in usize::from(self.general)..=params.len() {
            if !self.general && matches!(row, 1 | 5 | 6) {
                lines.push(Line::raw(""));
            }
            if row > 0
                && !self.general
                && !matches!(params[row - 1], Parameter::Material(_))
                && (row == 1 || matches!(params[row - 2], Parameter::Material(_)))
            {
                lines.push(Line::raw(""));
                lines.push(Line::raw("Geometry defaults for this molecule type"));
            }
            let selected = self.row == row + 1;
            let style = Style::default().fg(if selected { Color::Cyan } else { Color::White });
            let marker = if selected { ">" } else { " " };
            if row == 0 {
                lines.push(Line::styled(
                    format!("{marker} Preset: {}", library.selected[self.target]),
                    style,
                ));
            } else {
                let parameter = params[row - 1];
                let (low, high, _) = parameter.range();
                let value = parameter.value(library, self.target);
                let position =
                    (((value - low) / (high - low)) * (bar_width - 1) as f64).round() as usize;
                let track = (0..bar_width)
                    .map(|i| if i == position { '●' } else { '─' })
                    .collect::<String>();
                sliders.push((row - 1, lines.len()));
                lines.push(Line::from(vec![
                    Span::styled(
                        format!(
                            "{marker} {:<label_width$.label_width$} [",
                            parameter.label()
                        ),
                        style,
                    ),
                    Span::styled(
                        track,
                        Style::default().fg(if selected {
                            Color::Cyan
                        } else {
                            Color::DarkGray
                        }),
                    ),
                    Span::styled(format!("] {value:>6.2}"), style),
                ]));
            }
        }
        lines.extend([
            Line::raw(""),
            Line::raw(format!(
                "Mesh quality: {} (Ctrl+Q; independent of pixels)",
                quality.label()
            )),
            Line::raw(""),
            Line::raw("Up/Down: field   Left/Right: slider   Shift: larger steps"),
            Line::raw("Enter: exact value   Mouse: drag sliders (enable Q in the view)"),
            Line::raw(if self.general {
                "General settings are independent of molecule material presets."
            } else {
                "Ctrl+N: new   Ctrl+D: duplicate   c/v: copy/paste"
            }),
            Line::raw("Ctrl+S: save   Ctrl+R: reset   Esc: close"),
            Line::raw(""),
            Line::raw(if self.general {
                "Brightness 1 is neutral; higher values can clip bright colours."
            } else {
                "Opacity: 0 transparent, 1 opaque. Higher shininess = smaller highlight."
            }),
            Line::raw("Colours: E. Pixel alpha / text dithering. All exports use these settings."),
        ]);
        if let Some(edit) = &self.edit {
            lines.push(Line::raw(""));
            let (prefix, text) = match edit {
                Edit::Value(s) => ("Value: ", s),
                Edit::Name(s) => (
                    if self.new_material {
                        "New name: "
                    } else {
                        "Copy name: "
                    },
                    s,
                ),
            };
            lines.push(
                self.cursor
                    .line(prefix, text, "", width.saturating_sub(2))
                    .style(Style::default().fg(Color::Yellow)),
            );
        }
        lines.push(Line::raw(self.message.clone()));
        (lines, sliders)
    }
    fn scroll(&self, lines: &[Line<'_>], height: u16) -> u16 {
        let height = height.saturating_sub(u16::from(!self.message.is_empty()));
        (if self.edit.is_some() {
            lines
                .len()
                .saturating_sub(height.saturating_sub(2) as usize)
        } else {
            lines
                .iter()
                .position(|l| l.to_string().starts_with("> "))
                .unwrap_or(0)
                .saturating_sub(height.saturating_sub(5) as usize)
        }) as u16
    }
    pub fn mouse(&mut self, event: MouseEvent, whole: Rect, library: &mut Library, app: &mut App) {
        if matches!(event.kind, MouseEventKind::Up(_)) {
            self.drag = None;
            return;
        }
        if self.edit.is_some() || self.finder.is_some() {
            self.drag = None;
            return;
        }
        if !matches!(
            event.kind,
            MouseEventKind::Down(MouseButton::Left) | MouseEventKind::Drag(MouseButton::Left)
        ) {
            return;
        }
        let Some(area) = self.area(whole, library, app.render_options.quality) else {
            self.drag = None;
            return;
        };
        let (lines, sliders) = self.content(
            library,
            app.render_options.quality,
            area.width.saturating_sub(2),
        );
        let scroll = self.scroll(&lines, area.height);
        let (label_width, bar_width) = Self::slider_widths(area.width.saturating_sub(2));
        let x = area.x + 1 + label_width as u16 + 4;
        let field = if matches!(event.kind, MouseEventKind::Down(_)) {
            sliders.iter().find_map(|&(i, line)| {
                let y = i32::from(area.y) + 1 + line as i32 - i32::from(scroll);
                (y > i32::from(area.y)
                    && y < i32::from(area.bottom()) - 1
                    && i32::from(event.row) == y
                    && event.column >= x
                    && event.column < x + bar_width as u16)
                    .then_some(i)
            })
        } else {
            self.drag
        };
        if let Some(i) = field {
            self.drag = Some(i);
            self.row = i + 2;
            let parameter = self.parameters()[i];
            let (low, high, _) = parameter.range();
            let fraction = f64::from(event.column.saturating_sub(x).min(bar_width as u16 - 1))
                / (bar_width - 1) as f64;
            let value = low + fraction * (high - low);
            let value = if matches!(parameter, Parameter::Material(3)) {
                value.round()
            } else {
                (value * 100.).round() / 100.
            };
            let _ = parameter.set(library, self.target, value);
            Self::sync(library, app);
        }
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
        let Some(area) = self.area(frame.area(), library, quality) else {
            return;
        };
        frame.render_widget(Clear, area);
        let (lines, _) = self.content(library, quality, area.width.saturating_sub(2));
        let scroll = self.scroll(&lines, area.height);
        frame.render_widget(
            Paragraph::new(lines)
                .scroll((scroll, 0))
                .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title(" Rendering: materials and geometry "),
                ),
            area,
        );
        // Keep save/error feedback visible when controls fill the right panel.
        if !self.message.is_empty() && area.height > 2 {
            frame.render_widget(
                Paragraph::new(self.message.as_str()).style(
                    Style::default()
                        .fg(Color::Yellow)
                        .bg(Color::Rgb(20, 24, 32)),
                ),
                Rect::new(
                    area.x + 1,
                    area.bottom() - 2,
                    area.width.saturating_sub(2),
                    1,
                ),
            );
        }
    }
}
