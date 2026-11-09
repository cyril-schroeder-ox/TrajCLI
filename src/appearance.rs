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
fn random_color() -> [u8; 3] {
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
            self.ions.get(element).copied()
        } else {
            self.ligands.get(&ligand.name).copied()
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Background,
    Chain(String),
    Ligand(String),
    Ion(String),
}
impl Target {
    fn label(&self) -> String {
        match self {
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
            Target::Chain(_) => Arc::make_mut(&mut self.entities.chains),
            Target::Ligand(_) => Arc::make_mut(&mut self.entities.ligands),
            Target::Ion(_) => Arc::make_mut(&mut self.entities.ions),
        };
        let id = match target {
            Target::Chain(s) | Target::Ligand(s) | Target::Ion(s) => s,
            _ => unreachable!(),
        };
        if let Some(rgb) = value {
            map.insert(id.clone(), rgb);
        } else {
            map.remove(id);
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
struct Edit {
    original: Option<[u8; 3]>,
    text: String,
    replace: bool,
}
pub struct Menu {
    clipboard: Option<[u8; 3]>,
    targets: Vec<Target>,
    selected: usize,
    edit: Option<Edit>,
    pub open: bool,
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
            edit: None,
            open: true,
        }
    }
    fn color(&self, app: &App, target: &Target) -> Option<[u8; 3]> {
        app.appearance.get(target).or_else(|| match target {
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
    pub fn handle(&mut self, key: KeyEvent, app: &mut App) -> bool {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            return false;
        }
        let key = if self.edit.is_some() {
            crate::shortcuts::form_key(key)
        } else {
            let Some(key) = crate::shortcuts::list_key(key) else {
                return true;
            };
            key
        };
        let target = &self.targets[self.selected];
        if let Some(edit) = &mut self.edit {
            match key.code {
                KeyCode::Esc => {
                    app.set_appearance_color(target, edit.original);
                    self.edit = None;
                }
                KeyCode::Enter => {
                    if parse_hex(&edit.text).is_some() {
                        self.edit = None;
                    }
                }
                KeyCode::Char('r') if crate::shortcuts::ctrl(key, 'r') => {
                    app.set_appearance_color(target, None);
                    self.edit = None;
                }
                KeyCode::Backspace => {
                    if edit.replace {
                        edit.text.clear();
                    } else {
                        edit.text.pop();
                    }
                    edit.replace = false;
                }
                KeyCode::Char('u') if crate::shortcuts::ctrl(key, 'u') => {
                    edit.text.clear();
                    edit.replace = false;
                }
                KeyCode::Char('#') => {
                    if edit.replace {
                        edit.text.clear();
                    }
                    edit.replace = false;
                }
                KeyCode::Char(c)
                    if c.is_ascii_hexdigit()
                        && !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    if edit.replace {
                        edit.text.clear();
                        edit.replace = false;
                    }
                    if edit.text.len() < 6 {
                        edit.text.push(c.to_ascii_uppercase());
                    }
                }
                _ => {}
            }
            if let Some(edit) = &self.edit
                && let Some(rgb) = parse_hex(&edit.text)
            {
                app.set_appearance_color(target, Some(rgb));
            }
        } else {
            match key.code {
                KeyCode::Home => self.selected = 0,
                KeyCode::End => self.selected = self.targets.len().saturating_sub(1),
                KeyCode::Esc => self.open = false,
                KeyCode::Up => {
                    self.selected =
                        crate::ui::cycle_selection(self.selected, self.targets.len(), -1)
                }
                KeyCode::Down => {
                    self.selected = crate::ui::cycle_selection(self.selected, self.targets.len(), 1)
                }
                KeyCode::Char('c') => {
                    self.clipboard = Some(self.color(app, target).unwrap_or([16, 24, 32]))
                }
                KeyCode::Char('v') => {
                    if let Some(colour) = self.clipboard {
                        app.set_appearance_color(target, Some(colour));
                    }
                }
                KeyCode::Enter => {
                    let text = hex(self.color(app, target).unwrap_or([16, 24, 32]))[1..].to_owned();
                    self.edit = Some(Edit {
                        original: app.appearance.get(target),
                        text,
                        replace: true,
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
    pub fn render(&self, frame: &mut Frame, app: &App) {
        let whole = frame.area();
        let width = 78.min(whole.width);
        let height = (self.targets.len() as u16 + 7).min(whole.height).min(24);
        let area = Rect::new(whole.right() - width, whole.y, width, height);
        if width < 10 || height < 5 {
            return;
        }
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Colours - live preview ")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let rows = inner.height.saturating_sub(4) as usize;
        let start = self.selected.saturating_sub(rows.saturating_sub(1));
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
        if let Some(edit) = &self.edit {
            lines.push(Line::raw(format!("Hex: #{}_", edit.text)));
            lines.push(Line::raw(
                "Enter: apply   Ctrl+U: clear   Ctrl+R: reset   Esc: undo",
            ));
        } else {
            lines.push(Line::raw("Up/Down: choose   Enter: edit hex"));
            lines.push(Line::raw(
                "c/v: copy/paste   Ctrl+R: reset   Shift+R: random   Esc: close",
            ));
        }
        lines.push(Line::raw("Preview uses the terminal's supported colours."));
        frame.render_widget(Paragraph::new(lines), inner);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        for c in "102030".chars() {
            menu.handle(key(KeyCode::Char(c)), &mut app);
        }
        assert_eq!(app.appearance.background, Some([16, 32, 48]));
        menu.handle(key(KeyCode::Esc), &mut app);
        assert_eq!(app.appearance.background, None);
        menu.handle(key(KeyCode::Down), &mut app);
        menu.handle(key(KeyCode::Enter), &mut app);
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
