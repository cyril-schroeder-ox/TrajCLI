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
    menu: Option<Menu>,
    initializing: Option<Receiver<InitialScene>>,
    python: String,
    source: String,
    origin: [f64; 3],
}
impl Controller {
    pub fn new(python: String, source: String, origin: [f64; 3]) -> Self {
        Self {
            menu: None,
            initializing: None,
            python,
            source,
            origin,
        }
    }
    pub fn open(&mut self, trajectory: &mut Option<Trajectory>) {
        if let Some(reader) = trajectory.as_mut() {
            reader.playing = false;
            self.menu = Some(Menu::new(reader.topology.catalog.clone(), reader.selecting));
            return;
        }
        self.menu = Some(Menu::new(Vec::new(), true));
        if self.initializing.is_some() {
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
                        menu.groups = reader.topology.catalog.clone();
                        menu.loading = false;
                    }
                    *trajectory = Some(reader);
                }
                Err(error) => {
                    if let Some(menu) = self.menu.as_mut() {
                        menu.error = format!("Selection engine needs MDAnalysis: {error:#}");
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
        changed
    }
    pub fn handle(&mut self, key: KeyEvent, trajectory: &mut Option<Trajectory>) -> bool {
        let Some(menu) = self.menu.as_mut() else {
            return false;
        };
        if let Some(request) = menu.handle(key)
            && let Some(reader) = trajectory.as_mut()
        {
            match reader.select(request.expression, request.mode, request.name) {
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
        if let Some(topology) = frame.topology.take() {
            let (mut protein, mapping) = topology.protein()?;
            trajectory::apply_coordinates(&mut protein, &mapping, frame)?;
            // Commit only after both topology and coordinates validate. Keeping
            // the original camera target is deliberate, including for no atoms.
            app.replace_visible_atoms(protein);
            reader.mapping = mapping;
            if let Some(menu) = self.menu.as_mut() {
                menu.groups = topology.catalog.clone();
                menu.loading = false;
                menu.error.clear();
            }
            reader.topology = topology;
        } else {
            trajectory::apply_coordinates(&mut app.protein, &reader.mapping, frame)?;
        }
        app.set_periodic_box(frame.display_box);
        app.invalidate_trajectory_caches();
        Ok(())
    }
    pub fn render(&self, frame: &mut TerminalFrame) {
        if let Some(menu) = &self.menu {
            menu.render(frame);
        }
    }
}
