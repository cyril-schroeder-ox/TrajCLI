//! Coordinate-preserving selection transactions shared by static and MD views.
//!
//! A native static view starts its Python selection backend lazily. MD views
//! already have that backend. Neither path recentres atoms or touches a camera;
//! only a successful topology+coordinate response replaces the visible model.
use crate::{
    app::App,
    model::protein::{COMMON_IONS, Protein},
    selection_menu::Menu,
    trajectory::{self, Frame, Trajectory},
};
use anyhow::{Result, anyhow};
use crossterm::event::KeyEvent;
use ratatui::Frame as TerminalFrame;
use std::sync::mpsc::{self, Receiver, TryRecvError};

type InitialScene = Result<(Trajectory, Protein)>;

pub struct Controller {
    pub initialization_error: Option<String>,
    menu: Option<Menu>,
    layer_menu: Option<crate::layer_menu::Menu>,
    pending_layers: Option<crate::layers::State>,
    initializing: Option<Receiver<InitialScene>>,
    python: String,
    source: String,
    origin: [f64; 3],
}
impl Controller {
    pub fn new(python: String, source: String, origin: [f64; 3]) -> Self {
        Self {
            initialization_error: None,
            menu: None,
            layer_menu: None,
            pending_layers: None,
            initializing: None,
            python,
            source,
            origin,
        }
    }
    pub fn open(&mut self, trajectory: &mut Option<Trajectory>) {
        self.initialization_error = None;
        if let Some(reader) = trajectory.as_mut() {
            reader.playing = false;
            let mut menu = Menu::new(reader.topology.catalog.clone(), reader.selecting);
            menu.completion_values = reader.topology.completion_values.clone();
            self.menu = Some(menu);
            return;
        }
        self.menu = Some(Menu::new(Vec::new(), true));
        if self.initializing.is_some() {
            return;
        }
        if let Err(error) = crate::resources::structure(&self.source) {
            self.initialization_error = Some(error.to_string());
            if let Some(menu) = &mut self.menu {
                menu.error = error.to_string();
                menu.loading = false;
            }
            return;
        }
        let python = self.python.clone();
        let file = self.source.clone();
        let origin = self.origin;
        let (tx, rx) = mpsc::channel();
        self.initializing = Some(rx);
        std::thread::spawn(move || {
            // Match the native static loader's initial solvent/ion exclusions.
            // Spatial queries still use the file's cell; no bonds are guessed.
            let expression = format!("not water and not resname {}", COMMON_IONS.join(" "));
            let args = vec![
                file,
                "-".into(),
                "--pbc".into(),
                "none".into(),
                "--no-water-cache".into(),
                "--native-chains".into(),
                "--select".into(),
                expression,
                "--origin".into(),
                serde_json::to_string(&origin).expect("finite native coordinate origin"),
            ];
            let result = Trajectory::open(&python, &args, trajectory::DEFAULT_SPEED, 0, false);
            let _ = tx.send(result);
        });
    }
    pub fn open_layers(
        &mut self,
        trajectory: &mut Option<Trajectory>,
        app: &App,
        library: &crate::materials::Library,
        expression: Option<String>,
    ) {
        // Keep the selection menu when layers were opened from it. Opening
        // layers directly still has no parent; both paths share the backend.
        let parent = self.menu.take();
        self.open(trajectory);
        self.menu = parent;
        let mut menu = crate::layer_menu::Menu::new(app.layers.clone(), library, expression);
        menu.loading = trajectory.is_none() && self.initialization_error.is_none();
        if let Some(error) = &self.initialization_error {
            menu.error.clone_from(error);
        }
        if let Some(reader) = trajectory {
            menu.groups = reader.topology.catalog.clone();
            menu.values = reader.topology.completion_values.clone();
        }
        self.layer_menu = Some(menu);
    }
    pub fn open_picked(
        &mut self,
        action: crate::picking::Action,
        trajectory: &mut Option<Trajectory>,
        app: &App,
        library: &crate::materials::Library,
    ) {
        match action {
            crate::picking::Action::Group(expression) => {
                self.open(trajectory);
                if let Some(menu) = &mut self.menu {
                    menu.create_picked(expression);
                }
            }
            crate::picking::Action::Colour(expression) => {
                self.open_layers(trajectory, app, library, Some(expression));
                if let Some(menu) = &mut self.layer_menu {
                    menu.focus_picked_appearance(true);
                }
            }
            crate::picking::Action::Style(expression) => {
                self.open_layers(trajectory, app, library, Some(expression));
                if let Some(menu) = &mut self.layer_menu {
                    menu.focus_picked_appearance(false);
                }
            }
        }
    }
    pub fn apply_material_layers(
        &mut self,
        mut state: crate::layers::State,
        trajectory: &mut Option<Trajectory>,
        app: &mut App,
    ) -> Result<()> {
        if state.specs() == app.layers.specs() {
            state.masks = app.layers.masks.clone();
            state.bonds = app.layers.bonds.clone();
            state.revision = app.layers.revision.wrapping_add(1);
            app.layers = state;
            app.invalidate_trajectory_caches();
        } else {
            trajectory
                .as_mut()
                .ok_or_else(|| anyhow!("Selection engine is still loading"))?
                .set_layers(state.specs())?;
            self.pending_layers = Some(state);
        }
        Ok(())
    }
    pub fn ensure_backend(&mut self, trajectory: &mut Option<Trajectory>) {
        if trajectory.is_none() {
            self.open(trajectory);
            self.menu = None;
        }
    }
    pub fn poll(&mut self, trajectory: &mut Option<Trajectory>) -> bool {
        let result = self
            .initializing
            .as_ref()
            .and_then(|rx| match rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err(anyhow!("Selection initialization stopped")))
                }
            });
        let changed = result.is_some();
        if let Some(result) = result {
            self.initializing = None;
            match result {
                Ok((reader, _)) => {
                    if let Some(menu) = self.menu.as_mut() {
                        menu.update_groups(reader.topology.catalog.clone());
                        menu.completion_values = reader.topology.completion_values.clone();
                        menu.loading = false;
                    }
                    if let Some(menu) = self.layer_menu.as_mut() {
                        menu.groups = reader.topology.catalog.clone();
                        menu.values = reader.topology.completion_values.clone();
                        menu.loading = false;
                    }
                    *trajectory = Some(reader);
                }
                Err(error) => {
                    self.initialization_error =
                        Some(format!("Cannot initialize selections: {error:#}"));
                    if let Some(menu) = self.layer_menu.as_mut() {
                        menu.error = format!("Cannot initialize selections: {error:#}");
                        menu.loading = false;
                    }
                    if let Some(menu) = self.menu.as_mut() {
                        menu.error = format!("Cannot initialize selections: {error:#}");
                        menu.loading = false;
                    }
                }
            }
        }
        if let Some(menu) = self.menu.as_mut()
            && let Some(reader) = trajectory.as_ref()
        {
            menu.loading = reader.selecting;
            menu.progress.clone_from(&reader.progress);
            if let Some(error) = &reader.error {
                menu.error = error.clone();
            }
        }
        if trajectory.as_ref().is_some_and(|r| r.error.is_some()) {
            self.pending_layers = None;
        }
        if let Some(menu) = self.layer_menu.as_mut()
            && let Some(reader) = trajectory.as_ref()
        {
            menu.loading = reader.selecting;
            if let Some(error) = &reader.error {
                menu.error = error.clone();
                self.pending_layers = None;
            }
        }
        changed
    }
    pub fn text_entry(&self) -> bool {
        self.menu.as_ref().is_some_and(|m| m.editing())
            || self.layer_menu.as_ref().is_some_and(|m| m.text_entry())
    }
    pub fn close_menus(&mut self) {
        self.menu = None;
        self.layer_menu = None;
    }
    pub fn menu_key(&self, key: KeyEvent, command: Option<crossterm::event::KeyCode>) -> KeyEvent {
        use crossterm::event::KeyCode;
        if let Some(menu) = &self.layer_menu {
            crate::shortcuts::menu_key(key, command, KeyCode::Char('T'), menu.text_entry())
        } else if let Some(menu) = &self.menu {
            crate::shortcuts::menu_key(key, command, KeyCode::Char('G'), menu.editing())
        } else {
            key
        }
    }
    pub fn handle(
        &mut self,
        key: KeyEvent,
        trajectory: &mut Option<Trajectory>,
        app: &mut App,
        library: &crate::materials::Library,
    ) -> bool {
        if key.code == crossterm::event::KeyCode::Char('c')
            && key
                .modifiers
                .contains(crossterm::event::KeyModifiers::CONTROL)
            && self.is_open()
        {
            app.should_quit = true;
            self.menu = None;
            self.layer_menu = None;
            return true;
        }
        if let Some(menu) = self.layer_menu.as_mut() {
            if let Some(mut state) = menu.handle(key) {
                if state.specs() == app.layers.specs() {
                    state.revision = app.layers.revision.wrapping_add(1);
                    app.layers = state;
                    menu.state = app.layers.clone();
                } else if let Some(reader) = trajectory.as_mut() {
                    match reader.set_layers(state.specs()) {
                        Ok(()) => {
                            menu.loading = true;
                            self.pending_layers = Some(state);
                        }
                        Err(error) => menu.error = error.to_string(),
                    }
                }
            }
            if !menu.open {
                self.layer_menu = None;
            }
            return true;
        }
        if matches!(key.code, crossterm::event::KeyCode::Char('L'))
            && crate::shortcuts::plain(key)
            && self.menu.as_ref().is_some_and(|m| !m.editing())
        {
            let expression = self
                .menu
                .as_ref()
                .and_then(Menu::selected_expression)
                .or(Some("protein".into()));
            self.open_layers(trajectory, app, library, expression);
            return true;
        }
        let Some(menu) = self.menu.as_mut() else {
            return false;
        };
        if let Some(request) = menu.handle(key)
            && let Some(reader) = trajectory.as_mut()
        {
            let result = if request.source.is_none() {
                reader.select(
                    request.expression,
                    request.mode,
                    request.name,
                    request.recompute,
                )
            } else {
                reader.select_group(
                    request.expression,
                    request.mode,
                    request.name,
                    request.recompute,
                    request.source,
                )
            };
            match result {
                Ok(()) => menu.loading = true,
                Err(error) => menu.error = error.to_string(),
            }
        }
        if !menu.open {
            self.menu = None;
        }
        true
    }
    pub fn apply(
        &mut self,
        app: &mut App,
        reader: &mut Trajectory,
        frame: &mut Frame,
    ) -> Result<()> {
        let topology_changed = frame.topology.is_some();
        let preserve_view_flags =
            topology_changed && (self.pending_layers.is_some() || frame.membership_update);
        let saved_flags = (app.follow_center, app.show_ligands);
        if let Some(topology) = frame.topology.take() {
            let (mut protein, mapping) = topology.protein()?;
            trajectory::apply_coordinates(&mut protein, &mapping, frame)?;
            // Commit only after both topology and coordinates validate. Keeping
            // the original camera target is deliberate, including for no atoms.
            app.replace_visible_atoms(protein);
            reader.mapping = mapping;
            if let Some(menu) = self.menu.as_mut() {
                menu.update_groups(topology.catalog.clone());
                menu.completion_values = topology.completion_values.clone();
                menu.loading = false;
                menu.error.clear();
            }
            if topology.config != reader.topology.config {
                reader.has_alignment = topology.config.get("fit").is_some_and(|v| !v.is_null());
                reader.aligned = frame.alignment.unwrap_or(reader.has_alignment);
            }
            reader.topology = topology;
        } else {
            trajectory::apply_coordinates(&mut app.protein, &reader.mapping, frame)?;
        }
        if topology_changed && let Some(state) = self.pending_layers.take() {
            app.layers = state;
        }
        if !app.layers.items.is_empty() && (topology_changed || frame.layer_masks_changed) {
            app.layers
                .update(&frame.layer_masks, &reader.topology.bonds, &reader.mapping)?;
        }
        if let Some(menu) = self.layer_menu.as_mut() {
            menu.state = app.layers.clone();
            menu.loading = reader.selecting;
            menu.error.clear();
            menu.groups = reader.topology.catalog.clone();
            menu.values = reader.topology.completion_values.clone();
        }
        if preserve_view_flags {
            (app.follow_center, app.show_ligands) = saved_flags;
        }
        if let Some(aligned) = frame.alignment {
            reader.aligned = aligned;
        }
        app.set_periodic_box(frame.display_box);
        if let Some(data) = frame.property.take() {
            app.color_scheme.set_calculated(data)?;
            app.saved_color_scheme_type = app.color_scheme.scheme_type;
        }
        app.invalidate_trajectory_caches();
        Ok(())
    }
    pub fn mouse(&mut self, event: crossterm::event::MouseEvent, whole: ratatui::layout::Rect) {
        if let Some(menu) = &mut self.layer_menu {
            menu.mouse(event, whole);
        }
    }
    pub fn is_open(&self) -> bool {
        self.menu.is_some() || self.layer_menu.is_some()
    }
    pub fn render(&self, frame: &mut TerminalFrame) {
        if let Some(menu) = &self.menu {
            menu.render(frame);
        }
        if let Some(menu) = &self.layer_menu {
            menu.render(frame);
        }
    }
}
