//! Bounded screen-space atom anchors, tied to the exact displayed topology.
//! Picking never changes coordinates, charge data or the molecular colour map.
use crate::{app::App, trajectory::Trajectory, ui::viewport::TextViewportCache};
use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    Frame,
    layout::{Position, Rect},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Granularity {
    #[default]
    Chain,
    Residue,
    Sidechain,
    Atom,
}

impl Granularity {
    fn label(self) -> &'static str {
        match self {
            Self::Atom => "Atom",
            Self::Sidechain => "Side chain",
            Self::Residue => "Residue",
            Self::Chain => "Chain",
        }
    }
    fn step(self, direction: isize) -> Self {
        [Self::Chain, Self::Residue, Self::Sidechain, Self::Atom]
            [crate::ui::cycle_selection(self as usize, 4, direction)]
    }
}
#[derive(Clone, Copy)]
struct Anchor {
    atom: usize,
    distance: f64,
    depth: f64,
}
#[derive(Default)]
pub struct Controller {
    pub open: bool,
    selecting: bool,
    pub hover: bool,
    granularity: Granularity,
    row: usize,
    selected: Vec<usize>,
    source: std::path::PathBuf,
    key: Option<Stamp>,
    cells: Vec<Option<Anchor>>,
    hovered: Option<usize>,
    focused: Option<usize>,
    focus_indices: Vec<usize>,
    visible: Vec<bool>,
    pub notice: String,
}
pub struct Scene<'a> {
    pub app: &'a App,
    pub reader: Option<&'a Trajectory>,
    pub cache: &'a TextViewportCache,
    pub geometry: u64,
}
pub enum Action {
    Colour(String),
    Style(String),
    Group(String),
}
impl Controller {
    pub fn source(&mut self, path: &std::path::Path) {
        if self.source != path {
            self.selected.clear();
            self.focused = None;
            self.focus_indices.clear();
            self.hovered = None;
            self.key = None;
            self.source = path.to_owned();
        }
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.selecting = self.open;
        if !self.open {
            self.hovered = None;
            self.cells.clear();
            if !self.hover {
                self.cells = Vec::new();
                self.visible = Vec::new();
            }
            self.key = None;
        }
    }
    pub fn membership_changed(&mut self) {
        self.focused = None;
        self.focus_indices.clear();
        self.hovered = None;
        self.key = None;
        self.cells.clear();
    }
    pub fn cycle_mode(&mut self) {
        self.focused = None;
        self.focus_indices.clear();
        if self.selecting {
            self.granularity = self.granularity.step(1);
        }
        self.selecting = true;
        self.hovered = None;
    }
    pub fn toggle_lock(&mut self) {
        self.open = false;
        self.selecting = !self.selecting;
        self.focused = None;
        self.focus_indices.clear();
        self.hovered = None;
        self.notice.clear();
        self.key = None;
        if !self.selecting && !self.hover && self.selected.is_empty() {
            self.cells = Vec::new();
            self.visible = Vec::new();
        }
    }
    pub fn status(&self, key: &str, lock_key: &str) -> String {
        format!(
            "{}: {} · {key}:{}{}{} · {} picked",
            if self.selecting { "Select" } else { "Pick" },
            self.granularity.label(),
            if self.selecting { "next" } else { "select" },
            if !self.selected.is_empty() {
                " · Esc:clear"
            } else if self.selecting {
                " · Esc:rotate"
            } else {
                ""
            },
            if self.selecting {
                format!(" · {lock_key}:keep")
            } else if !self.selected.is_empty() {
                format!(" · {lock_key}:edit")
            } else {
                String::new()
            },
            self.selected.len()
        )
    }
    /// Keyboard focus is distinct from the accumulated selection. Moving never
    /// discards mouse picks; Enter toggles the entire focused entity.
    pub fn navigate_key(&mut self, key: KeyEvent, app: &App, reader: Option<&Trajectory>) -> bool {
        if !self.selecting
            || self.open
            || key.modifiers.intersects(
                crossterm::event::KeyModifiers::CONTROL | crossterm::event::KeyModifiers::ALT,
            )
            || !matches!(key.code, KeyCode::Tab | KeyCode::BackTab | KeyCode::Enter)
        {
            return false;
        }
        let Some(reader) = reader else {
            self.notice = "Loading topology identities; try again shortly".into();
            return true;
        };
        let result = (|| -> anyhow::Result<()> {
            reader.validate_export_model(&app.protein)?;
            if key.code == KeyCode::Enter {
                let flat = self
                    .focused
                    .ok_or_else(|| anyhow::anyhow!("Tab / Shift+Tab: choose an entity first"))?;
                self.select(flat, app, reader)?;
            } else if let Some(flat) = neighbour(
                &reader.topology,
                &reader.mapping,
                self.focused.or(self.hovered),
                self.granularity,
                key.code != KeyCode::BackTab,
            ) {
                self.focused = Some(flat);
                self.focus_indices =
                    entity_indices(&reader.topology, &reader.mapping, flat, self.granularity)?;
                self.focus_indices.sort_unstable();
            }
            Ok(())
        })();
        self.notice = result.err().map(|e| e.to_string()).unwrap_or_default();
        true
    }
    fn panel(whole: Rect) -> Rect {
        crate::ui::layout::right_panel(whole, 53, 17)
    }
    fn expression(&self) -> anyhow::Result<String> {
        anyhow::ensure!(!self.selected.is_empty(), "Pick one or more entities first");
        let mut expression = String::from("index");
        let mut at = 0;
        while at < self.selected.len() {
            let first = self.selected[at];
            let mut last = first;
            at += 1;
            while at < self.selected.len() && self.selected[at] == last + 1 {
                last = self.selected[at];
                at += 1;
            }
            expression.push_str(&if first == last {
                format!(" {first}")
            } else {
                format!(" {first}:{last}")
            });
            anyhow::ensure!(
                expression.len() <= 65_536,
                "Selection exceeds the expression limit; use fewer disconnected picks"
            );
        }
        Ok(expression)
    }
    fn activate(&mut self) -> Option<Action> {
        if self.row == 5 {
            self.clear_picks();
            return None;
        }
        if self.row == 6 {
            self.toggle();
            return None;
        }
        if self.row < 2 {
            self.change(1);
            return None;
        }
        match self.expression() {
            Ok(expression) => {
                self.open = false;
                self.selecting = false;
                Some(match self.row {
                    2 => Action::Colour(expression),
                    3 => Action::Style(expression),
                    _ => Action::Group(expression),
                })
            }
            Err(e) => {
                self.notice = e.to_string();
                None
            }
        }
    }
    fn clear_picks(&mut self) {
        self.selected.clear();
        self.focused = None;
        self.focus_indices.clear();
        self.hovered = None;
        self.notice.clear();
    }
    fn change(&mut self, direction: isize) {
        match self.row {
            0 => {
                self.focused = None;
                self.focus_indices.clear();
                self.granularity = self.granularity.step(direction);
                self.hovered = None;
            }
            1 => {
                self.hover = !self.hover;
                if !self.hover {
                    self.hovered = None;
                }
            }
            _ => {}
        }
    }
    pub fn key(&mut self, key: KeyEvent) -> (bool, Option<Action>) {
        if !self.open
            && (self.selecting || !self.selected.is_empty() || self.focused.is_some())
            && key.code == KeyCode::Esc
            && crate::shortcuts::plain(key)
        {
            self.clear_picks();
            self.selecting = false;
            return (true, None);
        }
        if !self.open || !crate::shortcuts::plain(key) {
            return (false, None);
        }
        match key.code {
            KeyCode::Esc => self.toggle(),
            KeyCode::Home => self.row = 0,
            KeyCode::End => self.row = 6,
            KeyCode::Up => self.row = crate::ui::cycle_selection(self.row, 7, -1),
            KeyCode::Down => self.row = crate::ui::cycle_selection(self.row, 7, 1),
            KeyCode::Left => self.change(-1),
            KeyCode::Right if (2..=4).contains(&self.row) => return (true, self.activate()),
            KeyCode::Right | KeyCode::Char(' ') => self.change(1),
            KeyCode::Enter => return (true, self.activate()),
            _ => return (false, None),
        }
        (true, None)
    }
    pub fn mouse(
        &mut self,
        mouse: MouseEvent,
        whole: Rect,
        area: Rect,
        scene: Scene<'_>,
    ) -> (bool, Option<Action>) {
        let Scene {
            app,
            reader,
            cache,
            geometry,
        } = scene;
        if !self.selecting && (!self.hover || mouse.kind != MouseEventKind::Moved) {
            return (false, None);
        }
        let point = Position::new(mouse.column, mouse.row);
        let panel = Self::panel(whole);
        if self.open && panel.contains(point) {
            if mouse.kind == MouseEventKind::Down(MouseButton::Left)
                && mouse.row >= panel.y + 2
                && mouse.row < panel.y + 9
            {
                self.row = usize::from(mouse.row - panel.y - 2);
                return (true, self.activate());
            }
            self.hovered = None;
            return (true, None);
        }
        let click = self.selecting && mouse.kind == MouseEventKind::Down(MouseButton::Left);
        if !area.contains(point) || (!click && (!self.hover || mouse.kind != MouseEventKind::Moved))
        {
            if mouse.kind == MouseEventKind::Moved {
                self.hovered = None;
            }
            return (
                matches!(
                    mouse.kind,
                    MouseEventKind::Drag(MouseButton::Left) | MouseEventKind::Up(MouseButton::Left)
                ),
                None,
            );
        }
        self.update(app, area, cache, geometry);
        self.hovered = self
            .cells
            .get(
                usize::from(mouse.row - area.y) * usize::from(area.width)
                    + usize::from(mouse.column - area.x),
            )
            .and_then(|v| v.map(|a| a.atom));
        if self.hovered.is_none() && self.key.is_some() {
            let col = mouse.column - area.x;
            let row = mouse.row - area.y;
            if let Some(sample) = cache.pick_point(area, col, row) {
                let (fw, fh) = app.picker.font_size();
                let graphics = app.render_mode == crate::app::RenderMode::FullHD
                    && app.picker.protocol_type()
                        != ratatui_image::picker::ProtocolType::Halfblocks
                    && fw > 0
                    && fh > 0;
                let scale = if graphics {
                    [f64::from(fw), f64::from(fh)]
                } else {
                    [2., 4.]
                };
                let projected = crate::render::camera::Projected {
                    x: sample[0] * scale[0],
                    y: sample[1] * scale[1],
                    z: sample[2],
                };
                if let Some(world) = app.camera.projection_cache().unproject(projected) {
                    self.hovered = app
                        .render_options
                        .periodic_images
                        .offsets()
                        .flat_map(|offset| {
                            atoms(app)
                                .enumerate()
                                .filter(|(i, a)| {
                                    self.visible.get(*i) == Some(&true)
                                        && (app.render_options.hydrogens || a.element != "H")
                                })
                                .map(move |(i, a)| {
                                    (
                                        i,
                                        (a.x + offset[0] - world[0]).powi(2)
                                            + (a.y + offset[1] - world[1]).powi(2)
                                            + (a.z + offset[2] - world[2]).powi(2),
                                    )
                                })
                        })
                        .filter(|(_, d)| d.is_finite())
                        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
                        .map(|(i, _)| i);
                    if let Some(atom) = self.hovered {
                        self.cells[usize::from(row) * usize::from(area.width) + usize::from(col)] =
                            Some(Anchor {
                                atom,
                                distance: 0.,
                                depth: sample[2],
                            });
                    }
                }
            }
        }
        if click {
            self.focused = None;
            self.focus_indices.clear();
            if let Some(atom) = self.hovered {
                self.notice = match reader {
                    Some(reader) => match self.select(atom, app, reader) {
                        Ok(()) => String::new(),
                        Err(e) => e.to_string(),
                    },
                    None => "Loading topology identities; try this pick again shortly".into(),
                };
            } else {
                self.notice = "No visible atom anchor here; try closer to the molecule".into();
            }
        }
        (true, None)
    }
    fn select(&mut self, flat: usize, app: &App, reader: &Trajectory) -> anyhow::Result<()> {
        reader.validate_export_model(&app.protein)?;
        let mut picked = entity_indices(&reader.topology, &reader.mapping, flat, self.granularity)?;
        picked.sort_unstable();
        picked.dedup();
        let remove = if picked.len() < self.selected.len() / 64 {
            picked
                .iter()
                .all(|i| self.selected.binary_search(i).is_ok())
        } else {
            let mut i = 0;
            picked.iter().all(|v| {
                while i < self.selected.len() && self.selected[i] < *v {
                    i += 1;
                }
                i < self.selected.len() && self.selected[i] == *v
            })
        };
        self.selected = merge_picks(&self.selected, &picked, remove);
        Ok(())
    }
    fn update(&mut self, app: &App, area: Rect, cache: &TextViewportCache, geometry: u64) {
        let key = paint_key(app, area, geometry);
        if cache.pick_key != Some(key) {
            self.cells.clear();
            self.key = None;
            return;
        }
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.cells.clear();
        self.hovered = None;
        let count = usize::from(area.width) * usize::from(area.height);
        if count > 1_000_000 || area.is_empty() {
            self.key = None;
            return;
        }
        self.cells.resize(count, None);
        let (fw, fh) = app.picker.font_size();
        let graphics = app.render_mode == crate::app::RenderMode::FullHD
            && app.picker.protocol_type() != ratatui_image::picker::ProtocolType::Halfblocks
            && fw > 0
            && fh > 0;
        let scale = if graphics {
            [f64::from(fw), f64::from(fh)]
        } else {
            [2., 4.]
        };
        let projection = app.camera.projection_cache();
        let polymer_atoms: usize = app
            .protein
            .chains
            .iter()
            .flat_map(|c| &c.residues)
            .map(|r| r.atoms.len())
            .sum();
        let polymer_opacity = if app.viz_mode == crate::app::VizMode::Surface {
            app.render_options.materials.surface.opacity
        } else {
            app.render_options.materials.protein.opacity
        };
        let mut visible =
            vec![app.layers.base_visible && polymer_opacity > 0.; reader_atom_count(app)];
        let mut offset = polymer_atoms;
        for ligand in app
            .protein
            .ligands
            .iter()
            .filter(|l| l.ligand_type != crate::model::protein::LigandType::NearbyIon)
        {
            let opacity = if ligand.ligand_type == crate::model::protein::LigandType::Ion {
                app.render_options.materials.ions.opacity
            } else {
                app.render_options.materials.ligands.opacity
            };
            visible[offset..offset + ligand.atoms.len()]
                .fill(app.layers.base_visible && app.show_ligands && opacity > 0.);
            offset += ligand.atoms.len();
        }
        let mut inherit_blocked = vec![false; visible.len()];
        for layer in app
            .layers
            .items
            .iter()
            .filter(|l| l.material_only && l.visible)
        {
            if let Some(mask) = app.layers.masks.iter().find(|m| m.id == layer.id) {
                for &i in &mask.indices {
                    if i < visible.len() {
                        inherit_blocked[i] = layer.material.opacity <= 0.;
                        visible[i] = app.layers.base_visible
                            && (i < polymer_atoms || app.show_ligands)
                            && !inherit_blocked[i];
                    }
                }
            }
        }
        for layer in &app.layers.items {
            if layer.visible
                && !layer.material_only
                && layer
                    .representations()
                    .any(|r| r.inherit_material || r.material.opacity > 0.)
                && let Some(mask) = app.layers.masks.iter().find(|m| m.id == layer.id)
            {
                for &i in &mask.indices {
                    if let Some(v) = visible.get_mut(i) {
                        *v |= layer.representations().any(|r| {
                            if r.inherit_material {
                                !inherit_blocked[i]
                            } else {
                                r.material.opacity > 0.
                            }
                        });
                    }
                }
            }
        }
        let depths: Vec<_> = (0..area.height)
            .flat_map(|row| (0..area.width).map(move |col| cache.pick_depth(area, col, row)))
            .collect();
        self.visible = visible;
        for offset in app.render_options.periodic_images.offsets() {
            for (flat, atom) in atoms(app).enumerate() {
                if !self.visible[flat] || (!app.render_options.hydrogens && atom.element == "H") {
                    continue;
                }
                let p =
                    projection.project(atom.x + offset[0], atom.y + offset[1], atom.z + offset[2]);
                if !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite() {
                    continue;
                }
                let x = f64::from(area.width) * 0.5 + p.x / scale[0];
                let y = f64::from(area.height) * 0.5 - p.y / scale[1];
                for row in (y.floor() as i32 - 1)..=(y.floor() as i32 + 1) {
                    for col in (x.floor() as i32 - 1)..=(x.floor() as i32 + 1) {
                        if col < 0
                            || row < 0
                            || col >= i32::from(area.width)
                            || row >= i32::from(area.height)
                        {
                            continue;
                        }
                        let distance = (x - (col as f64 + 0.5)).powi(2)
                            + ((y - (row as f64 + 0.5)) * 2.).powi(2);
                        if distance > 3. {
                            continue;
                        }
                        let Some(depth) =
                            depths[row as usize * usize::from(area.width) + col as usize]
                        else {
                            continue;
                        };
                        // Atom centres lie behind the rendered sphere/tube surface.
                        if p.z > f64::from(depth) + 3.5 {
                            continue;
                        }
                        let slot =
                            &mut self.cells[row as usize * usize::from(area.width) + col as usize];
                        if slot.is_none_or(|old| {
                            distance + 0.02 * p.z < old.distance + 0.02 * old.depth
                        }) {
                            *slot = Some(Anchor {
                                atom: flat,
                                distance,
                                depth: p.z,
                            });
                        }
                    }
                }
            }
        }
    }
    pub fn render(
        &mut self,
        frame: &mut Frame,
        app: &App,
        reader: Option<&Trajectory>,
        viewport: Rect,
        geometry: u64,
        cache: &TextViewportCache,
    ) {
        if self.selecting || !self.selected.is_empty() {
            self.update(app, viewport, cache, geometry);
        }
        if (self.selecting || !self.selected.is_empty())
            && self.key == Some(paint_key(app, viewport, geometry))
            && let Some(reader) = reader
        {
            let panel = Self::panel(frame.area());
            let (fw, fh) = app.picker.font_size();
            let scale = if app.render_mode == crate::app::RenderMode::FullHD
                && app.picker.protocol_type() != ratatui_image::picker::ProtocolType::Halfblocks
                && fw > 0
                && fh > 0
            {
                [f64::from(fw), f64::from(fh)]
            } else {
                [2., 4.]
            };
            let projection = app.camera.projection_cache();
            // Hollow rings locate selected atoms even behind a molecular surface.
            // Filled dots below identify frontmost, depth-tested anchors. This
            // overlay never makes hidden atoms eligible for mouse picking.
            for offset in app.render_options.periodic_images.offsets() {
                for (flat, atom) in atoms(app).enumerate() {
                    let Some(&wire) = reader.mapping.get(flat) else {
                        continue;
                    };
                    let original = reader.topology.atoms[wire].index;
                    let selected = self.selected.binary_search(&original).is_ok();
                    let focus =
                        self.selecting && self.focus_indices.binary_search(&original).is_ok();
                    if (!selected && !focus)
                        || self.visible.get(flat) != Some(&true)
                        || (!app.render_options.hydrogens
                            && matches!(atom.element.as_str(), "H" | "D" | "T"))
                    {
                        continue;
                    }
                    let p = projection.project(
                        atom.x + offset[0],
                        atom.y + offset[1],
                        atom.z + offset[2],
                    );
                    let x = f64::from(viewport.width) * 0.5 + p.x / scale[0];
                    let y = f64::from(viewport.height) * 0.5 - p.y / scale[1];
                    if !x.is_finite()
                        || !y.is_finite()
                        || x < 0.
                        || y < 0.
                        || x >= f64::from(viewport.width)
                        || y >= f64::from(viewport.height)
                    {
                        continue;
                    }
                    let point = Position::new(viewport.x + x as u16, viewport.y + y as u16);
                    if !self.open || !panel.contains(point) {
                        frame.render_widget(
                            Paragraph::new(if selected { "○" } else { "◇" }).style(
                                Style::default()
                                    .fg(if selected { Color::Yellow } else { Color::Cyan })
                                    .bg(Color::Black),
                            ),
                            Rect::new(point.x, point.y, 1, 1),
                        );
                    }
                }
            }
            for (i, cell) in self.cells.iter().enumerate() {
                if let Some(cell) = cell
                    && let Some(&wire) = reader.mapping.get(cell.atom)
                    && (self
                        .selected
                        .binary_search(&reader.topology.atoms[wire].index)
                        .is_ok()
                        || (self.selecting
                            && self
                                .focus_indices
                                .binary_search(&reader.topology.atoms[wire].index)
                                .is_ok()))
                {
                    let x = viewport.x + (i % usize::from(viewport.width)) as u16;
                    let y = viewport.y + (i / usize::from(viewport.width)) as u16;
                    if !self.open || !panel.contains(Position::new(x, y)) {
                        frame.render_widget(
                            Paragraph::new(
                                if self
                                    .selected
                                    .binary_search(&reader.topology.atoms[wire].index)
                                    .is_ok()
                                {
                                    "●"
                                } else {
                                    "◇"
                                },
                            )
                            .style(
                                Style::default()
                                    .fg(
                                        if self
                                            .selected
                                            .binary_search(&reader.topology.atoms[wire].index)
                                            .is_ok()
                                        {
                                            Color::Yellow
                                        } else {
                                            Color::Cyan
                                        },
                                    )
                                    .bg(Color::Black),
                            ),
                            Rect::new(x, y, 1, 1),
                        );
                    }
                }
            }
        }
        if self.key != Some(paint_key(app, viewport, geometry)) {
            self.render_panel(frame);
            return;
        }
        self.render_panel(frame);
        self.render_identity(frame, app);
    }
    fn render_panel(&self, frame: &mut Frame) {
        if !self.open {
            return;
        }
        let area = Self::panel(frame.area());
        frame.render_widget(Clear, area);
        let lines = vec![
            Line::raw(""),
            Line::raw(format!(
                "{} Granularity: {}",
                self.mark(0),
                self.granularity.label()
            )),
            Line::raw(format!(
                "{} Hover identity: {}",
                self.mark(1),
                if self.hover { "on" } else { "off" }
            )),
            Line::raw(format!("{} Colour picked entities…", self.mark(2))),
            Line::raw(format!(
                "{} Representation of picked entities…",
                self.mark(3)
            )),
            Line::raw(format!("{} Save picks as a custom group…", self.mark(4))),
            Line::raw(format!("{} Clear picks", self.mark(5))),
            Line::raw(format!(
                "{} Keep picks and return to rotation",
                self.mark(6)
            )),
            Line::raw(format!("Picked: {} atoms", self.selected.len())),
            Line::raw("Click: select / deselect entity"),
            Line::raw("Up/Down: option · Left/Right: choice"),
            Line::raw("Enter/click: choose · Right: open editor · Esc: close panel"),
            Line::raw("Esc in the main view: clear all picks, rotate"),
            Line::raw("Surface hits use the nearest visible atom"),
            Line::raw(self.notice.clone()),
        ];
        frame.render_widget(
            Paragraph::new(lines)
                .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)))
                .block(
                    Block::default()
                        .borders(Borders::ALL)
                        .title(" Mouse selection "),
                ),
            area,
        );
    }
    fn render_identity(&self, frame: &mut Frame, app: &App) {
        if let Some(atom) = self.focused.filter(|_| self.selecting).or(self.hovered) {
            let text = format!(
                "{} · {} picked{}{}",
                identity(app, atom, self.granularity),
                self.selected.len(),
                if self.selecting && !self.open {
                    " · Tab/Shift+Tab:move Enter:pick"
                } else {
                    ""
                },
                if self.notice.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", self.notice)
                }
            );
            let whole = frame.area();
            let w = Line::raw(text.as_str())
                .width()
                .saturating_add(2)
                .min(usize::from(whole.width)) as u16;
            let label = Rect::new(whole.right() - w, whole.bottom().saturating_sub(2), w, 1);
            frame.render_widget(Clear, label);
            frame.render_widget(
                Paragraph::new(text).style(Style::default().fg(Color::White).bg(Color::Black)),
                label,
            );
        }
    }
    fn mark(&self, row: usize) -> &'static str {
        if row == self.row { ">" } else { " " }
    }
}
fn neighbour(
    topology: &crate::trajectory::Topology,
    mapping: &[usize],
    current: Option<usize>,
    granularity: Granularity,
    forward: bool,
) -> Option<usize> {
    let atom = |i: usize| &topology.atoms[mapping[i]];
    let same = |i: usize, j: usize| match granularity {
        Granularity::Chain => atom(i).chain == atom(j).chain,
        Granularity::Residue | Granularity::Sidechain => atom(i).residue == atom(j).residue,
        Granularity::Atom => i == j,
    };
    let eligible = |i: usize| {
        (i == 0 || !same(i, i - 1))
            && current
                .is_none_or(|c| granularity == Granularity::Chain || atom(i).chain == atom(c).chain)
    };
    if forward {
        (0..mapping.len())
            .filter(|&i| eligible(i))
            .find(|&i| current.is_none_or(|c| i > c && !same(i, c)))
            .or_else(|| (0..mapping.len()).find(|&i| eligible(i)))
    } else {
        (0..mapping.len())
            .rev()
            .filter(|&i| eligible(i))
            .find(|&i| current.is_none_or(|c| i < c && !same(i, c)))
            .or_else(|| (0..mapping.len()).rev().find(|&i| eligible(i)))
    }
}
fn entity_indices(
    topology: &crate::trajectory::Topology,
    mapping: &[usize],
    flat: usize,
    granularity: Granularity,
) -> anyhow::Result<Vec<usize>> {
    let &wire = mapping
        .get(flat)
        .ok_or_else(|| anyhow::anyhow!("Atom is outside the loaded topology"))?;
    if granularity == Granularity::Sidechain {
        return topology.sidechain_indices(wire);
    }
    let target = &topology.atoms[wire];
    Ok(mapping
        .iter()
        .filter_map(|&i| {
            let a = &topology.atoms[i];
            let include = match granularity {
                Granularity::Atom => i == wire,
                Granularity::Residue => a.residue == target.residue,
                Granularity::Chain => a.chain == target.chain,
                Granularity::Sidechain => unreachable!(),
            };
            include.then_some(a.index)
        })
        .collect())
}
fn merge_picks(selected: &[usize], picked: &[usize], remove: bool) -> Vec<usize> {
    let mut out = Vec::with_capacity(if remove {
        selected.len()
    } else {
        selected.len().saturating_add(picked.len())
    });
    let (mut i, mut j) = (0, 0);
    while i < selected.len() || j < picked.len() {
        if j == picked.len() || (i < selected.len() && selected[i] < picked[j]) {
            out.push(selected[i]);
            i += 1;
        } else if i == selected.len() || picked[j] < selected[i] {
            if !remove {
                out.push(picked[j]);
            }
            j += 1;
        } else {
            if !remove {
                out.push(selected[i]);
            }
            i += 1;
            j += 1;
        }
    }
    out
}
fn atoms(app: &App) -> impl Iterator<Item = &crate::model::protein::Atom> {
    app.protein
        .chains
        .iter()
        .flat_map(|c| &c.residues)
        .flat_map(|r| &r.atoms)
        .chain(
            app.protein
                .ligands
                .iter()
                .filter(|l| l.ligand_type != crate::model::protein::LigandType::NearbyIon)
                .flat_map(|l| &l.atoms),
        )
}
fn reader_atom_count(app: &App) -> usize {
    atoms(app).count()
}
fn identity(app: &App, mut index: usize, granularity: Granularity) -> String {
    for chain in &app.protein.chains {
        for residue in &chain.residues {
            if index < residue.atoms.len() {
                let name = &residue.atoms[index].name;
                let insertion = residue.insertion_code.as_deref().unwrap_or("");
                return match granularity {
                    Granularity::Chain => format!("Chain {}", chain.id),
                    Granularity::Sidechain => format!(
                        "Chain {} · {} {}{} · side chain",
                        chain.id, residue.name, residue.seq_num, insertion
                    ),
                    Granularity::Residue => format!(
                        "Chain {} · {} {}{}",
                        chain.id, residue.name, residue.seq_num, insertion
                    ),
                    Granularity::Atom => format!(
                        "Chain {} · {} {}{} · {}",
                        chain.id, residue.name, residue.seq_num, insertion, name
                    ),
                };
            }
            index -= residue.atoms.len();
        }
    }
    for ligand in app
        .protein
        .ligands
        .iter()
        .filter(|l| l.ligand_type != crate::model::protein::LigandType::NearbyIon)
    {
        if index < ligand.atoms.len() {
            return match granularity {
                Granularity::Chain => format!("Chain {}", ligand.chain_id),
                Granularity::Sidechain => "No amino-acid side chain here; use Residue".into(),
                Granularity::Residue => format!(
                    "Chain {} · {} {}",
                    ligand.chain_id, ligand.name, ligand.seq_num
                ),
                Granularity::Atom => format!(
                    "Chain {} · {} {} · {}",
                    ligand.chain_id, ligand.name, ligand.seq_num, ligand.atoms[index].name
                ),
            };
        }
        index -= ligand.atoms.len();
    }
    String::new()
}

pub(crate) type Stamp = ([u64; 34], [u64; 24], [u64; 13]);
pub(crate) fn paint_key(app: &App, area: Rect, geometry: u64) -> Stamp {
    let camera = &app.camera;
    let (fw, fh) = app.picker.font_size();
    (
        [
            geometry,
            area.x as u64,
            area.y as u64,
            area.width as u64,
            area.height as u64,
            camera.rot_x.to_bits(),
            camera.rot_y.to_bits(),
            camera.rot_z.to_bits(),
            camera.zoom.to_bits(),
            camera.pan_x.to_bits(),
            camera.pan_y.to_bits(),
            camera.target[0].to_bits(),
            camera.target[1].to_bits(),
            camera.target[2].to_bits(),
            camera.distance.to_bits(),
            camera.projection as u64,
            app.render_mode as u64,
            app.layers.revision,
            app.layers.base_visible as u64,
            app.show_ligands as u64,
            app.render_options.hydrogens as u64,
            app.viz_mode as u64,
            app.render_options.quality as u64,
            app.render_options.tube_radius_scale.to_bits(),
            app.render_options.ligand_radius_scale.to_bits(),
            app.render_options.ion_radius_scale.to_bits(),
            app.render_options.helix_width.to_bits(),
            app.render_options.sheet_width.to_bits(),
            app.render_options.surface_spacing.to_bits(),
            app.render_options.bond_scale.to_bits(),
            app.render_options.nucleotide_style as u64,
            app.render_options.high_quality as u64,
            (u64::from(fw) << 32) | u64::from(fh),
            (app.picker.protocol_type() != ratatui_image::picker::ProtocolType::Halfblocks) as u64,
        ],
        app.render_options.materials.key(),
        app.render_options.periodic_images.key(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        let mut p = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        p.ligands.clear();
        p.chains.truncate(1);
        p.chains[0].residues.truncate(1);
        let mut a = p.chains[0].residues[0].atoms[0].clone();
        a.x = 0.;
        a.y = 0.;
        a.z = -5.;
        a.name = "CA".into();
        let mut b = a.clone();
        b.z = 5.;
        b.name = "CB".into();
        p.chains[0].residues[0].atoms = vec![a, b];
        let mut app = App::new(
            p,
            crate::app::AppConfig {
                analysis_box: None,
                render_mode: crate::app::RenderMode::Braille,
                viz_mode: crate::app::VizMode::Wireframe,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            120,
            40,
            ratatui_image::picker::Picker::halfblocks(),
            true,
        );
        app.camera = Default::default();
        app.camera.zoom = 8.;
        app
    }
    fn paint(app: &mut App, cache: &mut TextViewportCache, geometry: u64) {
        app.ribbon_mesh();
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|f| {
                crate::ui::viewport::render_viewport_cached(f, f.area(), app, cache, geometry, true)
            })
            .unwrap();
    }
    #[test]
    fn rendered_depth_filters_back_atoms_and_stale_projection_and_hidden_layers() {
        let mut app = app();
        let mut cache = TextViewportCache::default();
        paint(&mut app, &mut cache, 1);
        let mut controller = Controller {
            open: true,
            ..Default::default()
        };
        let area = Rect::new(0, 0, 120, 40);
        controller.update(&app, area, &cache, 1);
        assert!(controller.cells.iter().flatten().any(|c| c.atom == 0));
        assert!(!controller.cells.iter().flatten().any(|c| c.atom == 1));
        let allocation = controller.cells.as_ptr();
        controller.update(&app, area, &cache, 1);
        assert_eq!(allocation, controller.cells.as_ptr());
        app.camera.pan_x += 10.;
        controller.update(&app, area, &cache, 1);
        assert!(controller.cells.is_empty());
        paint(&mut app, &mut cache, 1);
        controller.update(&app, area, &cache, 1);
        assert!(!controller.cells.is_empty());
        app.layers.base_visible = false;
        paint(&mut app, &mut cache, 2);
        controller.update(&app, area, &cache, 2);
        assert!(controller.cells.iter().all(Option::is_none));
    }
    #[test]
    fn whole_entities_use_original_indices_and_unique_residues() {
        let names = [
            ("N", "N"),
            ("CA", "C"),
            ("C", "C"),
            ("O", "O"),
            ("CB", "C"),
            ("HB1", "H"),
            ("1HA", "H"),
            ("oddH", "H"),
            ("OT2", "O"),
        ];
        let mut rows: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, (name, element))| {
                serde_json::json!([
                    i * 3,
                    name,
                    element,
                    "A",
                    0,
                    1,
                    "ALA",
                    "protein",
                    0.,
                    null,
                    null
                ])
            })
            .collect();
        rows.push(serde_json::json!([
            30, "CA", "C", "A", 1, 1, "GLY", "protein", 0., null, "A"
        ]));
        rows.push(serde_json::json!([
            33, "C1", "C", "B", 2, 1, "LIP", "ligand", 0., null, null
        ]));
        let top: crate::trajectory::Topology = serde_json::from_value(serde_json::json!({"protocol":1,"units":"angstrom","name":"pick","atom_count":34,"frames":1,"segments":[],"atoms":rows,"bonds":[[12,15],[0,21]]})).unwrap();
        let mapping: Vec<_> = (0..11).collect();
        assert_eq!(
            neighbour(&top, &mapping, None, Granularity::Residue, true),
            Some(0)
        );
        assert_eq!(
            neighbour(&top, &mapping, Some(4), Granularity::Residue, true),
            Some(9)
        );
        assert_eq!(
            neighbour(&top, &mapping, Some(9), Granularity::Residue, true),
            Some(0)
        );
        assert_eq!(
            neighbour(&top, &mapping, Some(0), Granularity::Residue, false),
            Some(9)
        );
        assert_eq!(
            neighbour(&top, &mapping, Some(4), Granularity::Chain, true),
            Some(10)
        );
        assert_eq!(
            neighbour(&top, &mapping, Some(4), Granularity::Atom, false),
            Some(3)
        );
        assert_eq!(
            entity_indices(&top, &mapping, 4, Granularity::Atom).unwrap(),
            [12]
        );
        assert_eq!(
            entity_indices(&top, &mapping, 0, Granularity::Sidechain).unwrap(),
            [12, 15]
        );
        assert_eq!(
            entity_indices(&top, &mapping, 4, Granularity::Residue).unwrap(),
            (0..9).map(|i| i * 3).collect::<Vec<_>>()
        );
        assert_eq!(
            entity_indices(&top, &mapping, 4, Granularity::Chain).unwrap(),
            (0..9).map(|i| i * 3).chain([30]).collect::<Vec<_>>()
        );
        assert!(
            entity_indices(&top, &mapping, 9, Granularity::Sidechain)
                .unwrap_err()
                .to_string()
                .contains("no side-chain")
        );
        assert!(
            entity_indices(&top, &mapping, 10, Granularity::Sidechain)
                .unwrap_err()
                .to_string()
                .contains("amino-acid")
        );
        // Without bonds the standard hydrogen names retain the same membership.
        let mut no_bonds = top;
        no_bonds.bonds.clear();
        no_bonds.atoms.pop();
        no_bonds.atoms.pop();
        // The nonstandard H above has no naming-based ownership: remove it here.
        no_bonds.atoms.remove(7);
        assert_eq!(no_bonds.sidechain_indices(0).unwrap(), [12, 15]);
    }
    #[test]
    fn ligand_visibility_offsets_exclude_nearby_context_ions() {
        let mut app = app();
        let atom = app.protein.chains[0].residues[0].atoms[0].clone();
        for kind in [
            crate::model::protein::LigandType::Ligand,
            crate::model::protein::LigandType::NearbyIon,
        ] {
            app.protein.ligands.push(crate::model::protein::Ligand {
                name: "LIG".into(),
                chain_id: "L".into(),
                seq_num: 1,
                atoms: vec![atom.clone()],
                ligand_type: kind,
                bonds: None,
            });
        }
        let mut cache = TextViewportCache::default();
        paint(&mut app, &mut cache, 1);
        let mut c = Controller::default();
        let area = Rect::new(0, 0, 120, 40);
        c.update(&app, area, &cache, 1);
        assert_eq!(c.visible.len(), 3);
        app.show_ligands = false;
        paint(&mut app, &mut cache, 2);
        c.update(&app, area, &cache, 2);
        assert!(!c.visible[2]);
    }
    #[test]
    fn sorted_pick_sets_union_and_deselect_without_reordering() {
        assert_eq!(
            merge_picks(&[1, 3, 8], &[0, 3, 9], false),
            vec![0, 1, 3, 8, 9]
        );
        assert_eq!(merge_picks(&[0, 1, 3, 8, 9], &[0, 3, 9], true), vec![1, 8]);
        assert_eq!(merge_picks(&[], &[1, 2], false), vec![1, 2]);
    }
    #[test]
    fn escape_closes_panel_before_clearing_picks_and_keyboard_focus() {
        let mut c = Controller {
            open: true,
            selecting: true,
            selected: vec![1, 3, 8],
            focused: Some(3),
            focus_indices: vec![3, 4],
            hovered: Some(8),
            hover: true,
            granularity: Granularity::Residue,
            ..Default::default()
        };
        let escape = KeyEvent::from(KeyCode::Esc);
        assert!(c.key(escape).0);
        assert!(!c.open);
        assert_eq!(c.selected, vec![1, 3, 8]);
        assert_eq!(c.focused, Some(3));
        assert!(c.status("p", "k").contains("Esc:clear"));
        // Picks survive returning from the panel/editors to normal rotation.
        assert!(!c.selecting);
        assert!(c.key(escape).0);
        assert!(c.selected.is_empty());
        assert!(c.focused.is_none());
        assert!(c.focus_indices.is_empty());
        assert!(c.hovered.is_none());
        assert!(!c.selecting);
        assert!(c.hover);
        assert!(c.granularity == Granularity::Residue);
        assert!(!c.key(escape).0);
    }
    #[test]
    fn clear_picks_action_clears_focus_and_keeps_selection_panel_active() {
        let mut c = Controller {
            open: true,
            selecting: true,
            row: 5,
            selected: vec![1],
            focused: Some(1),
            focus_indices: vec![1],
            ..Default::default()
        };
        c.key(KeyEvent::from(KeyCode::Enter));
        assert!(c.selected.is_empty());
        assert!(c.focused.is_none());
        assert!(c.focus_indices.is_empty());
        assert!(c.open && c.selecting);
    }
    #[test]
    fn keeping_and_resuming_preserves_accumulated_picks_and_granularity() {
        let mut c = Controller {
            open: true,
            selecting: true,
            selected: vec![1, 3, 8],
            focused: Some(3),
            focus_indices: vec![3, 4],
            hovered: Some(8),
            granularity: Granularity::Sidechain,
            ..Default::default()
        };
        c.toggle_lock();
        assert!(!c.open && !c.selecting);
        assert_eq!(c.selected, vec![1, 3, 8]);
        assert!(c.granularity == Granularity::Sidechain);
        assert!(c.focused.is_none());
        assert!(c.focus_indices.is_empty());
        assert!(c.hovered.is_none());
        assert!(c.status("p", "F3").contains("F3:edit"));
        c.toggle_lock();
        assert!(!c.open && c.selecting);
        assert_eq!(c.selected, vec![1, 3, 8]);
        assert!(c.granularity == Granularity::Sidechain);
        assert!(c.status("p", "F3").contains("F3:keep"));
        c.key(KeyEvent::from(KeyCode::Esc));
        assert!(c.selected.is_empty());
        assert!(!c.selecting);
    }
    #[test]
    fn identities_preserve_insertion_codes_and_index_ranges_are_exact() {
        let mut app = app();
        app.protein.chains[0].residues[0].insertion_code = Some("A".into());
        assert!(identity(&app, 0, Granularity::Atom).contains("1A · CA"));
        let mut c = Controller {
            selected: vec![0, 1, 2, 5, 7, 8],
            ..Default::default()
        };
        assert_eq!(c.expression().unwrap(), "index 0:2 5 7:8");
        c.source(std::path::Path::new("new.pdb"));
        assert!(c.selected.is_empty());
        assert_eq!(c.status("p", "k"), "Pick: Chain · p:select · 0 picked");
        c.cycle_mode();
        assert!(c.selecting && c.granularity == Granularity::Chain);
        for expected in ["Residue", "Side chain", "Atom", "Chain"] {
            c.cycle_mode();
            assert_eq!(c.granularity.label(), expected);
            assert!(c.selecting);
        }
        assert_eq!(
            c.status("F2", "k"),
            "Select: Chain · F2:next · Esc:rotate · k:keep · 0 picked"
        );
        c.key(KeyEvent::from(KeyCode::Esc));
        assert!(!c.selecting);
        c.toggle();
        c.key(KeyEvent::from(KeyCode::Left));
        assert_eq!(c.granularity.label(), "Atom");
        c.key(KeyEvent::from(KeyCode::Right));
        assert_eq!(c.granularity.label(), "Chain");
    }
    #[test]
    fn selection_starts_at_the_shown_size_and_only_then_cycles() {
        for (shown, next) in [
            (Granularity::Chain, Granularity::Residue),
            (Granularity::Residue, Granularity::Sidechain),
            (Granularity::Sidechain, Granularity::Atom),
            (Granularity::Atom, Granularity::Chain),
        ] {
            let mut c = Controller {
                granularity: shown,
                selected: vec![1, 3],
                ..Default::default()
            };
            assert!(c.status("F2", "k").contains("F2:select"));
            c.cycle_mode();
            assert!(c.selecting && c.granularity == shown);
            assert_eq!(c.selected, vec![1, 3]);
            assert!(c.status("F2", "k").contains("F2:next"));
            c.cycle_mode();
            assert!(c.granularity == next);
            c.toggle_lock();
            assert!(!c.selecting);
            c.cycle_mode();
            assert!(c.selecting && c.granularity == next);
            assert_eq!(c.selected, vec![1, 3]);
        }
    }
    #[test]
    #[ignore = "opt-in synthetic screen index timing"]
    fn picking_index_benchmark() {
        let n = std::env::var("PV_BENCH_ATOMS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(100_000usize);
        let mut app = app();
        let template = app.protein.chains[0].residues[0].atoms[0].clone();
        app.protein.chains[0].residues[0].atoms = (0..n)
            .map(|i| {
                let mut a = template.clone();
                a.x = (i % 100) as f64 * 2.;
                a.y = ((i / 100) % 100) as f64 * 2.;
                a.z = (i / 10_000) as f64 * 2.;
                a
            })
            .collect();
        app.camera.target = [100., 100., n as f64 / 10_000.];
        app.camera.zoom = 0.5;
        let mut cache = TextViewportCache::default();
        paint(&mut app, &mut cache, 1);
        let mut c = Controller::default();
        let begin = std::time::Instant::now();
        c.update(&app, Rect::new(0, 0, 120, 40), &cache, 1);
        let cold = begin.elapsed();
        let begin = std::time::Instant::now();
        c.update(&app, Rect::new(0, 0, 120, 40), &cache, 1);
        let warm = begin.elapsed();
        println!(
            "PICK_BENCH atoms={n} build_s={:.6} repeat_s={:.9} retained_cell_bytes={} occupied={}",
            cold.as_secs_f64(),
            warm.as_secs_f64(),
            c.cells.capacity() * std::mem::size_of::<Option<Anchor>>(),
            c.cells.iter().flatten().count()
        );
        assert!(c.cells.iter().flatten().count() > 0);
    }
}
