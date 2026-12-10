//! Viewer-owned colours: no terminal palette or profile is changed.
use crate::{
    app::App,
    model::protein::{Ligand, LigandType},
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use std::collections::hash_map::RandomState;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::BuildHasher;
use std::sync::Arc;

/// Cosmetic randomness needs no new runtime dependency or cryptographic RNG.
pub fn random_color() -> [u8; 3] {
    let bytes = RandomState::new()
        .hash_one(std::time::SystemTime::now())
        .to_le_bytes();
    // Keep the colour vivid and clear of near-black/near-white extremes.
    let mut rgb = [bytes[0], bytes[1], bytes[2]].map(|v| 48 + v % 176);
    rgb[usize::from(bytes[3] % 3)] = 224;
    rgb
}

#[derive(Clone, Default, Debug, serde::Serialize, serde::Deserialize)]
pub struct EntityColors {
    #[serde(default)]
    pub elements: crate::elements::Palette,
    pub chains: Arc<BTreeMap<String, [u8; 3]>>,
    pub ligands: Arc<BTreeMap<String, [u8; 3]>>,
    pub ions: Arc<BTreeMap<String, [u8; 3]>>,
}
impl EntityColors {
    pub fn ligand(&self, ligand: &Ligand) -> Option<[u8; 3]> {
        if matches!(ligand.ligand_type, LigandType::Ion | LigandType::NearbyIon) {
            let element = ligand
                .atoms
                .first()
                .map(|a| a.element.trim())
                .unwrap_or(&ligand.name);
            self.ions
                .get(element)
                .or_else(|| self.ions.get("*"))
                .copied()
        } else {
            self.ligands.get(&ligand.name).copied()
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Background,
    Element(String),
    Chain(String),
    Ligand(String),
    Ion(String),
}
impl Target {
    fn label(&self) -> String {
        match self {
            Self::Element(s) => format!("Element {s}"),
            Self::Background => "Background".into(),
            Self::Chain(s) => format!("Chain {s}"),
            Self::Ligand(s) => format!("Ligand {s}"),
            Self::Ion(s) => format!("Ion {s}"),
        }
    }
}
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Appearance {
    pub background: Option<[u8; 3]>,
    pub entities: EntityColors,
    pub revision: u64,
}
impl Appearance {
    pub fn get(&self, target: &Target) -> Option<[u8; 3]> {
        match target {
            Target::Element(s) => self
                .entities
                .elements
                .get(&s.trim().to_ascii_uppercase())
                .copied(),
            Target::Background => self.background,
            Target::Chain(s) => self.entities.chains.get(s).copied(),
            Target::Ligand(s) => self.entities.ligands.get(s).copied(),
            Target::Ion(s) => self.entities.ions.get(s).copied(),
        }
    }
    pub fn set(&mut self, target: &Target, value: Option<[u8; 3]>) {
        if self.get(target) == value {
            return;
        }
        let map = match target {
            Target::Background => {
                self.background = value;
                self.revision = self.revision.wrapping_add(1);
                return;
            }
            Target::Element(_) => Arc::make_mut(&mut self.entities.elements),
            Target::Chain(_) => Arc::make_mut(&mut self.entities.chains),
            Target::Ligand(_) => Arc::make_mut(&mut self.entities.ligands),
            Target::Ion(_) => Arc::make_mut(&mut self.entities.ions),
        };
        let id = match target {
            Target::Chain(s) | Target::Ligand(s) | Target::Ion(s) | Target::Element(s) => s,
            _ => unreachable!(),
        };
        let id = if matches!(target, Target::Element(_)) {
            id.trim().to_ascii_uppercase()
        } else {
            id.clone()
        };
        if let Some(rgb) = value {
            map.insert(id, rgb);
        } else {
            map.remove(&id);
        }
        self.revision = self.revision.wrapping_add(1);
    }
}
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let text = text.strip_prefix('#').unwrap_or(text);
    if text.len() != 6 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some([
        u8::from_str_radix(&text[0..2], 16).ok()?,
        u8::from_str_radix(&text[2..4], 16).ok()?,
        u8::from_str_radix(&text[4..6], 16).ok()?,
    ])
}
pub fn hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}
pub fn resolved_color(app: &App, target: &Target) -> Option<[u8; 3]> {
    app.appearance.get(target).or_else(|| match target {
        Target::Element(s) => Some(crate::elements::default_rgb(s)),
        Target::Background => None,
        Target::Chain(id) => app
            .protein
            .chains
            .iter()
            .find(|c| &c.id == id)
            .and_then(|c| {
                c.residues.first().map(|r| {
                    crate::render::color::color_to_rgb(app.color_scheme.residue_color(r, c))
                })
            }),
        Target::Ligand(name) => app
            .protein
            .ligands
            .iter()
            .find(|l| &l.name == name)
            .map(|l| crate::render::color::color_to_rgb(app.color_scheme.ligand_color(l))),
        Target::Ion(element) => app
            .protein
            .ligands
            .iter()
            .find(|l| l.atoms.first().is_some_and(|a| a.element.trim() == element))
            .map(|l| crate::render::color::color_to_rgb(app.color_scheme.ligand_color(l))),
    })
}
struct Edit {
    original: Option<[u8; 3]>,
    picker: crate::colour_picker::Picker,
}
pub struct Menu {
    clipboard: Option<[u8; 3]>,
    targets: Vec<Target>,
    selected: usize,
    finder: Option<crate::fuzzy::Finder>,
    edit: Option<Edit>,
    maps: Option<crate::colours::Browser>,
    elements: Option<crate::elements::Menu>,
    pub open: bool,
    notice: String,
}
impl Menu {
    pub fn new(app: &App) -> Self {
        let mut targets = vec![Target::Background];
        targets.extend(
            app.protein
                .chains
                .iter()
                .map(|c| Target::Chain(c.id.clone())),
        );
        let mut ligands = BTreeSet::new();
        let mut ions = BTreeSet::new();
        for l in &app.protein.ligands {
            if matches!(l.ligand_type, LigandType::Ion | LigandType::NearbyIon) {
                ions.insert(
                    l.atoms
                        .first()
                        .map(|a| a.element.trim().to_owned())
                        .unwrap_or_else(|| l.name.clone()),
                );
            } else {
                ligands.insert(l.name.clone());
            }
        }
        targets.extend(ligands.into_iter().map(Target::Ligand));
        targets.extend(ions.into_iter().map(Target::Ion));
        Self {
            clipboard: None,
            targets,
            selected: 0,
            finder: None,
            edit: None,
            maps: None,
            elements: None,
            open: true,
            notice: String::new(),
        }
    }
    fn color(&self, app: &App, target: &Target) -> Option<[u8; 3]> {
        resolved_color(app, target)
    }
    pub fn text_entry(&self) -> bool {
        self.finder.is_some()
            || self.edit.is_some()
            || self.maps.is_some()
            || self.elements.is_some()
    }
    pub fn handle(&mut self, key: KeyEvent, app: &mut App) -> bool {
        if let Some(menu) = &mut self.elements {
            menu.handle(key, app);
            if !menu.open {
                self.elements = None;
            }
            return true;
        }
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice {
                    self.selected = i;
                }
                self.finder = None;
            }
            return true;
        }
        if self.edit.is_none() && self.maps.is_none() && crate::shortcuts::ctrl(key, 'f') {
            let labels = self
                .targets
                .iter()
                .map(Target::label)
                .chain([
                    "Element colours".into(),
                    "Colour scheme".into(),
                    "Colour map".into(),
                ])
                .collect();
            self.finder = Some(crate::fuzzy::Finder::new("colour targets", labels));
            return true;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return false;
        }
        if let Some(browser) = &mut self.maps {
            match browser.handle(key) {
                Some(crate::colours::Choice::Map(map)) => {
                    app.set_colormap(map);
                    self.maps = None;
                }
                Some(crate::colours::Choice::Cancel) => self.maps = None,
                _ => {}
            }
            return true;
        }
        if let Some(edit) = &mut self.edit {
            let action = edit.picker.handle(key);
            let target = &self.targets[self.selected];
            match action {
                Some(crate::colour_picker::Action::Cancel) => {
                    app.set_appearance_color(target, edit.original);
                    self.edit = None;
                }
                Some(crate::colour_picker::Action::Reset) => {
                    app.set_appearance_color(target, None);
                    self.edit = None;
                }
                Some(crate::colour_picker::Action::Apply(rgb)) => {
                    app.set_appearance_color(target, Some(rgb));
                    self.edit = None;
                }
                None => app.set_appearance_color(target, Some(edit.picker.rgb())),
            }
            return true;
        }
        if crate::shortcuts::ctrl(key, 's') {
            self.notice = match app.color_scheme.save_map_default() {
                Ok(()) => format!(
                    "Saved {} map as your default",
                    app.color_scheme.scheme_type.name()
                ),
                Err(error) => format!("Default unchanged: {error:#}"),
            };
            return true;
        }
        let Some(key) = crate::shortcuts::list_key(key) else {
            return true;
        };
        if self.selected >= self.targets.len() {
            match key.code {
                KeyCode::Esc => self.open = false,
                KeyCode::Home => self.selected = 0,
                KeyCode::End => self.selected = self.targets.len() + 2,
                KeyCode::Up => {
                    self.selected =
                        crate::ui::cycle_selection(self.selected, self.targets.len() + 3, -1)
                }
                KeyCode::Down => {
                    self.selected =
                        crate::ui::cycle_selection(self.selected, self.targets.len() + 3, 1)
                }
                KeyCode::Left | KeyCode::Right if self.selected == self.targets.len() + 1 => {
                    app.interface_requested = false;
                    if app.show_interface {
                        app.toggle_interface();
                    }
                    let count = if app.has_plddt { 13 } else { 12 };
                    for _ in 0..if key.code == KeyCode::Left {
                        count - 1
                    } else {
                        1
                    } {
                        app.cycle_color();
                    }
                }
                KeyCode::Char('r') if self.selected == self.targets.len() + 2 => {
                    app.set_colormap(None)
                }
                KeyCode::Enter | KeyCode::Right if self.selected == self.targets.len() => {
                    self.elements = Some(crate::elements::Menu::new());
                }
                KeyCode::Enter | KeyCode::Right if self.selected == self.targets.len() + 2 => {
                    self.maps = Some(crate::colours::Browser::new(
                        crate::colours::Kind::Maps,
                        app.color_scheme.colormap(),
                    ))
                }
                _ => {}
            }
            return true;
        }
        let target = &self.targets[self.selected];
        {
            match key.code {
                KeyCode::Home => self.selected = 0,
                KeyCode::End => self.selected = self.targets.len() + 2,
                KeyCode::Esc => self.open = false,
                KeyCode::Up => {
                    self.selected =
                        crate::ui::cycle_selection(self.selected, self.targets.len() + 3, -1)
                }
                KeyCode::Down => {
                    self.selected =
                        crate::ui::cycle_selection(self.selected, self.targets.len() + 3, 1)
                }
                KeyCode::Char('c') => {
                    self.clipboard = Some(
                        self.color(app, target)
                            .unwrap_or(crate::render::DEFAULT_BACKGROUND),
                    )
                }
                KeyCode::Char('v') => {
                    if let Some(colour) = self.clipboard {
                        app.set_appearance_color(target, Some(colour));
                    }
                }
                KeyCode::Enter | KeyCode::Right => {
                    let rgb = self
                        .color(app, target)
                        .unwrap_or(crate::render::DEFAULT_BACKGROUND);
                    self.edit = Some(Edit {
                        original: app.appearance.get(target),
                        picker: crate::colour_picker::Picker::new(rgb),
                    });
                }
                KeyCode::Char('r') => app.set_appearance_color(target, None),
                KeyCode::Char('R') => {
                    let current = self.color(app, target);
                    let mut color = random_color();
                    if current == Some(color) {
                        color[0] = if color[0] == 224 { 48 } else { 224 };
                    }
                    app.set_appearance_color(target, Some(color));
                }
                _ => {}
            }
        }
        true
    }
    pub fn mouse(&mut self, event: crossterm::event::MouseEvent, whole: Rect, app: &mut App) {
        if let Some(menu) = &mut self.elements {
            menu.mouse(event, whole, app);
        } else if let Some(browser) = &mut self.maps {
            match browser.mouse(event, whole) {
                Some(crate::colours::Choice::Map(map)) => {
                    app.set_colormap(map);
                    self.maps = None;
                }
                Some(crate::colours::Choice::Cancel) => self.maps = None,
                _ => {}
            }
        } else if let Some(edit) = &mut self.edit {
            edit.picker.mouse(event, whole);
            app.set_appearance_color(&self.targets[self.selected], Some(edit.picker.rgb()));
        }
    }
    pub fn render(&self, frame: &mut Frame, app: &App) {
        if let Some(menu) = &self.elements {
            menu.render(frame, app);
            return;
        }
        if let Some(finder) = &self.finder {
            finder.render(frame);
            return;
        }
        if let Some(edit) = &self.edit {
            edit.picker.render(frame);
            return;
        }
        if let Some(maps) = &self.maps {
            maps.render(frame);
            return;
        }
        let whole = frame.area();
        let width = 78.min(whole.width);
        let area = crate::ui::layout::content_panel(whole, width, self.targets.len() + 14);
        let height = area.height;
        if width < 10 || height < 5 {
            return;
        }
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(format!(" Colours - live preview {} ", self.notice))
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let rows = inner.height.saturating_sub(12) as usize;
        let start = self
            .selected
            .min(self.targets.len().saturating_sub(1))
            .saturating_sub(rows.saturating_sub(1));
        let mut lines = Vec::new();
        for (index, target) in self.targets.iter().enumerate().skip(start).take(rows) {
            let rgb = self.color(app, target);
            let color = rgb
                .map(|[r, g, b]| Color::Rgb(r, g, b))
                .unwrap_or(Color::Reset);
            lines.push(Line::from(vec![
                Span::styled(
                    format!(
                        "{} {:<28.28} ",
                        if index == self.selected { ">" } else { " " },
                        target.label()
                    ),
                    Style::default().add_modifier(if index == self.selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
                Span::styled("  ", Style::default().bg(color)),
                Span::raw(format!(
                    " {}",
                    rgb.map(hex).unwrap_or_else(|| "terminal".into())
                )),
            ]));
        }
        lines.push(Line::raw(""));
        for (row, label) in [
            "Element colours: edit periodic table (Enter/Right)".into(),
            format!("Colour scheme: {} (Left/Right)", app.color_scheme.label()),
            format!(
                "Colour map: {} (Enter/Right)",
                app.color_scheme
                    .colormap()
                    .map_or("Native colours", crate::colours::Map::name)
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let selected = self.selected == self.targets.len() + row;
            lines.push(Line::styled(
                format!("{} {label}", if selected { ">" } else { " " }),
                Style::default().fg(if selected { Color::Cyan } else { Color::White }),
            ));
        }
        lines.push(Line::raw(""));
        if let Some(map) = app.color_scheme.colormap() {
            let range = match app.color_scheme.scheme_type {
                crate::render::color::ColorSchemeType::Hydrophobicity => "-4.5 … +4.5",
                crate::render::color::ColorSchemeType::ResidueCharge => "-1 … +1 e",
                crate::render::color::ColorSchemeType::Electrostatic => "-10 … +10 kcal/(mol e)",
                crate::render::color::ColorSchemeType::ResidueType => "4 residue classes",
                _ => "scheme range",
            };
            lines.push(Line::raw(format!(
                "{}: {} · {range}",
                app.color_scheme.scheme_type.name(),
                map.name()
            )));
        } else {
            lines.push(Line::raw(match app.color_scheme.scheme_type {
            crate::render::color::ColorSchemeType::ResidueType => {
                "VMD ResType: basic blue · acidic red · polar green · nonpolar white; unknown grey."
            }
            crate::render::color::ColorSchemeType::Hydrophobicity => {
                "Kyte–Doolittle: Teal -4.5 · White 0 · Ochre +4.5 (hydrophobic)"
            }
            crate::render::color::ColorSchemeType::ResidueCharge => {
                "Formal side-chain charge: red -1 · white 0 · blue +1; His neutral unless HIP/HSP."
            }
            crate::render::color::ColorSchemeType::Electrostatic => {
                "Coulombic potential: red -10 · white 0 · blue +10 kcal/(mol e), dielectric 4r."
            }
            crate::render::color::ColorSchemeType::Nucleotide => "Nucleotide bases: A orange · T/U sky blue · G bluish green · C reddish purple; other molecules keep chain colours.",
            _ => "",
        }));
        }
        lines.push(Line::raw(
            "Maps retain the property; each property remembers its own choice.",
        ));
        lines.push(Line::raw(
            "Map choice changes this view; Ctrl+S explicitly saves a personal default.",
        ));
        lines.push(Line::raw(
            "Explicit entity / residue / layer colours keep their overrides.",
        ));
        lines.push(Line::raw(""));
        lines.push(Line::raw(
            "Up/Down: choose   Enter/Right: colour picker / maps",
        ));
        lines.push(Line::raw(
            "c/v: copy/paste   Ctrl+R: standard   Ctrl+S: save map default   Esc: close",
        ));
        frame.render_widget(Paragraph::new(lines), inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ion_fallback_colours_current_and_future_nearby_ions_only() {
        let mut colors = EntityColors::default();
        Arc::make_mut(&mut colors.ions).insert("*".into(), [255, 192, 203]);
        let mut ion = Ligand {
            name: "Na".into(),
            chain_id: "I".into(),
            seq_num: 1,
            atoms: Vec::new(),
            ligand_type: LigandType::NearbyIon,
            bonds: None,
        };
        assert_eq!(colors.ligand(&ion), Some([255, 192, 203]));
        Arc::make_mut(&mut colors.ions).insert("Na".into(), [1, 2, 3]);
        assert_eq!(colors.ligand(&ion), Some([1, 2, 3]));
        ion.ligand_type = LigandType::Ligand;
        assert_eq!(colors.ligand(&ion), None);
    }
    fn app() -> App {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        App::new(
            protein,
            crate::app::AppConfig {
                analysis_box: None,
                render_mode: crate::app::RenderMode::Braille,
                viz_mode: crate::app::VizMode::Backbone,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            100,
            35,
            ratatui_image::picker::Picker::halfblocks(),
            false,
        )
    }
    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }
    #[test]
    fn element_palette_menu_is_discoverable_and_cancellation_restores_preview() {
        let mut app = app();
        let mut menu = Menu::new(&app);
        menu.handle(key(KeyCode::End), &mut app);
        assert_eq!(menu.selected, menu.targets.len() + 2);
        menu.handle(key(KeyCode::Up), &mut app);
        menu.handle(key(KeyCode::Up), &mut app);
        menu.handle(key(KeyCode::Enter), &mut app);
        assert!(menu.elements.is_some());
        menu.handle(key(KeyCode::Enter), &mut app);
        menu.handle(key(KeyCode::Down), &mut app);
        menu.handle(key(KeyCode::Char('1')), &mut app);
        assert!(app.appearance.get(&Target::Element("H".into())).is_some());
        menu.handle(key(KeyCode::Esc), &mut app);
        assert!(app.appearance.get(&Target::Element("H".into())).is_none());
        menu.handle(key(KeyCode::Esc), &mut app);
        assert!(menu.elements.is_none());
        menu.handle(key(KeyCode::End), &mut app);
        menu.handle(key(KeyCode::Down), &mut app);
        assert_eq!(menu.selected, 0);
        menu.handle(key(KeyCode::Esc), &mut app);
        assert!(!menu.open);
    }
    #[test]
    fn element_keys_are_canonical_and_legacy_states_keep_defaults() {
        let mut colors = Appearance::default();
        colors.set(&Target::Element(" Zn ".into()), Some([1, 2, 3]));
        assert_eq!(colors.get(&Target::Element("ZN".into())), Some([1, 2, 3]));
        let old = r#"{"chains":{},"ligands":{},"ions":{}}"#;
        let restored: EntityColors = serde_json::from_str(old).unwrap();
        assert!(restored.elements.is_empty());
    }
    #[test]
    fn colour_choices_exit_interface_instead_of_changing_an_invisible_saved_choice() {
        let mut app = app();
        app.show_interface = true;
        app.color_scheme.scheme_type = crate::render::color::ColorSchemeType::Interface;
        app.saved_color_scheme_type = crate::render::color::ColorSchemeType::Chain;
        app.interface_requested = true;
        let mut menu = Menu::new(&app);
        menu.selected = menu.targets.len() + 1;
        menu.handle(key(KeyCode::Right), &mut app);
        assert!(!app.show_interface);
        assert!(!app.interface_requested);
        assert_eq!(
            app.color_scheme.scheme_type,
            crate::render::color::ColorSchemeType::BFactor
        );
    }

    #[test]
    fn scheme_arrows_reverse_exactly_including_vmd_with_and_without_plddt() {
        use crate::render::color::ColorSchemeType as C;
        for has_plddt in [false, true] {
            let mut app = app();
            app.has_plddt = has_plddt;
            app.color_scheme.set_scheme_type(C::Structure);
            let mut menu = Menu::new(&app);
            menu.selected = menu.targets.len() + 1;
            let mut seen = std::collections::BTreeSet::new();
            loop {
                let before = app.color_scheme.scheme_type;
                assert!(seen.insert(before));
                menu.handle(key(KeyCode::Left), &mut app);
                menu.handle(key(KeyCode::Right), &mut app);
                assert_eq!(app.color_scheme.scheme_type, before);
                menu.handle(key(KeyCode::Right), &mut app);
                if app.color_scheme.scheme_type == C::Structure {
                    break;
                }
            }
            assert!(seen.contains(&C::ResidueType));
            assert_eq!(seen.contains(&C::Plddt), has_plddt);
        }
    }

    #[test]
    fn mapped_schemes_preserve_tables_and_entity_overrides() {
        let mut app = app();
        let map = crate::colours::Map::find("viridis").unwrap();
        app.set_colormap(Some(map));
        assert_eq!(
            app.color_scheme.scheme_type,
            crate::render::color::ColorSchemeType::Structure
        );
        assert_eq!(app.color_scheme.colormap(), Some(map));
        app.cycle_chain_palette();
        assert!(app.color_scheme.colormap().is_none());
        let id = app.protein.chains[0].id.clone();
        app.set_appearance_color(&Target::Chain(id), Some([1, 2, 3]));
        for _ in 0..8 {
            app.cycle_color();
            assert_eq!(
                crate::render::color::color_to_rgb(
                    app.color_scheme
                        .residue_color(&app.protein.chains[0].residues[0], &app.protein.chains[0])
                ),
                [1, 2, 3]
            );
        }
    }

    #[test]
    fn random_colour_changes_only_the_selected_entity_and_updates_its_swatch() {
        let mut app = app();
        let mut menu = Menu::new(&app);
        menu.handle(key(KeyCode::Down), &mut app);
        menu.handle(key(KeyCode::Char('R')), &mut app);
        let target = &menu.targets[menu.selected];
        let first = app.appearance.get(target).unwrap();
        assert!(first.contains(&224));
        assert_eq!(app.appearance.background, None);
        menu.handle(key(KeyCode::Char('R')), &mut app);
        assert_ne!(
            app.appearance.get(&menu.targets[menu.selected]),
            Some(first)
        );
        menu.handle(
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
            &mut app,
        );
        assert_eq!(app.appearance.get(&menu.targets[menu.selected]), None);
    }
    #[test]
    fn hex_input_is_exact_and_rejects_incomplete_or_non_ascii_values() {
        assert_eq!(parse_hex("#00aF19"), Some([0, 175, 25]));
        for text in ["12345", "1234567", "GG0000", "😀0000", "00000 ", "", "#123"] {
            assert_eq!(parse_hex(text), None);
        }
    }
    #[test]
    fn colour_menu_previews_commits_and_cancels_without_touching_other_entities() {
        let mut app = app();
        let original = app
            .color_scheme
            .residue_color(&app.protein.chains[0].residues[0], &app.protein.chains[0]);
        let mut menu = Menu::new(&app);
        menu.handle(key(KeyCode::Enter), &mut app);
        menu.handle(key(KeyCode::Down), &mut app);
        for c in "102030".chars() {
            menu.handle(key(KeyCode::Char(c)), &mut app);
        }
        assert_eq!(app.appearance.background, Some([16, 32, 48]));
        menu.handle(key(KeyCode::Esc), &mut app);
        assert_eq!(app.appearance.background, None);
        menu.handle(key(KeyCode::Down), &mut app);
        menu.handle(key(KeyCode::Enter), &mut app);
        menu.handle(key(KeyCode::Down), &mut app);
        for c in "0123FF".chars() {
            menu.handle(key(KeyCode::Char(c)), &mut app);
        }
        menu.handle(key(KeyCode::Enter), &mut app);
        assert_eq!(app.appearance.background, None);
        for _ in 0..8 {
            app.cycle_color();
            assert_eq!(
                app.color_scheme
                    .residue_color(&app.protein.chains[0].residues[0], &app.protein.chains[0]),
                Color::Rgb(1, 35, 255)
            );
        }
        menu.handle(
            KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
            &mut app,
        );
        app.color_scheme.scheme_type = crate::render::color::ColorSchemeType::Structure;
        assert_eq!(
            app.color_scheme
                .residue_color(&app.protein.chains[0].residues[0], &app.protein.chains[0]),
            original
        );
    }
    #[test]
    fn colour_picker_renders_an_actual_coloured_swatch() {
        let mut app = app();
        app.set_appearance_color(&Target::Background, Some([18, 52, 86]));
        let menu = Menu::new(&app);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 35)).unwrap();
        terminal.draw(|frame| menu.render(frame, &app)).unwrap();
        assert!(
            terminal
                .backend()
                .buffer()
                .content
                .iter()
                .any(|c| c.bg == Color::Rgb(18, 52, 86))
        );
    }
}
