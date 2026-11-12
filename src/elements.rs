//! Editable element palette shared by atomic renderers, layers and saved views.
use crate::{app::App, appearance::Target};
use anyhow::{Context, Result, ensure};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph},
};
use std::{collections::BTreeMap, io::Read, path::Path, sync::Arc};
pub type Palette = Arc<BTreeMap<String, [u8; 3]>>;
pub const ELEMENTS: &[(&str, &str)] = &[
    ("H", "Hydrogen"),
    ("He", "Helium"),
    ("Li", "Lithium"),
    ("Be", "Beryllium"),
    ("B", "Boron"),
    ("C", "Carbon"),
    ("N", "Nitrogen"),
    ("O", "Oxygen"),
    ("F", "Fluorine"),
    ("Ne", "Neon"),
    ("Na", "Sodium"),
    ("Mg", "Magnesium"),
    ("Al", "Aluminium"),
    ("Si", "Silicon"),
    ("P", "Phosphorus"),
    ("S", "Sulfur"),
    ("Cl", "Chlorine"),
    ("Ar", "Argon"),
    ("K", "Potassium"),
    ("Ca", "Calcium"),
    ("Sc", "Scandium"),
    ("Ti", "Titanium"),
    ("V", "Vanadium"),
    ("Cr", "Chromium"),
    ("Mn", "Manganese"),
    ("Fe", "Iron"),
    ("Co", "Cobalt"),
    ("Ni", "Nickel"),
    ("Cu", "Copper"),
    ("Zn", "Zinc"),
    ("Ga", "Gallium"),
    ("Ge", "Germanium"),
    ("As", "Arsenic"),
    ("Se", "Selenium"),
    ("Br", "Bromine"),
    ("Kr", "Krypton"),
    ("Rb", "Rubidium"),
    ("Sr", "Strontium"),
    ("Y", "Yttrium"),
    ("Zr", "Zirconium"),
    ("Nb", "Niobium"),
    ("Mo", "Molybdenum"),
    ("Tc", "Technetium"),
    ("Ru", "Ruthenium"),
    ("Rh", "Rhodium"),
    ("Pd", "Palladium"),
    ("Ag", "Silver"),
    ("Cd", "Cadmium"),
    ("In", "Indium"),
    ("Sn", "Tin"),
    ("Sb", "Antimony"),
    ("Te", "Tellurium"),
    ("I", "Iodine"),
    ("Xe", "Xenon"),
    ("Cs", "Caesium"),
    ("Ba", "Barium"),
    ("La", "Lanthanum"),
    ("Ce", "Cerium"),
    ("Pr", "Praseodymium"),
    ("Nd", "Neodymium"),
    ("Pm", "Promethium"),
    ("Sm", "Samarium"),
    ("Eu", "Europium"),
    ("Gd", "Gadolinium"),
    ("Tb", "Terbium"),
    ("Dy", "Dysprosium"),
    ("Ho", "Holmium"),
    ("Er", "Erbium"),
    ("Tm", "Thulium"),
    ("Yb", "Ytterbium"),
    ("Lu", "Lutetium"),
    ("Hf", "Hafnium"),
    ("Ta", "Tantalum"),
    ("W", "Tungsten"),
    ("Re", "Rhenium"),
    ("Os", "Osmium"),
    ("Ir", "Iridium"),
    ("Pt", "Platinum"),
    ("Au", "Gold"),
    ("Hg", "Mercury"),
    ("Tl", "Thallium"),
    ("Pb", "Lead"),
    ("Bi", "Bismuth"),
    ("Po", "Polonium"),
    ("At", "Astatine"),
    ("Rn", "Radon"),
    ("Fr", "Francium"),
    ("Ra", "Radium"),
    ("Ac", "Actinium"),
    ("Th", "Thorium"),
    ("Pa", "Protactinium"),
    ("U", "Uranium"),
    ("Np", "Neptunium"),
    ("Pu", "Plutonium"),
    ("Am", "Americium"),
    ("Cm", "Curium"),
    ("Bk", "Berkelium"),
    ("Cf", "Californium"),
    ("Es", "Einsteinium"),
    ("Fm", "Fermium"),
    ("Md", "Mendelevium"),
    ("No", "Nobelium"),
    ("Lr", "Lawrencium"),
    ("Rf", "Rutherfordium"),
    ("Db", "Dubnium"),
    ("Sg", "Seaborgium"),
    ("Bh", "Bohrium"),
    ("Hs", "Hassium"),
    ("Mt", "Meitnerium"),
    ("Ds", "Darmstadtium"),
    ("Rg", "Roentgenium"),
    ("Cn", "Copernicium"),
    ("Nh", "Nihonium"),
    ("Fl", "Flerovium"),
    ("Mc", "Moscovium"),
    ("Lv", "Livermorium"),
    ("Ts", "Tennessine"),
    ("Og", "Oganesson"),
];
fn canonical<T>(symbol: &str, apply: impl FnOnce(&str) -> T) -> T {
    let symbol = symbol.trim();
    let mut key = [0; 2];
    if !symbol.is_ascii() || !(1..=2).contains(&symbol.len()) {
        return apply("");
    }
    for (out, byte) in key.iter_mut().zip(symbol.bytes()) {
        *out = byte.to_ascii_uppercase();
    }
    apply(std::str::from_utf8(&key[..symbol.len()]).unwrap_or(""))
}
pub fn rgb(palette: &Palette, symbol: &str) -> [u8; 3] {
    canonical(symbol, |key| {
        palette
            .get(key)
            .copied()
            .unwrap_or_else(|| default_rgb(key))
    })
}
pub fn default_rgb(symbol: &str) -> [u8; 3] {
    canonical(symbol, |key| match key {
        "C" => [144, 144, 144],
        "N" => [48, 80, 248],
        "O" => [255, 13, 13],
        "S" => [255, 255, 48],
        "H" => [255, 255, 255],
        "P" => [255, 128, 0],
        "FE" => [224, 102, 51],
        "MG" => [0, 180, 0],
        "ZN" => [125, 128, 176],
        "CA" => [61, 255, 0],
        "MN" => [156, 122, 199],
        "CO" => [240, 144, 160],
        "CU" => [200, 128, 51],
        "NI" => [80, 208, 80],
        "CL" => [31, 240, 31],
        "BR" => [166, 41, 41],
        _ => [200, 200, 200],
    })
}
pub fn config_path() -> std::path::PathBuf {
    crate::materials::config_path().with_file_name("elements.json")
}
pub fn load(path: &Path) -> Result<Palette> {
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(e) => return Err(e).context("Read element colours"),
    };
    let mut bytes = Vec::new();
    file.take(65537)
        .read_to_end(&mut bytes)
        .context("Read element colours")?;
    ensure!(bytes.len() <= 65536, "Element palette exceeds 64 KiB");
    let palette: Palette = serde_json::from_slice(&bytes).context("Read element colours")?;
    validate(&palette)?;
    Ok(palette)
}
pub fn validate(palette: &Palette) -> Result<()> {
    ensure!(
        palette.keys().all(|s| ELEMENTS
            .iter()
            .any(|(symbol, _)| symbol.eq_ignore_ascii_case(s)
                && !s.bytes().any(|b| b.is_ascii_lowercase()))),
        "Unknown element or noncanonical symbol in palette"
    );
    Ok(())
}
pub fn save(palette: &Palette, path: &Path) -> Result<()> {
    validate(palette)?;
    let parent = path
        .parent()
        .context("Element palette has no parent directory")?;
    std::fs::create_dir_all(parent)?;
    let file = tempfile::NamedTempFile::new_in(parent)?;
    std::fs::write(file.path(), serde_json::to_vec_pretty(palette)?)?;
    file.as_file().sync_all()?;
    file.persist(path)
        .map_err(|e| e.error)
        .context("Save element colours")?;
    Ok(())
}
struct Edit {
    original: Option<[u8; 3]>,
    picker: crate::colour_picker::Picker,
}
pub struct Menu {
    selected: usize,
    finder: Option<crate::fuzzy::Finder>,
    edit: Option<Edit>,
    notice: String,
    pub open: bool,
}
impl Menu {
    pub fn new() -> Self {
        Self {
            selected: 0,
            finder: None,
            edit: None,
            notice: String::new(),
            open: true,
        }
    }
    fn target(&self) -> Target {
        Target::Element(ELEMENTS[self.selected].0.to_ascii_uppercase())
    }
    fn persist(&mut self, app: &App) {
        self.notice = match save(&app.appearance.entities.elements, &config_path()) {
            Ok(()) => "Element colours saved for future sessions.".into(),
            Err(e) => format!("Save failed: {e:#}. Ctrl+S to retry."),
        };
    }
    pub fn handle(&mut self, key: KeyEvent, app: &mut App) {
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice {
                    self.selected = i;
                }
                self.finder = None;
            }
            return;
        }
        let target = self.target();
        if let Some(edit) = &mut self.edit {
            match edit.picker.handle(key) {
                Some(crate::colour_picker::Action::Cancel) => {
                    app.set_appearance_color(&target, edit.original);
                    self.edit = None;
                }
                Some(crate::colour_picker::Action::Apply(rgb)) => {
                    app.set_appearance_color(&target, Some(rgb));
                    self.edit = None;
                    self.persist(app);
                }
                Some(crate::colour_picker::Action::Reset) => {
                    app.set_appearance_color(&target, None);
                    self.edit = None;
                    self.persist(app);
                }
                None => app.set_appearance_color(&target, Some(edit.picker.rgb())),
            }
            return;
        }
        if crate::shortcuts::ctrl(key, 'f') {
            self.finder = Some(crate::fuzzy::Finder::new(
                "elements",
                ELEMENTS
                    .iter()
                    .enumerate()
                    .map(|(i, (s, n))| format!("{s} {n} · atomic number {}", i + 1))
                    .collect(),
            ));
            return;
        }
        let Some(key) = crate::shortcuts::list_key(key) else {
            return;
        };
        match key.code {
            KeyCode::Esc => self.open = false,
            KeyCode::Up => {
                self.selected = crate::ui::cycle_selection(self.selected, ELEMENTS.len(), -1)
            }
            KeyCode::Down => {
                self.selected = crate::ui::cycle_selection(self.selected, ELEMENTS.len(), 1)
            }
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = ELEMENTS.len() - 1,
            KeyCode::Enter | KeyCode::Right => {
                self.edit = Some(Edit {
                    original: app.appearance.get(&target),
                    picker: crate::colour_picker::Picker::new(
                        app.appearance
                            .get(&target)
                            .unwrap_or_else(|| default_rgb(ELEMENTS[self.selected].0)),
                    ),
                })
            }
            KeyCode::Char('r') => {
                app.set_appearance_color(&target, None);
                self.persist(app);
            }
            KeyCode::Char('s') => self.persist(app),
            _ => {}
        }
    }
    pub fn mouse(&mut self, event: crossterm::event::MouseEvent, whole: Rect, app: &mut App) {
        let target = self.target();
        if let Some(edit) = &mut self.edit {
            edit.picker.mouse(event, whole);
            app.set_appearance_color(&target, Some(edit.picker.rgb()));
        }
    }
    pub fn render(&self, frame: &mut Frame, app: &App) {
        if let Some(finder) = &self.finder {
            finder.render(frame);
            return;
        }
        if let Some(edit) = &self.edit {
            edit.picker.render(frame);
            return;
        }
        let whole = frame.area();
        let width = whole.width.min(80);
        let area = crate::ui::layout::content_panel(whole, width, ELEMENTS.len() + 9);
        let height = area.height;
        if width < 12 || height < 8 {
            return;
        }
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Element colours ")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let rows = inner.height.saturating_sub(7) as usize;
        let start = self.selected.saturating_sub(rows.saturating_sub(1));
        let mut lines = vec![
            Line::raw("Applied wherever Element colours are selected."),
            Line::raw(""),
        ];
        for (i, (symbol, name)) in ELEMENTS.iter().enumerate().skip(start).take(rows) {
            let value = app
                .appearance
                .entities
                .elements
                .get(&symbol.to_ascii_uppercase())
                .copied();
            let rgb = value.unwrap_or_else(|| default_rgb(symbol));
            lines.push(Line::from(vec![
                Span::styled(
                    format!(
                        "{} {:>3} {:<2} {:<16} ",
                        if i == self.selected { ">" } else { " " },
                        i + 1,
                        symbol,
                        name
                    ),
                    Style::default().fg(if i == self.selected {
                        Color::Cyan
                    } else {
                        Color::White
                    }),
                ),
                Span::styled(
                    "  ",
                    Style::default().bg(Color::Rgb(rgb[0], rgb[1], rgb[2])),
                ),
                Span::raw(format!(
                    " {}  {}",
                    crate::appearance::hex(rgb),
                    if value.is_some() { "custom" } else { "default" }
                )),
            ]));
        }
        lines.extend([
            Line::raw(""),
            Line::raw("Enter/Right: colour picker   Ctrl+F: find name / symbol"),
            Line::raw("Ctrl+R: reset element   Ctrl+S: save   Esc: back"),
            Line::raw(""),
            Line::raw(&self.notice),
        ]);
        frame.render_widget(Paragraph::new(lines), inner);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_round_trip_is_bounded_and_protects_invalid_data() {
        assert_eq!(ELEMENTS.len(), 118);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("elements.json");
        let mut palette: Palette = Default::default();
        Arc::make_mut(&mut palette).insert("ZN".into(), [12, 34, 56]);
        save(&palette, &path).unwrap();
        assert_eq!(load(&path).unwrap()["ZN"], [12, 34, 56]);
        let old = std::fs::read(&path).unwrap();
        Arc::make_mut(&mut palette).insert("bad".into(), [1, 2, 3]);
        assert!(save(&palette, &path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), old);
        std::fs::write(&path, vec![b' '; 65537]).unwrap();
        assert!(load(&path).is_err());
    }
}
