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
            ][i],
            Self::Helix => "Helix width multiplier",
            Self::Sheet => "Sheet width multiplier",
            Self::Grid => "Surface grid spacing (Å)",
        }
    }
    fn value(self, library: &Library, target: usize) -> f64 {
        match self {
            Self::Material(i) => library.active.get(target).values()[i],
            Self::Helix => library.helix_width,
            Self::Sheet => library.sheet_width,
            Self::Grid => library.surface_spacing,
        }
    }
    fn range(self) -> (f64, f64, f64) {
        match self {
            Self::Material(3) => (1.0, 256.0, 4.0),
            Self::Material(_) => (0.0, 1.0, 0.05),
            Self::Helix | Self::Sheet => (0.1, 3.0, 0.1),
            Self::Grid => (0.75, 4.0, 0.25),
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
        }
        Ok(())
    }
}
fn parameters(target: usize) -> Vec<Parameter> {
    let mut items = (0..5).map(Parameter::Material).collect::<Vec<_>>();
    if target == 0 {
        items.extend([Parameter::Helix, Parameter::Sheet]);
    }
    if target == 3 {
        items.push(Parameter::Grid);
    }
    items
}
enum Edit {
    Value(String),
    Name(String),
}
pub struct Menu {
    pub open: bool,
    target: usize,
    row: usize,
    edit: Option<Edit>,
    message: String,
    path: PathBuf,
}
impl Menu {
    pub fn new(path: PathBuf) -> Self {
        Self {
            open: true,
            target: 2,
            row: 0,
            edit: None,
            message: String::new(),
            path,
        }
    }
    pub fn handle(&mut self, key: KeyEvent, library: &mut Library, app: &mut App) {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            self.open = false;
            app.should_quit = true;
            return;
        }
        if let Some(edit) = &mut self.edit {
            match key.code {
                KeyCode::Esc => self.edit = None,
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
                            Edit::Value(text) => parameters(self.target)[self.row - 1].set(
                                library,
                                self.target,
                                text.trim().parse::<f64>()?,
                            )?,
                            Edit::Name(text) => {
                                let name = text.trim();
                                let mut candidate = library.clone();
                                candidate.copy(name, candidate.active.get(self.target))?;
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
            let params = parameters(self.target);
            match key.code {
                KeyCode::Esc | KeyCode::Char('K') => self.open = false,
                KeyCode::Tab | KeyCode::BackTab => {
                    self.target = (self.target + if key.code == KeyCode::Tab { 1 } else { 3 }) % 4;
                    self.row = self.row.min(parameters(self.target).len());
                    self.message.clear();
                }
                KeyCode::Up => {
                    self.row = crate::ui::cycle_selection(self.row, params.len() + 1, -1)
                }
                KeyCode::Down => {
                    self.row = crate::ui::cycle_selection(self.row, params.len() + 1, 1)
                }
                KeyCode::Left | KeyCode::Right => {
                    let direction = if key.code == KeyCode::Left { -1.0 } else { 1.0 };
                    if self.row == 0 {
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
                        let parameter = params[self.row - 1];
                        let (low, high, step) = parameter.range();
                        let next = (parameter.value(library, self.target) + direction * step)
                            .clamp(low, high);
                        let _ = parameter.set(library, self.target, next);
                    }
                }
                KeyCode::Enter if self.row > 0 => {
                    self.edit = Some(Edit::Value(String::new()));
                    self.message = "Type a value; Enter applies, Esc cancels.".into();
                }
                KeyCode::Char('c') => {
                    self.edit = Some(Edit::Name(String::new()));
                    self.message =
                        "Name the material copy; the original preset stays unchanged.".into();
                }
                KeyCode::Char('d') => {
                    let name =
                        crate::ui::copy_name_limit(&library.selected[self.target], 128, |name| {
                            library.choices().iter().any(|(n, _)| n == name)
                        });
                    self.edit = Some(Edit::Name(name));
                    self.message =
                        "Edit the copy name, then Enter saves it. Parameters remain editable."
                            .into();
                }
                KeyCode::Char('e') => {
                    if library.custom.contains_key(&library.selected[self.target]) {
                        self.row = 1;
                        self.message = "Edit parameters, then s saves this custom material.".into();
                    } else {
                        self.edit = Some(Edit::Name(crate::ui::copy_name_limit(
                            &library.selected[self.target],
                            128,
                            |name| library.choices().iter().any(|(n, _)| n == name),
                        )));
                        self.message = "Name a copy of this built-in preset to edit.".into();
                    }
                }
                KeyCode::Char('q') => {
                    app.render_options.quality = app.render_options.quality.next()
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
                    library.active.set(self.target, materials::Material::MATTE);
                    library.selected[self.target] = "Matte".into();
                }
                _ => {}
            }
        }
        app.render_options.materials = library.active;
        app.render_options.helix_width = library.helix_width;
        app.render_options.sheet_width = library.sheet_width;
        app.render_options.surface_spacing = library.surface_spacing;
    }
    pub fn render(
        &self,
        frame: &mut Frame,
        library: &Library,
        quality: crate::render::quality::Quality,
    ) {
        let whole = frame.area();
        let width = whole.width.min(84);
        let height = whole.height.min(22);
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
                "Target: {}  (Tab changes)",
                [
                    "Protein cartoon",
                    "Ligand spheres",
                    "Ion spheres",
                    "Gaussian surface"
                ][self.target]
            )),
            Line::raw(""),
        ];
        let mut rows = vec![format!("Preset: {}", library.selected[self.target])];
        rows.extend(
            parameters(self.target)
                .iter()
                .map(|p| format!("{}: {:.2}", p.label(), p.value(library, self.target))),
        );
        for (row, label) in rows.into_iter().enumerate() {
            lines.push(Line::styled(
                format!("{} {label}", if self.row == row { ">" } else { " " }),
                Style::default().fg(if self.row == row {
                    Color::Cyan
                } else {
                    Color::White
                }),
            ));
        }
        lines.extend([
            Line::raw(""),
            Line::raw(format!(
                "Mesh quality: {} (q changes; independent of pixels)",
                quality.label()
            )),
            Line::raw("Up/Down: parameter   Left/Right: change   Enter: type value"),
            Line::raw("d/c: duplicate   e: edit   s: save   r: Matte   Esc/K: close"),
            Line::raw("Opacity: 0 transparent, 1 opaque. Higher shininess = smaller highlight."),
            Line::raw("Colours: E. Pixel alpha / text dithering. All exports use these settings."),
        ]);
        if let Some(edit) = &self.edit {
            lines.push(Line::styled(
                match edit {
                    Edit::Value(s) => format!("Value: {s}_"),
                    Edit::Name(s) => format!("Copy name: {s}_"),
                },
                Style::default().fg(Color::Yellow),
            ));
        }
        lines.push(Line::raw(self.message.clone()));
        frame.render_widget(
            Paragraph::new(lines)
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
