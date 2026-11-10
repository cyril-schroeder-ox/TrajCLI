//! One editor for overlays and residue detail. Groups select; layers draw.
use crate::{
    completion,
    layers::{Layer, State, Style as Representation},
    materials::{Library, Material},
    trajectory::SelectionGroup,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
const COLOUR_MODES: &[&str] = &[
    "element",
    "inherit",
    "hex",
    "structure",
    "chain",
    "bfactor",
    "sequence",
    "plddt",
    "hydrophobicity",
    "charge",
    "electrostatic",
    "nucleotide",
];
fn property(name: &str) -> Option<crate::render::color::ColorSchemeType> {
    use crate::render::color::ColorSchemeType as C;
    Some(match name {
        "structure" => C::Structure,
        "chain" => C::Chain,
        "bfactor" => C::BFactor,
        "sequence" => C::Rainbow,
        "plddt" => C::Plddt,
        "hydrophobicity" => C::Hydrophobicity,
        "charge" => C::ResidueCharge,
        "electrostatic" => C::Electrostatic,
        "nucleotide" => C::Nucleotide,
        _ => return None,
    })
}
fn colour_text(layer: &Layer) -> String {
    if let Some(rgb) = layer.colour {
        return crate::appearance::hex(rgb);
    }
    if let Some(kind) = layer.colour_scheme {
        return COLOUR_MODES
            .iter()
            .find(|n| property(n) == Some(kind))
            .unwrap_or(&"inherit")
            .to_string();
    }
    if layer.element_colours {
        "element"
    } else {
        "inherit"
    }
    .into()
}
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum Field {
    Expression,
    Name,
    Representation,
    Material,
    Opacity,
    Colour,
    Radius,
    BondWidth,
}
impl Field {
    const ALL: [Self; 8] = [
        Self::Expression,
        Self::Name,
        Self::Representation,
        Self::Material,
        Self::Opacity,
        Self::Colour,
        Self::Radius,
        Self::BondWidth,
    ];
    fn cycle(self, direction: isize) -> Self {
        Self::ALL[crate::ui::cycle_selection(self as usize, Self::ALL.len(), direction)]
    }
}
struct Editor {
    cursors: [crate::text_input::Cursor; 8],
    layer: Layer,
    row: Field,
    colour: String,
    opacity: String,
    radius: String,
    bond: String,
    hex_colour: String,
    replace_colour: bool,
}
pub struct Menu {
    pub open: bool,
    pub loading: bool,
    pub error: String,
    pub groups: Vec<SelectionGroup>,
    pub values: completion::Values,
    pub state: State,
    selected: usize,
    finder: Option<crate::fuzzy::Finder>,
    edit: Option<Editor>,
    choices: Vec<(String, Material)>,
    picker: Option<crate::colour_picker::Picker>,
}
impl Menu {
    pub fn new(state: State, library: &Library, expression: Option<String>) -> Self {
        let mut result = Self {
            open: true,
            loading: false,
            error: String::new(),
            groups: Vec::new(),
            values: Default::default(),
            state,
            selected: 0,
            finder: None,
            edit: None,
            choices: library.choices(),
            picker: None,
        };
        if let Some(expression) = expression {
            result.new_layer(expression);
        }
        result
    }
    fn new_layer(&mut self, expression: String) {
        if self.state.items.len() >= 16 {
            self.error = "At most 16 layers; remove one first.".into();
            return;
        }
        self.edit = Some(Editor {
            cursors: Default::default(),
            layer: Layer {
                inherit_material: false,
                colour_scheme: None,
                id: self.state.next_id(),
                name: String::new(),
                expression,
                style: Representation::Sidechains,
                material: Material::MATTE,
                colour: None,
                element_colours: true,
                radius_scale: 1.0,
                bond_scale: Some(1.0),
                material_only: false,
                selection_group: None,
                visible: true,
            },
            row: Field::Expression,
            radius: "1".into(),
            bond: "1".into(),
            colour: "element".into(),
            opacity: "1".into(),
            hex_colour: "FFFFFF".into(),
            replace_colour: false,
        });
        self.error.clear();
    }
    pub fn handle(&mut self, key: KeyEvent) -> Option<State> {
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice {
                    if let Some(edit) = &mut self.edit {
                        if edit.row == Field::Representation {
                            edit.layer.style = Representation::ALL[i];
                            edit.layer.material_only = false;
                            if edit.layer.style == Representation::Surface {
                                edit.colour = "inherit".into();
                                edit.layer.element_colours = false;
                                edit.layer.material.opacity = 0.35;
                                edit.opacity = "0.35".into();
                            }
                        } else if edit.row == Field::Material {
                            edit.layer.inherit_material = i == 0;
                            if i > 0 {
                                edit.layer.material = self.choices[i - 1].1;
                                edit.opacity = edit.layer.material.opacity.to_string();
                            }
                        } else if edit.row == Field::Colour {
                            edit.colour = if COLOUR_MODES[i] == "hex" {
                                edit.hex_colour.clone()
                            } else {
                                COLOUR_MODES[i].into()
                            };
                            edit.replace_colour = COLOUR_MODES[i] == "hex";
                        }
                    } else {
                        self.selected = i;
                    }
                }
                self.finder = None;
            }
            return None;
        }
        if !self.loading && self.picker.is_none() && crate::shortcuts::ctrl(key, 'f') {
            let choices =
                if let Some(edit) = &self.edit {
                    match edit.row {
                        Field::Representation => Some((
                            "representations",
                            Representation::ALL
                                .iter()
                                .map(|s| s.label().to_owned())
                                .collect(),
                        )),
                        Field::Material => Some((
                            "materials",
                            std::iter::once("Inherit".into())
                                .chain(self.choices.iter().map(|(name, _)| name.clone()))
                                .collect(),
                        )),
                        Field::Colour => Some((
                            "colour properties",
                            COLOUR_MODES.iter().map(|n| n.to_string()).collect(),
                        )),
                        _ => None,
                    }
                } else {
                    Some((
                        "layers",
                        std::iter::once("Base viewer representation".into())
                            .chain(self.state.items.iter().map(|l| {
                                format!("{}  {}  {}", l.name, l.expression, l.style.label())
                            }))
                            .collect(),
                    ))
                };
            if let Some((title, labels)) = choices {
                self.finder = Some(crate::fuzzy::Finder::new(title, labels));
            }
            return None;
        }
        if self.loading {
            if key.code == KeyCode::Esc {
                self.open = false;
            }
            return None;
        }
        if let Some(picker) = &mut self.picker {
            match picker.handle(key) {
                Some(crate::colour_picker::Action::Cancel) => self.picker = None,
                Some(crate::colour_picker::Action::Reset) => {
                    if let Some(edit) = &mut self.edit {
                        edit.colour = "element".into();
                        edit.row = Field::Radius;
                    }
                    self.picker = None;
                }
                Some(crate::colour_picker::Action::Apply(rgb)) => {
                    if let Some(edit) = &mut self.edit {
                        edit.colour = crate::appearance::hex(rgb)[1..].into();
                        edit.hex_colour = edit.colour.clone();
                        edit.replace_colour = false;
                        edit.row = Field::Radius;
                    }
                    self.picker = None;
                }
                None => {}
            }
            return None;
        }
        let key = if self.edit.is_some() {
            crate::shortcuts::form_key(key)
        } else {
            key
        };
        if let Some(edit) = &mut self.edit {
            let i = edit.row as usize;
            if matches!(key.code, KeyCode::Up | KeyCode::Down) {
                edit.cursors[i].finish();
            }
            let arrows =
                matches!(key.code, KeyCode::Left | KeyCode::Right) && crate::shortcuts::plain(key);
            let plain_text = matches!(edit.row, Field::Expression | Field::Name);
            if edit.row == Field::Colour
                && matches!(key.code,KeyCode::Char(c) if crate::shortcuts::plain(key)&&(c.is_ascii_hexdigit()||c=='#'))
                && (edit.replace_colour || COLOUR_MODES.contains(&edit.colour.as_str()))
            {
                edit.colour.clear();
                edit.replace_colour = false;
                edit.cursors[i].reset();
            }
            let text = match edit.row {
                Field::Expression => Some(&mut edit.layer.expression),
                Field::Name => Some(&mut edit.layer.name),
                Field::Opacity => Some(&mut edit.opacity),
                Field::Radius => Some(&mut edit.radius),
                Field::BondWidth => Some(&mut edit.bond),
                Field::Colour => Some(&mut edit.colour),
                _ => None,
            };
            if let Some(text) = text
                && (!arrows || plain_text || edit.cursors[i].editing())
            {
                let colour = edit.row == Field::Colour;
                let input = key;
                if let Some(changed) =
                    edit.cursors[i].handle(text, input, if colour { 7 } else { 65536 }, |c| {
                        plain_text
                            || (colour && (c.is_ascii_hexdigit() || c == '#'))
                            || (!colour && (c.is_ascii_digit() || ".-+eE".contains(c)))
                    })
                {
                    if changed && edit.row == Field::Expression {
                        edit.layer.selection_group = None;
                    }
                    if changed && edit.row == Field::Opacity {
                        edit.layer.inherit_material = false;
                    }
                    return None;
                }
                if matches!(key.code, KeyCode::Char(_))
                    && crate::shortcuts::plain(key)
                    && !plain_text
                {
                    return None;
                }
            }
            let direction = if key.code == KeyCode::Left { -1 } else { 1 };
            match key.code {
                KeyCode::Esc => self.edit = None,
                KeyCode::Up => edit.row = edit.row.cycle(-1),
                KeyCode::Tab if edit.row == Field::Expression => {
                    edit.cursors[0].complete(&mut edit.layer.expression, &self.values)
                }
                KeyCode::Down => edit.row = edit.row.cycle(1),
                KeyCode::Left | KeyCode::Right if edit.row == Field::Representation => {
                    let i = Representation::ALL
                        .iter()
                        .position(|s| *s == edit.layer.style)
                        .unwrap();
                    edit.layer.material_only = false;
                    edit.layer.style = Representation::ALL[(i as isize + direction)
                        .rem_euclid(Representation::ALL.len() as isize)
                        as usize];
                    if edit.layer.style == Representation::Surface {
                        if edit.colour == "element" {
                            edit.colour = "inherit".into();
                            edit.layer.element_colours = false;
                        }
                        edit.layer.material.opacity = 0.35;
                        edit.opacity = "0.35".into();
                    }
                }
                KeyCode::Left | KeyCode::Right if edit.row == Field::Material => {
                    let i = if edit.layer.inherit_material {
                        0
                    } else {
                        self.choices
                            .iter()
                            .position(|(_, m)| *m == edit.layer.material)
                            .map_or(0, |i| i + 1)
                    };
                    let next = crate::ui::cycle_selection(i, self.choices.len() + 1, direction);
                    edit.layer.inherit_material = next == 0;
                    if next > 0 {
                        edit.layer.material = self.choices[next - 1].1;
                        edit.opacity = edit.layer.material.opacity.to_string();
                    }
                }
                KeyCode::Left | KeyCode::Right if edit.row == Field::Opacity => {
                    edit.layer.inherit_material = false;
                    let value = edit.opacity.parse::<f64>().unwrap_or(1.0);
                    edit.opacity =
                        format!("{:.2}", (value + direction as f64 * 0.05).clamp(0.0, 1.0));
                }
                KeyCode::Left | KeyCode::Right
                    if matches!(edit.row, Field::Radius | Field::BondWidth) =>
                {
                    let (text, max) = if edit.row == Field::Radius {
                        (&mut edit.radius, 5.0)
                    } else {
                        (&mut edit.bond, 5.0)
                    };
                    let value = text.parse::<f64>().unwrap_or(1.0);
                    *text = format!("{:.2}", (value + direction as f64 * 0.1).clamp(0.1, max));
                }
                KeyCode::Left | KeyCode::Right if edit.row == Field::Colour => {
                    let current = COLOUR_MODES
                        .iter()
                        .position(|m| *m == edit.colour)
                        .unwrap_or(2);
                    if current == 2 {
                        edit.hex_colour = edit.colour.clone();
                    }
                    let next = crate::ui::cycle_selection(current, COLOUR_MODES.len(), direction);
                    edit.colour = if next == 2 {
                        edit.hex_colour.clone()
                    } else {
                        COLOUR_MODES[next].into()
                    };
                    edit.replace_colour = next == 2;
                }
                KeyCode::Enter if edit.row == Field::Colour => {
                    self.picker = Some(crate::colour_picker::Picker::new(
                        crate::appearance::parse_hex(&edit.colour).unwrap_or([255, 255, 255]),
                    ));
                }
                KeyCode::Enter => {
                    let result = (|| -> anyhow::Result<Layer> {
                        let mut layer = edit.layer.clone();
                        anyhow::ensure!(
                            !layer.expression.trim().is_empty(),
                            "Enter a selection expression"
                        );
                        anyhow::ensure!(
                            layer.name.len() <= 256 && layer.expression.len() <= 65536,
                            "Name or expression is too long"
                        );
                        layer.expression = layer.expression.trim().into();
                        if layer.name.trim().is_empty() {
                            layer.name = layer.expression.clone();
                        }
                        layer.material.opacity = edit.opacity.parse()?;
                        layer.material.validate()?;
                        layer.radius_scale = edit.radius.parse()?;
                        layer.bond_scale = Some(edit.bond.parse()?);
                        layer.validate_geometry()?;
                        let colour = edit.colour.trim();
                        layer.element_colours = colour == "element";
                        layer.colour_scheme = property(colour);
                        layer.colour = if colour.is_empty() || COLOUR_MODES.contains(&colour) {
                            None
                        } else {
                            let hex = colour.trim_start_matches('#');
                            anyhow::ensure!(
                                hex.len() == 6 && hex.bytes().all(|c| c.is_ascii_hexdigit()),
                                "Colour: inherit, element, or six hex digits"
                            );
                            Some(std::array::from_fn(|i| {
                                u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()
                            }))
                        };
                        Ok(layer)
                    })();
                    match result {
                        Ok(layer) => {
                            let mut state = self.state.clone();
                            if let Some(old) = state.items.iter_mut().find(|l| l.id == layer.id) {
                                *old = layer;
                            } else {
                                state.items.push(layer);
                            }
                            state.revision = state.revision.wrapping_add(1);
                            self.edit = None;
                            return Some(state);
                        }
                        Err(e) => self.error = e.to_string(),
                    }
                }
                KeyCode::Char('r') if crate::shortcuts::ctrl(key, 'r') => match edit.row {
                    Field::Name | Field::Expression => {}
                    Field::Representation => edit.layer.style = Representation::Sidechains,
                    Field::Material => {
                        edit.layer.material = Material::MATTE;
                        edit.opacity = "1".into();
                    }
                    Field::Opacity => edit.opacity = "1".into(),
                    Field::Radius => edit.radius = "1".into(),
                    Field::BondWidth => edit.bond = "1".into(),
                    Field::Colour => {
                        edit.colour = "element".into();
                        edit.replace_colour = false;
                    }
                },
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    match edit.row {
                        Field::Name => edit.layer.name.clear(),
                        Field::Expression => edit.layer.expression.clear(),
                        Field::Opacity => edit.opacity.clear(),
                        Field::Radius => edit.radius.clear(),
                        Field::BondWidth => edit.bond.clear(),
                        Field::Colour => {
                            edit.colour.clear();
                            edit.replace_colour = false;
                        }
                        _ => {}
                    }
                }
                KeyCode::Backspace => match edit.row {
                    Field::Expression => {
                        edit.layer.expression.pop();
                    }
                    Field::Name => {
                        edit.layer.name.pop();
                    }
                    Field::Opacity => {
                        edit.opacity.pop();
                    }
                    Field::Radius => {
                        edit.radius.pop();
                    }
                    Field::BondWidth => {
                        edit.bond.pop();
                    }
                    Field::Colour => {
                        edit.replace_colour = false;
                        edit.colour.pop();
                    }
                    _ => {}
                },
                KeyCode::Char(c)
                    if !c.is_control()
                        && !key.modifiers.intersects(
                            KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                        ) =>
                {
                    if edit.row == Field::Colour
                        && (edit.replace_colour
                            || (matches!(edit.colour.as_str(), "element" | "inherit")
                                && (c.is_ascii_hexdigit() || c == '#')))
                    {
                        edit.colour.clear();
                        edit.replace_colour = false;
                    }
                    let target = match edit.row {
                        Field::Name => Some(&mut edit.layer.name),
                        Field::Expression => Some(&mut edit.layer.expression),
                        Field::Opacity => Some(&mut edit.opacity),
                        Field::Radius => Some(&mut edit.radius),
                        Field::BondWidth => Some(&mut edit.bond),
                        Field::Colour => Some(&mut edit.colour),
                        _ => None,
                    };
                    if let Some(text) = target
                        && text.len() < if edit.row == Field::Colour { 7 } else { 65536 }
                    {
                        text.push(c);
                    }
                }
                _ => {}
            }
            return None;
        }
        let key = crate::shortcuts::list_key(key)?;
        match key.code {
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.state.items.len(),
            KeyCode::Esc => self.open = false,
            KeyCode::Up => {
                self.selected =
                    crate::ui::cycle_selection(self.selected, self.state.items.len() + 1, -1)
            }
            KeyCode::Down => {
                self.selected =
                    crate::ui::cycle_selection(self.selected, self.state.items.len() + 1, 1)
            }
            KeyCode::Char('n') => self.new_layer(String::new()),
            KeyCode::Char(' ') => {
                let mut state = self.state.clone();
                if self.selected == 0 {
                    state.base_visible = !state.base_visible;
                } else {
                    state.items[self.selected - 1].visible =
                        !state.items[self.selected - 1].visible;
                }
                state.revision = state.revision.wrapping_add(1);
                return Some(state);
            }
            KeyCode::Delete if self.selected > 0 => {
                let mut state = self.state.clone();
                state.items.remove(self.selected - 1);
                self.selected = self.selected.min(state.items.len());
                state.revision = state.revision.wrapping_add(1);
                return Some(state);
            }
            KeyCode::Char('d') if self.selected > 0 => {
                if self.state.items.len() < 16 {
                    let mut layer = self.state.items[self.selected - 1].clone();
                    layer.id = self.state.next_id();
                    layer.name = crate::ui::copy_name(&layer.name, |name| {
                        self.state.items.iter().any(|l| l.name == name)
                    });
                    self.edit = Some(Editor {
                        cursors: Default::default(),
                        colour: colour_text(&layer),
                        hex_colour: layer
                            .colour
                            .map(crate::appearance::hex)
                            .unwrap_or_else(|| "FFFFFF".into()),
                        replace_colour: false,
                        radius: layer.radius_scale.to_string(),
                        bond: layer.bond_scale.unwrap_or(1.0).to_string(),
                        opacity: layer.material.opacity.to_string(),
                        layer,
                        row: Field::Expression,
                    });
                } else {
                    self.error = "At most 16 layers; remove one first.".into();
                }
            }
            KeyCode::Enter if self.selected > 0 => {
                let layer = self.state.items[self.selected - 1].clone();
                self.edit = Some(Editor {
                    cursors: Default::default(),
                    colour: colour_text(&layer),
                    hex_colour: layer
                        .colour
                        .map(crate::appearance::hex)
                        .unwrap_or_else(|| "FFFFFF".into()),
                    replace_colour: false,
                    radius: layer.radius_scale.to_string(),
                    bond: layer.bond_scale.unwrap_or(1.0).to_string(),
                    opacity: layer.material.opacity.to_string(),
                    layer,
                    row: Field::Expression,
                });
            }
            _ => {}
        }
        None
    }
    pub fn mouse(&mut self, event: crossterm::event::MouseEvent, whole: Rect) {
        if let Some(picker) = &mut self.picker {
            picker.mouse(event, whole);
        }
    }
    pub fn render(&self, frame: &mut Frame) {
        if let Some(finder) = &self.finder {
            finder.render(frame);
            return;
        }
        if let Some(picker) = &self.picker {
            picker.render(frame);
            return;
        }
        let whole = frame.area();
        let width = whole.width.min(108);
        let height = whole.height.saturating_sub(2).min(39);
        if width < 35 || height < 18 {
            return;
        }
        let area = Rect::new(whole.right() - width, whole.y + 1, width, height);
        frame.render_widget(Clear, area);
        let mut lines = vec![
            Line::raw("Layers share the camera and depth buffer in viewing, H and V."),
            Line::raw("G loads species. Layer expressions style the atoms already loaded."),
            Line::raw(""),
        ];
        if let Some(edit) = &self.edit {
            let material = if edit.layer.inherit_material {
                "Inherit"
            } else {
                self.choices
                    .iter()
                    .find(|(_, m)| *m == edit.layer.material)
                    .map(|(n, _)| n.as_str())
                    .unwrap_or("Custom / opacity override")
            };
            let fields = [
                format!("Expression: {}", edit.layer.expression),
                format!("Name (optional): {}", edit.layer.name),
                format!(
                    "Representation: {}",
                    if edit.layer.material_only {
                        "Material assignment (base geometry)"
                    } else {
                        edit.layer.style.label()
                    }
                ),
                format!("Material preset: {material}"),
                format!(
                    "Opacity: {}",
                    if edit.layer.inherit_material {
                        "inherited"
                    } else {
                        &edit.opacity
                    }
                ),
                if COLOUR_MODES.contains(&edit.colour.as_str()) {
                    format!("Colour: {}", edit.colour)
                } else {
                    format!("Colour: hex #{}", edit.colour.trim_start_matches('#'))
                },
                format!(
                    "{}: {}",
                    if edit.layer.style.uses_spline() {
                        "Backbone size multiplier"
                    } else {
                        "Atom radius multiplier"
                    },
                    edit.radius
                ),
                format!("Bond width multiplier: {}", edit.bond),
            ];
            for (i, field) in fields.into_iter().enumerate() {
                if matches!(i, 2 | 3 | 5 | 6) {
                    lines.push(Line::raw(""));
                }
                let mut spans = vec![Span::raw(format!(
                    "{} {field}",
                    if i == edit.row as usize { ">" } else { " " }
                ))];
                if i == edit.row as usize {
                    let value = match i {
                        0 => Some(edit.layer.expression.as_str()),
                        1 => Some(edit.layer.name.as_str()),
                        4 => Some(edit.opacity.as_str()),
                        5 => Some(edit.colour.as_str()),
                        6 => Some(edit.radius.as_str()),
                        7 => Some(edit.bond.as_str()),
                        _ => None,
                    };
                    if let Some(value) = value
                        && let Some(start) = field.rfind(value)
                    {
                        spans = edit.cursors[i]
                            .line(
                                &format!("> {}", &field[..start]),
                                value,
                                "",
                                width.saturating_sub(2),
                            )
                            .spans;
                    }
                }
                if i == 5 && !COLOUR_MODES.contains(&edit.colour.as_str()) {
                    spans.push(Span::raw("  "));
                    if let Some([r, g, b]) = crate::appearance::parse_hex(&edit.colour) {
                        spans.push(Span::styled("  ", Style::default().bg(Color::Rgb(r, g, b))));
                    } else {
                        spans.push(Span::raw("[  ] (6 hex digits)"));
                    }
                }
                lines.push(Line::from(spans).style(Style::default().fg(
                    if i == edit.row as usize {
                        Color::Cyan
                    } else {
                        Color::White
                    },
                )));
            }
            lines.extend([
                Line::raw(""),
                Line::raw("Up/Down: field   Left/Right: change   Ctrl+U: clear"),
                Line::raw("Tab: complete expression   Enter: apply   Esc: cancel"),
                Line::raw(""),
                Line::raw("Colour: arrows choose element / inherit / hex; Enter: picker (RGB / map / names)."),
                Line::raw("Sizes affect atom/bond styles; 1 keeps the existing size."),
                Line::raw(completion::hint(&edit.layer.expression, &self.values)),
            ]);
            if height >= 27 {
                lines.push(Line::raw(""));
                for line in completion::REFERENCE {
                    lines.push(Line::raw(*line));
                }
            }
        } else {
            lines.push(Line::styled(
                format!(
                    "{} [{}] Base viewer representation (v changes it)",
                    if self.selected == 0 { ">" } else { " " },
                    if self.state.base_visible { "x" } else { " " }
                ),
                Style::default().fg(if self.selected == 0 {
                    Color::Cyan
                } else {
                    Color::White
                }),
            ));
            let rows = usize::from(height).saturating_sub(16).max(1);
            let start = self
                .selected
                .saturating_sub(1)
                .saturating_sub(rows.saturating_sub(1));
            for (i, layer) in self.state.items.iter().enumerate().skip(start).take(rows) {
                let count = self
                    .state
                    .masks
                    .iter()
                    .find(|m| m.id == layer.id)
                    .map_or(0, |m| m.indices.len());
                lines.push(Line::styled(
                    format!(
                        "{} [{}] {} | {} | {} | {count} atoms",
                        if self.selected == i + 1 { ">" } else { " " },
                        if layer.visible { "x" } else { " " },
                        layer.name,
                        if layer.material_only {
                            "Material assignment"
                        } else {
                            layer.style.label()
                        },
                        if layer.inherit_material {
                            "Inherit".into()
                        } else {
                            format!("{:.0}%", layer.material.opacity * 100.0)
                        }
                    ),
                    Style::default().fg(if self.selected == i + 1 {
                        Color::Cyan
                    } else {
                        Color::White
                    }),
                ));
            }
            lines.extend([
                Line::raw(""),
                Line::raw(crate::shortcuts::LIST_HINT),
                Line::raw("Esc: close. G → choose a group → L creates a layer from that group."),
                Line::raw(""),
                Line::raw(
                    "Example: base cartoon + protein surface (35%) + resid 42:45 sidechains.",
                ),
                Line::raw(
                    "Surfaces cost more during playback; pause and hide layers when unneeded.",
                ),
            ]);
            if !self.groups.is_empty() {
                lines.push(Line::raw(""));
                lines.push(Line::raw(format!(
                    "Available groups: {}",
                    self.groups
                        .iter()
                        .take(4)
                        .map(|g| g.label.clone())
                        .collect::<Vec<_>>()
                        .join("; ")
                )));
            }
        }
        lines.push(Line::styled(
            if self.loading {
                "Validating layer selection; view preserved...".into()
            } else {
                self.error.clone()
            },
            Style::default().fg(Color::Yellow),
        ));
        frame.render_widget(
            Paragraph::new(lines.clone())
                .scroll((
                    lines
                        .iter()
                        .position(|line| line.to_string().starts_with("> "))
                        .unwrap_or(0)
                        .saturating_sub(height.saturating_sub(6) as usize)
                        as u16,
                    0,
                ))
                .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title(" Representation layers "),
                ),
            area,
        );
    }
}
