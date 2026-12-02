//! Portable, versioned visualization data. Loading never evaluates commands.
use crate::{
    app::{App, RenderMode, VizMode},
    layers, materials,
    trajectory::{Frame, Trajectory},
};
use anyhow::{Context, Result, ensure};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use flate2::{Compression, read::MultiGzDecoder, write::GzEncoder};
use ratatui::{
    Frame as TerminalFrame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph},
};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

const LIMIT: u64 = 64 * 1024 * 1024;
pub const SUFFIX: &str = ".pvstate.json.gz";
const LEGACY_SUFFIX: &str = ".pvstate.json";

fn read_bytes(path: &Path) -> Result<Vec<u8>> {
    ensure!(
        std::fs::metadata(path)?.len() <= LIMIT,
        "Visualization state exceeds 64 MiB"
    );
    let raw = std::fs::read(path)?;
    let mut bytes = Vec::new();
    if raw.starts_with(&[0x1f, 0x8b]) {
        MultiGzDecoder::new(raw.as_slice())
            .take(LIMIT + 1)
            .read_to_end(&mut bytes)
            .context("Decompress visualization state")?;
    } else {
        bytes = raw;
    }
    ensure!(
        bytes.len() as u64 <= LIMIT,
        "Decompressed visualization state exceeds 64 MiB"
    );
    Ok(bytes)
}

struct LimitedWriter<W> {
    inner: W,
    remaining: u64,
}
impl<W: Write> Write for LimitedWriter<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() as u64 > self.remaining {
            return Err(std::io::Error::other("Visualization state exceeds 64 MiB"));
        }
        let n = self.inner.write(bytes)?;
        self.remaining -= n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub topology: PathBuf,
    pub trajectory: Option<PathBuf>,
    #[serde(default)]
    pub additional_trajectories: Vec<PathBuf>,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app() -> App {
        App::new(
            crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap(),
            crate::app::AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Braille,
                viz_mode: VizMode::Cartoon,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            207,
            54,
            ratatui_image::picker::Picker::halfblocks(),
            false,
        )
    }
    #[test]
    fn colour_maps_roundtrip_and_legacy_states_default_to_native() {
        let mut app = app();
        app.set_colormap(crate::colours::Map::find("viridis_r"));
        let saved = SavedState::capture(
            &app,
            &materials::Library::default(),
            None,
            &Source::new("examples/1UBQ.pdb", None).unwrap(),
            Rect::new(0, 0, 80, 24),
        );
        let mut data = serde_json::to_value(saved).unwrap();
        assert_eq!(data["colors"]["colormap"], "viridis_r");
        let restored: SavedState = serde_json::from_value(data.clone()).unwrap();
        assert_eq!(restored.colors.colormap().unwrap().name(), "viridis_r");
        data["colors"].as_object_mut().unwrap().remove("colormap");
        let legacy: SavedState = serde_json::from_value(data.clone()).unwrap();
        legacy.validate().unwrap();
        assert!(legacy.colors.colormap().is_none());
        data["colors"]["colormap"] = serde_json::json!("not-a-map");
        assert!(serde_json::from_value::<SavedState>(data).is_err());
    }

    #[test]
    fn new_styles_and_outlines_roundtrip_and_old_ribbon_states_keep_their_geometry() {
        let mut app = app();
        app.viz_mode = VizMode::VmdCartoon;
        app.render_options.silhouette.enabled = true;
        app.render_options.silhouette.width = 2;
        app.render_options.tube_radius_scale = 1.5;
        app.render_options.flat_colours = true;
        app.render_options.brightness = 1.6;
        let source = Source::new("examples/1UBQ.pdb", None).unwrap();
        let saved = SavedState::capture(
            &app,
            &materials::Library::default(),
            None,
            &source,
            Rect::new(0, 0, 80, 24),
        );
        let mut data = serde_json::to_value(saved).unwrap();
        let next: SavedState = serde_json::from_value(data.clone()).unwrap();
        next.validate().unwrap();
        assert_eq!(next.viz_mode, VizMode::VmdCartoon);
        assert!(next.render_options.silhouette.enabled);
        assert!(next.render_options.flat_colours);
        assert_eq!(next.render_options.brightness, 1.6);
        data["viz_mode"] = serde_json::json!("Cartoon");
        let options = data["render_options"].as_object_mut().unwrap();
        options.remove("silhouette");
        options.remove("tube_radius_scale");
        options.remove("flat_colours");
        options.remove("brightness");
        let old: SavedState = serde_json::from_value(data).unwrap();
        old.validate().unwrap();
        assert_eq!(old.viz_mode, VizMode::Cartoon);
        assert_eq!(old.viz_mode.name(), "NewCartoon");
        assert!(!old.render_options.silhouette.enabled);
        assert!(!old.render_options.flat_colours);
        assert_eq!(old.render_options.brightness, 1.0);
        assert_eq!(old.render_options.tube_radius_scale, 1.0);
    }

    #[test]
    fn streamed_limit_does_not_replace_existing_file_and_save_worker_finishes() {
        let mut app = app();
        let library = materials::Library::default();
        app.render_options.quality = crate::render::quality::Quality::High;
        let source = Source::new("examples/1UBQ.pdb", None).unwrap();
        let saved = SavedState::capture(&app, &library, None, &source, Rect::new(0, 0, 80, 24));
        let mut sink = Vec::new();
        assert!(
            LimitedWriter {
                inner: &mut sink,
                remaining: 2
            }
            .write_all(b"three")
            .is_err()
        );
        assert!(sink.is_empty());
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("async.pvstate.json.gz");
        let mut manager = Manager::default();
        manager
            .start_write(path.clone(), saved.clone(), false)
            .unwrap();
        assert!(manager.busy());
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while manager.busy() {
            manager.poll(&mut None);
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(manager.message.starts_with("Saved "));
        assert_eq!(
            SavedState::read(&path).unwrap().render_options.quality,
            crate::render::quality::Quality::High
        );
        let bytes = std::fs::read(&path).unwrap();
        assert!(saved.write(&path, false, false).is_err());
        assert_eq!(std::fs::read(path).unwrap(), bytes);
    }
    #[test]
    fn native_roundtrip_restores_camera_colours_and_embedded_materials_with_relative_paths() {
        let mut app = app();
        let mut library = materials::Library::default();
        library
            .copy("Saved matte", materials::Material::MATTE)
            .unwrap();
        app.camera.rot_x = 0.43;
        app.camera.rot_z = -0.21;
        app.camera.pan_x = 12.5;
        app.camera.target = [1.0, 2.0, 3.0];
        app.camera.zoom = 3.75;
        app.appearance
            .set(&crate::appearance::Target::Background, Some([20, 30, 40]));
        app.appearance.set(
            &crate::appearance::Target::Chain("A".into()),
            Some([220, 45, 10]),
        );
        app.set_appearance_color(
            &crate::appearance::Target::Element("ZN".into()),
            Some([12, 34, 56]),
        );
        app.render_options.hydrogens = true;
        app.render_options.helix_width = 1.8;
        let source = Source::new("examples/1UBQ.pdb", None).unwrap();
        let saved = SavedState::capture(&app, &library, None, &source, Rect::new(0, 1, 207, 50));
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("views/angled.pvstate.json");
        saved.write(&path, true, false).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(saved.write(&path, true, false).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert!(bytes.starts_with(&[0x1f, 0x8b]));
        let data: serde_json::Value = serde_json::from_slice(&read_bytes(&path).unwrap()).unwrap();
        let plain = temp.path().join("legacy.pvstate.json");
        std::fs::write(&plain, serde_json::to_vec(&data).unwrap()).unwrap();
        assert!(SavedState::read(&plain).is_ok());
        assert!(Path::new(data["source"]["topology"].as_str().unwrap()).is_relative());
        let loaded = SavedState::read(&path).unwrap();
        loaded.source.check_files().unwrap();
        app.camera.rot_x = 5.0;
        app.camera.zoom = 1.0;
        app.appearance.background = None;
        library.custom.clear();
        loaded
            .apply_native(&mut app, &mut library, None, false)
            .unwrap();
        assert_eq!(
            serde_json::to_value(&app.camera).unwrap(),
            serde_json::to_value(&saved.camera).unwrap()
        );
        assert_eq!(app.appearance.background, Some([20, 30, 40]));
        assert_eq!(app.appearance.entities.chains["A"], [220, 45, 10]);
        assert_eq!(app.appearance.entities.elements["ZN"], [12, 34, 56]);
        assert_eq!(app.color_scheme.element_palette()["ZN"], [12, 34, 56]);
        assert!(app.render_options.hydrogens);
        assert_eq!(app.render_options.helix_width, 1.8);
        assert_eq!(library.custom["Saved matte"], materials::Material::MATTE);
        assert_eq!(app.render_mode, RenderMode::Braille);
    }
    #[test]
    fn compressed_input_is_bounded_and_truncation_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("compressed-without-extension");
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        let block = vec![b' '; 1024 * 1024];
        for _ in 0..65 {
            encoder.write_all(&block).unwrap();
        }
        let bytes = encoder.finish().unwrap();
        std::fs::write(&path, &bytes).unwrap();
        assert!(
            read_bytes(&path)
                .unwrap_err()
                .to_string()
                .contains("64 MiB")
        );
        std::fs::write(&path, &bytes[..bytes.len() - 5]).unwrap();
        assert!(read_bytes(&path).is_err());
        let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(b"{}").unwrap();
        let bytes = encoder.finish().unwrap();
        std::fs::write(&path, &bytes[..bytes.len() - 5]).unwrap();
        assert!(read_bytes(&path).is_err());
    }
    #[test]
    fn malformed_version_camera_and_palette_fail_before_application() {
        let app = app();
        let source = Source::new("examples/1UBQ.pdb", None).unwrap();
        let saved = SavedState::capture(
            &app,
            &materials::Library::default(),
            None,
            &source,
            Rect::new(0, 1, 207, 50),
        );
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("bad.pvstate.json");
        for (field, value) in [
            ("version", serde_json::json!(999)),
            ("camera", {
                let mut c = serde_json::to_value(&saved.camera).unwrap();
                c["zoom"] = serde_json::json!(0);
                c
            }),
            ("colors", {
                let mut c = serde_json::to_value(&saved.colors).unwrap();
                c["chain_palette"] = serde_json::json!(999);
                c
            }),
        ] {
            let mut data = serde_json::to_value(&saved).unwrap();
            data[field] = value;
            std::fs::write(&path, serde_json::to_vec(&data).unwrap()).unwrap();
            assert!(SavedState::read(&path).is_err());
        }
    }
}
impl Source {
    pub fn new(topology: impl AsRef<Path>, trajectory: Option<&str>) -> Result<Self> {
        Ok(Self {
            topology: if topology.as_ref().as_os_str().is_empty() {
                PathBuf::new()
            } else {
                absolute(topology.as_ref())?
            },
            trajectory: trajectory.map(|p| absolute(Path::new(p))).transpose()?,
            additional_trajectories: Vec::new(),
        })
    }
    pub fn check_files(&self) -> Result<()> {
        ensure!(
            self.topology.is_file(),
            "Missing topology: {}",
            self.topology.display()
        );
        for path in self.trajectory.iter().chain(&self.additional_trajectories) {
            ensure!(path.is_file(), "Missing trajectory: {}", path.display());
        }
        Ok(())
    }
}
fn absolute(path: &Path) -> Result<PathBuf> {
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    Ok(path.canonicalize().unwrap_or(path))
}
fn relative(path: &Path, base: &Path) -> PathBuf {
    let a: Vec<_> = path.components().collect();
    let b: Vec<_> = base.components().collect();
    let common = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    if common == 0 {
        return path.to_path_buf();
    }
    let mut result = PathBuf::new();
    for _ in common..b.len() {
        result.push("..");
    }
    for component in &a[common..] {
        result.push(component.as_os_str());
    }
    result
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Playback {
    pub frame: usize,
    pub speed: u8,
    pub stride: usize,
    pub reverse: bool,
    pub looping: bool,
    pub aligned: bool,
    pub has_alignment: bool,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedState {
    version: u32,
    pub source: Source,
    pub camera: crate::render::camera::Camera,
    render_mode: RenderMode,
    viz_mode: VizMode,
    render_options: crate::render::hd::RenderOptions,
    appearance: crate::appearance::Appearance,
    colors: crate::render::color::ColorScheme,
    residue_colors: crate::model::selection::ResidueColorOverrides,
    saved_color_scheme: crate::render::color::ColorSchemeType,
    current_chain: usize,
    follow_center: bool,
    show_box: bool,
    show_ligands: bool,
    show_interface: bool,
    show_interactions: bool,
    full_detail: bool,
    base_visible: bool,
    layers: Vec<layers::Layer>,
    pub materials: materials::Library,
    pub playback: Option<Playback>,
    pub reader: Option<Arc<serde_json::Value>>,
    native_identity: Arc<serde_json::Value>,
    secondary: Vec<crate::model::protein::SecondaryStructure>,
    viewport: [u16; 2],
}
fn native_identity(app: &App) -> serde_json::Value {
    serde_json::json!({"chains": app.protein.chains.iter().map(|c| serde_json::json!([
        c.id, c.residues.iter().map(|r| serde_json::json!([r.seq_num,r.insertion_code,r.name,
            r.atoms.iter().map(|a| a.name.clone()).collect::<Vec<_>>()])).collect::<Vec<_>>()
    ])).collect::<Vec<_>>(), "ligands":app.protein.ligands.iter().map(|l|serde_json::json!([
        l.name,l.atoms.iter().map(|a| a.name.clone()).collect::<Vec<_>>()])).collect::<Vec<_>>()})
}
impl SavedState {
    pub fn render_mode(&self) -> RenderMode {
        self.render_mode
    }
    pub fn adapt_viewport(&self, app: &mut App, viewport: Rect) {
        // Match the viewer's resize policy: preserve zoom relative to window size.
        if self.viewport[0] == 0
            || self.viewport[1] == 0
            || viewport.width == 0
            || viewport.height == 0
        {
            return;
        }
        let (fw, fh) = app.picker.font_size();
        let pixel = if app.render_mode == RenderMode::FullHD
            && app.picker.protocol_type() != ratatui_image::picker::ProtocolType::Halfblocks
            && fw > 0
            && fh > 0
        {
            [f64::from(fw), f64::from(fh)]
        } else {
            [2.0, 4.0]
        };
        let old =
            (f64::from(self.viewport[0]) * pixel[0]).min(f64::from(self.viewport[1]) * pixel[1]);
        let new = (f64::from(viewport.width) * pixel[0]).min(f64::from(viewport.height) * pixel[1]);
        app.camera.zoom *= new / old;
    }
    pub fn capture(
        app: &App,
        library: &materials::Library,
        reader: Option<&Trajectory>,
        source: &Source,
        viewport: Rect,
    ) -> Self {
        Self::capture_inner(
            app,
            library,
            reader,
            source,
            viewport,
            Arc::new(native_identity(app)),
            true,
        )
    }
    fn capture_inner(
        app: &App,
        library: &materials::Library,
        reader: Option<&Trajectory>,
        source: &Source,
        viewport: Rect,
        identity: Arc<serde_json::Value>,
        secondary: bool,
    ) -> Self {
        Self {
            version: 1,
            source: source.clone(),
            camera: app.camera.clone(),
            render_mode: app.render_mode,
            viz_mode: app.viz_mode,
            render_options: app.render_options,
            appearance: app.appearance.clone(),
            colors: app.color_scheme.clone(),
            residue_colors: app.residue_colors.clone(),
            saved_color_scheme: app.saved_color_scheme_type,
            current_chain: app.current_chain,
            follow_center: app.follow_center,
            show_box: app.show_box,
            show_ligands: app.show_ligands,
            show_interface: app.show_interface,
            show_interactions: app.show_interactions,
            full_detail: app.full_detail,
            base_visible: app.layers.base_visible,
            layers: app.layers.items.clone(),
            materials: library.clone(),
            playback: reader.map(|r| Playback {
                frame: r.frame,
                speed: r.speed,
                stride: r.stride,
                reverse: r.reverse,
                looping: r.looping,
                aligned: r.aligned,
                has_alignment: r.has_alignment,
            }),
            reader: None,
            native_identity: identity,
            secondary: if secondary {
                app.protein
                    .chains
                    .iter()
                    .flat_map(|c| c.residues.iter().map(|r| r.secondary_structure))
                    .collect()
            } else {
                Vec::new()
            },
            viewport: [viewport.width, viewport.height],
        }
    }
    /// Runtime history needs settings only; source boundaries guard native identity.
    pub fn capture_history(
        app: &App,
        library: &materials::Library,
        reader: Option<&Trajectory>,
        source: &Source,
        viewport: Rect,
    ) -> Self {
        Self::capture_inner(
            app,
            library,
            reader,
            source,
            viewport,
            Arc::new(serde_json::Value::Null),
            false,
        )
    }
    pub fn attach_history_reader(&mut self, reader: &Trajectory, state: Arc<serde_json::Value>) {
        if self.playback.is_none() {
            self.playback = Some(Playback {
                frame: reader.frame,
                speed: reader.speed,
                stride: reader.stride,
                reverse: reader.reverse,
                looping: reader.looping,
                aligned: reader.aligned,
                has_alignment: reader.has_alignment,
            });
        }
        self.reader = Some(state);
    }
    pub fn strip_calculated(&mut self) {
        self.colors.clear_calculated();
    }
    pub fn calculated_memory(&self) -> impl Iterator<Item = &Arc<crate::render::scalar::Scalar>> {
        self.colors.calculated()
    }
    pub fn history_key(
        &self,
        include_camera_angles: bool,
        include_frame: bool,
    ) -> serde_json::Value {
        // Do not serialize memberships or per-atom identity for each key/mouse event.
        let mut value = serde_json::json!({
            "camera":self.camera, "render_mode":self.render_mode,"viz_mode":self.viz_mode,
            "options":self.render_options,"appearance":self.appearance,"colors":self.colors.history_value(),
            "residue_colors":self.residue_colors,"saved_color":self.saved_color_scheme,
            "chain":self.current_chain,"follow":self.follow_center,"box":self.show_box,
            "ligands":self.show_ligands,"interface":self.show_interface,"interactions":self.show_interactions,
            "detail":self.full_detail,"base":self.base_visible,"layers":self.layers,
            "materials":self.materials,"playback":self.playback,
        });
        if let Some(appearance) = value["appearance"].as_object_mut() {
            appearance.remove("revision");
        }
        if !include_camera_angles {
            for key in ["rot_x", "rot_y", "rot_z"] {
                value["camera"].as_object_mut().unwrap().remove(key);
            }
        }
        if !include_frame && let Some(p) = value["playback"].as_object_mut() {
            p.remove("frame");
        }
        value
    }
    pub fn keep_continuous_camera(&mut self, app: &App) {
        if self.camera.is_auto_rotating() || app.camera.is_auto_rotating() {
            self.camera.rot_x = app.camera.rot_x;
            self.camera.rot_y = app.camera.rot_y;
            self.camera.rot_z = app.camera.rot_z;
        }
        if self.follow_center && app.follow_center {
            self.camera.target = app.camera.target;
        }
    }
    pub fn apply_history_visual(
        &self,
        app: &mut App,
        library: &mut materials::Library,
        reader: Option<&mut Trajectory>,
    ) -> Result<()> {
        self.apply_visual(app, library, reader, true)?;
        app.color_scheme = app.color_scheme.clone().with_calculated_from(&self.colors);
        app.layers.items = self.layers.clone();
        *library = self.materials.clone();
        Ok(())
    }
    pub fn apply_history_frame(
        &self,
        app: &mut App,
        library: &mut materials::Library,
        reader: &mut Trajectory,
        frame: &mut Frame,
    ) -> Result<()> {
        self.apply_frame(app, library, reader, frame, true)?;
        app.color_scheme = app.color_scheme.clone().with_calculated_from(&self.colors);
        app.layers.items = self.layers.clone();
        if let Some(playback) = &self.playback {
            reader.has_alignment = playback.has_alignment;
            reader.aligned = playback.aligned;
        }
        *library = self.materials.clone();
        Ok(())
    }
    fn resolved_layers(&self) -> Vec<layers::Layer> {
        self.layers
            .iter()
            .cloned()
            .map(|mut layer| {
                if layer.bond_scale.is_none() {
                    layer.bond_scale = Some(self.render_options.bond_scale / 0.8);
                }
                layer
            })
            .collect()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "Unsupported visualization state version");
        let c = &self.camera;
        ensure!(
            [
                c.rot_x,
                c.rot_y,
                c.rot_z,
                c.zoom,
                c.pan_x,
                c.pan_y,
                c.distance,
                c.rotation_speed
            ]
            .iter()
            .chain(c.target.iter())
            .all(|v| v.is_finite())
                && c.zoom > 0.0
                && c.distance > 0.0,
            "Invalid saved camera"
        );
        crate::elements::validate(&self.appearance.entities.elements)?;
        crate::elements::validate(&self.colors.element_palette())?;
        for field in self.colors.calculated() {
            field.validate()?;
        }
        self.materials.validate()?;
        ensure!(
            (0.25..=3.0).contains(&self.render_options.brightness),
            "Invalid brightness"
        );
        self.render_options.periodic_images.validate()?;
        for target in 0..4 {
            self.render_options.materials.get(target).validate()?;
        }
        ensure!(
            self.render_options.bond_scale.is_finite()
                && (0.1..=3.0).contains(&self.render_options.bond_scale),
            "Invalid bond scale"
        );
        ensure!(
            (0.1..=3.0).contains(&self.render_options.helix_width)
                && (0.1..=3.0).contains(&self.render_options.sheet_width)
                && (0.75..=4.0).contains(&self.render_options.surface_spacing),
            "Invalid geometry settings"
        );
        ensure!(
            [
                self.render_options.ion_radius_scale,
                self.render_options.ligand_radius_scale
            ]
            .iter()
            .all(|v| (0.1..=5.0).contains(v)),
            "Invalid atom radius scale"
        );
        self.render_options.silhouette.validate()?;
        ensure!(
            (0.1..=5.0).contains(&self.render_options.tube_radius_scale),
            "Invalid tube radius"
        );
        ensure!(self.layers.len() <= 16, "At most 16 representation layers");
        ensure!(
            self.colors.chain_palette() < 7,
            "Invalid saved chain palette"
        );
        let mut ids = std::collections::HashSet::new();
        for layer in &self.layers {
            ensure!(
                layer.id > 0
                    && layer.id < u64::MAX
                    && ids.insert(layer.id)
                    && layer.name.len() <= 256
                    && !layer.expression.trim().is_empty()
                    && layer.expression.len() <= 65536,
                "Invalid saved representation layer"
            );
            layer.material.validate()?;
            layer.validate_geometry()?;
        }
        if let Some(p) = &self.playback {
            ensure!(p.speed <= 10 && p.stride > 0, "Invalid playback settings");
        }
        ensure!(
            self.reader.is_some() == self.playback.is_some(),
            "Saved reader and playback must be present together"
        );
        Ok(())
    }
    pub fn read(path: &Path) -> Result<Self> {
        ensure!(
            std::fs::metadata(path)?.len() <= LIMIT,
            "Visualization state exceeds 64 MiB"
        );
        let mut saved: Self =
            serde_json::from_slice(&read_bytes(path)?).context("Read visualization state")?;
        saved.validate()?;
        let base = absolute(path)?
            .parent()
            .context("State path has no parent")?
            .to_path_buf();
        if saved.source.topology.is_relative() {
            saved.source.topology = base.join(&saved.source.topology);
        }
        for p in &mut saved.source.additional_trajectories {
            if p.is_relative() {
                *p = base.join(&*p);
            }
        }
        if let Some(p) = saved.source.trajectory.as_mut()
            && p.is_relative()
        {
            *p = base.join(&*p);
        }
        Ok(saved)
    }
    pub fn write(&self, path: &Path, relative_paths: bool, overwrite: bool) -> Result<()> {
        self.validate()?;
        let path = absolute(path)?;
        let parent = path.parent().context("State path has no parent")?;
        std::fs::create_dir_all(parent)?;
        let parent = parent.canonicalize()?;
        let mut saved = self.clone();
        if relative_paths {
            saved.source.topology = relative(&absolute(&self.source.topology)?, &parent);
            saved.source.additional_trajectories = self
                .source
                .additional_trajectories
                .iter()
                .map(|p| absolute(p).map(|p| relative(&p, &parent)))
                .collect::<Result<_>>()?;
            saved.source.trajectory = self
                .source
                .trajectory
                .as_deref()
                .map(|p| absolute(p).map(|p| relative(&p, &parent)))
                .transpose()?;
        }
        // Source paths are authoritative. The worker rebinds its paths on restore.
        // Stream compact JSON directly into gzip: never allocate a second JSON image.
        let tmp = tempfile::NamedTempFile::new_in(&parent)?;
        let mut compressed = GzEncoder::new(tmp.as_file(), Compression::default());
        serde_json::to_writer(
            LimitedWriter {
                inner: &mut compressed,
                remaining: LIMIT,
            },
            &saved,
        )?;
        compressed.finish()?;
        tmp.as_file().sync_all()?;
        if overwrite {
            tmp.persist(&path).map_err(|e| e.error)?;
        } else {
            tmp.persist_noclobber(&path).map_err(|e| e.error)?;
        }
        Ok(())
    }
    pub fn apply_visual(
        &self,
        app: &mut App,
        library: &mut materials::Library,
        reader: Option<&mut Trajectory>,
        settings: bool,
    ) -> Result<()> {
        self.validate()?;
        app.dismiss_interface();
        let residues = self.residue_colors.clone();
        let mut imported = self.materials.clone();
        for (name, material) in &library.custom {
            imported.custom.entry(name.clone()).or_insert(*material);
        }
        imported.bond_scale = self.render_options.bond_scale;
        imported.tube_radius_scale = self.render_options.tube_radius_scale;
        imported.silhouette = self.render_options.silhouette;
        imported.flat_colours = self.render_options.flat_colours;
        imported.brightness = self.render_options.brightness;
        imported.axes = self.render_options.axes;
        imported.ion_radius_scale = self.render_options.ion_radius_scale;
        imported.ligand_radius_scale = self.render_options.ligand_radius_scale;
        imported.validate()?;
        app.camera = self.camera.clone();
        app.camera.reset_tick_timer();
        app.render_mode = self.render_mode;
        app.viz_mode = self.viz_mode;
        app.render_options = self.render_options;
        app.render_options
            .periodic_images
            .set_cell(app.box_geometry);
        app.appearance = self.appearance.clone();
        app.residue_colors = residues.clone();
        app.color_scheme = if settings || self.show_interface {
            crate::render::color::ColorScheme::new(
                if self.show_interface {
                    self.saved_color_scheme
                } else {
                    self.colors.scheme_type
                },
                app.protein.residue_count(),
            )
            .with_chain_palette(self.colors.chain_palette())
            .with_property_maps_from(&self.colors)
            .with_residue_colors(residues)
            .with_entity_colors(app.appearance.entities.clone())
        } else {
            self.colors.clone()
        };
        if settings {
            app.color_scheme.clear_calculated();
        }
        app.saved_color_scheme_type = self.saved_color_scheme;
        app.current_chain = self
            .current_chain
            .min(app.protein.chains.len().saturating_sub(1));
        app.follow_center = self.follow_center;
        app.show_box = self.show_box;
        app.show_ligands = self.show_ligands;
        app.full_detail = self.full_detail;
        app.layers.base_visible = self.base_visible;
        app.layers.items = self.resolved_layers();
        app.layers.revision = app.layers.revision.wrapping_add(1);
        *library = imported;
        app.invalidate_trajectory_caches();
        if !settings {
            for (residue, secondary) in app
                .protein
                .chains
                .iter_mut()
                .flat_map(|c| &mut c.residues)
                .zip(&self.secondary)
            {
                residue.secondary_structure = *secondary;
            }
            app.secondary_dirty = false;
        }
        app.needs_clear = true;
        if let (Some(reader), Some(p)) = (reader, &self.playback) {
            reader.speed = p.speed;
            reader.stride = p.stride;
            reader.reverse = p.reverse;
            reader.looping = p.looping;
            reader.playing = false;
            if !settings {
                reader.aligned = p.aligned;
                reader.has_alignment = p.has_alignment;
            }
        }
        // Interface caches are derived from this frame, never restored as evidence.
        if self.show_interface {
            app.request_interface(self.show_interactions);
        }
        Ok(())
    }
    pub fn apply_native(
        &self,
        app: &mut App,
        library: &mut materials::Library,
        reader: Option<&mut Trajectory>,
        settings: bool,
    ) -> Result<()> {
        ensure!(
            settings || *self.native_identity == native_identity(app),
            "Different atom identities; use Apply settings or Reopen saved files"
        );
        ensure!(
            self.layers.is_empty(),
            "Saved layers need the selection backend"
        );
        ensure!(
            settings || self.secondary.len() == app.protein.residue_count(),
            "Saved residue assignments do not match this structure"
        );
        self.apply_visual(app, library, reader, settings)
    }
    pub fn apply_frame(
        &self,
        app: &mut App,
        library: &mut materials::Library,
        reader: &mut Trajectory,
        frame: &mut Frame,
        settings: bool,
    ) -> Result<()> {
        let top = frame
            .topology
            .as_ref()
            .context("State response has no topology")?;
        let (mut protein, mapping) = top.protein()?;
        crate::trajectory::apply_coordinates(&mut protein, &mapping, frame)?;
        let mut layers = layers::State {
            base_visible: self.base_visible,
            items: self.resolved_layers(),
            ..Default::default()
        };
        layers.update(&frame.layer_masks, &top.bonds, &mapping)?;
        self.validate()?;
        let mut imported = self.materials.clone();
        for (name, material) in &library.custom {
            imported.custom.entry(name.clone()).or_insert(*material);
        }
        imported.bond_scale = self.render_options.bond_scale;
        imported.tube_radius_scale = self.render_options.tube_radius_scale;
        imported.silhouette = self.render_options.silhouette;
        imported.ion_radius_scale = self.render_options.ion_radius_scale;
        imported.ligand_radius_scale = self.render_options.ligand_radius_scale;
        imported.validate()?;
        app.replace_visible_atoms(protein);
        reader.mapping = mapping;
        reader.topology = frame.topology.take().unwrap();
        app.layers = layers;
        app.set_periodic_box(frame.display_box);
        self.apply_visual(app, library, Some(reader), settings)
    }
}

pub enum Action {
    Save(PathBuf, bool),
    Load(PathBuf, bool),
    Reopen(PathBuf),
    Duplicate(PathBuf, PathBuf),
}
struct PendingLoad {
    saved: SavedState,
    settings: bool,
    sent: bool,
}
pub struct Manager {
    pub open: bool,
    files: Vec<PathBuf>,
    finder: Option<crate::fuzzy::Finder>,
    selected: usize,
    edit: Option<String>,
    cursor: crate::text_input::Cursor,
    edit_action: u8,
    copy_source: Option<PathBuf>,
    relative_paths: bool,
    overwrite: bool,
    pub message: String,
    pending_save: Option<(PathBuf, SavedState, bool)>,
    pending_load: Option<PendingLoad>,
    write_rx: Option<mpsc::Receiver<Result<PathBuf, String>>>,
    restore_viewport: Rect,
    pub reopen: Option<PathBuf>,
}
impl Default for Manager {
    fn default() -> Self {
        Self {
            open: false,
            files: Vec::new(),
            finder: None,
            selected: 0,
            edit: None,
            cursor: Default::default(),
            edit_action: 0,
            copy_source: None,
            relative_paths: true,
            overwrite: false,
            message: String::new(),
            pending_save: None,
            pending_load: None,
            write_rx: None,
            restore_viewport: Rect::default(),
            reopen: None,
        }
    }
}
impl Manager {
    pub fn open(&mut self, reader: Option<&mut Trajectory>) -> Result<()> {
        if let Some(r) = reader {
            ensure!(!r.is_busy(), "Wait for the frame/selection to finish");
            r.playing = false;
        }
        self.open = true;
        self.message.clear();
        self.refresh();
        Ok(())
    }
    fn refresh(&mut self) {
        self.files = std::fs::read_dir(crate::branding::views_directory())
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| {
                let name = p.to_string_lossy();
                name.ends_with(SUFFIX) || name.ends_with(LEGACY_SUFFIX)
            })
            .collect();
        self.files.sort();
        let backup = crate::backup::state_path();
        if backup.is_file() {
            self.files.insert(0, backup);
        }
        self.selected = self.selected.min(self.files.len());
    }
    pub fn busy(&self) -> bool {
        self.pending_save.is_some() || self.pending_load.is_some() || self.write_rx.is_some()
    }
    pub fn text_entry(&self) -> bool {
        self.finder.is_some() || self.edit.is_some()
    }
    pub fn handle(&mut self, key: KeyEvent) -> Option<Action> {
        if self.edit.is_none() {
            self.cursor.reset();
        }
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice {
                    self.selected = i.min(self.files.len());
                }
                self.finder = None;
            }
            return None;
        }
        if self.open && !self.busy() && self.edit.is_none() && crate::shortcuts::ctrl(key, 'f') {
            let labels = std::iter::once("+ Save new version".into())
                .chain(self.files.iter().map(|p| {
                    if *p == crate::backup::state_path() {
                        "Latest automatic backup".into()
                    } else {
                        p.file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned()
                    }
                }))
                .collect();
            self.finder = Some(crate::fuzzy::Finder::new("saved views", labels));
            return None;
        }
        if !self.open {
            return None;
        }
        if self.busy() {
            if key.code == KeyCode::Esc {
                self.open = false;
            }
            return None;
        }
        let key = if self.edit.is_some() {
            crate::shortcuts::form_key(key)
        } else {
            crate::shortcuts::list_key(key)?
        };
        if let Some(text) = self.edit.as_mut() {
            if let Some(changed) = self.cursor.handle(text, key, 4096, |_| true) {
                if changed {
                    self.overwrite = false;
                }
                return None;
            }
            match key.code {
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    text.clear();
                    self.overwrite = false;
                }
                KeyCode::Esc => {
                    self.edit = None;
                    self.overwrite = false;
                }
                KeyCode::Backspace => {
                    text.pop();
                    self.overwrite = false;
                }
                KeyCode::Enter => {
                    if text.trim().is_empty() {
                        self.message = "Enter a version name or state-file path".into();
                        return None;
                    }
                    let mut path = PathBuf::from(text.trim());
                    if path.components().count() == 1
                        && (matches!(self.edit_action, 0 | 4) || !path.exists())
                    {
                        path = crate::branding::views_directory().join(path);
                    }
                    if !path.to_string_lossy().ends_with(SUFFIX)
                        && (matches!(self.edit_action, 0 | 4) || !path.exists())
                    {
                        path.set_file_name(format!(
                            "{}{}",
                            path.file_name()?.to_string_lossy(),
                            if path.to_string_lossy().ends_with(LEGACY_SUFFIX) {
                                ".gz"
                            } else {
                                SUFFIX
                            }
                        ));
                    }
                    if self.edit_action == 4 {
                        if path.exists() {
                            self.message = "Choose a new name for the copied version".into();
                            return None;
                        }
                        return Some(Action::Duplicate(self.copy_source.clone()?, path));
                    }
                    if self.edit_action != 0 {
                        return Some(match self.edit_action {
                            1 => Action::Load(path, false),
                            2 => Action::Load(path, true),
                            _ => Action::Reopen(path),
                        });
                    }
                    if path.exists() && !self.overwrite {
                        self.overwrite = true;
                        self.message = "File exists. Enter again to replace; Esc cancels.".into();
                        return None;
                    }
                    return Some(Action::Save(path, self.overwrite));
                }
                KeyCode::Char(c)
                    if !c.is_control()
                        && !key.modifiers.intersects(
                            KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER,
                        )
                        && text.len() < 4096 =>
                {
                    text.push(c);
                    self.overwrite = false;
                }
                _ => {}
            }
            return None;
        }
        match key.code {
            KeyCode::Home => self.selected = 0,
            KeyCode::End => self.selected = self.files.len(),
            KeyCode::Esc => self.open = false,
            KeyCode::Up => {
                self.selected = crate::ui::cycle_selection(self.selected, self.files.len() + 1, -1)
            }
            KeyCode::Down => {
                self.selected = crate::ui::cycle_selection(self.selected, self.files.len() + 1, 1)
            }
            KeyCode::Char('d') if self.selected > 0 => {
                let source = self.files.get(self.selected - 1)?.clone();
                let file = source.file_name()?.to_string_lossy();
                let base = file
                    .strip_suffix(SUFFIX)
                    .or_else(|| file.strip_suffix(LEGACY_SUFFIX))
                    .unwrap_or(&file);
                let name = crate::ui::copy_name(base, |name| {
                    crate::branding::views_directory()
                        .join(format!("{name}{SUFFIX}"))
                        .exists()
                });
                self.edit = Some(name);
                self.edit_action = 4;
                self.copy_source = Some(source);
                self.message =
                    "Copy saved version: edit the name, Enter saves. Ctrl+U clears.".into();
            }
            KeyCode::Char('p') => self.relative_paths = !self.relative_paths,
            KeyCode::Char('r') => self.relative_paths = true,
            KeyCode::Char('s') if self.selected > 0 => {
                self.edit_action = 0;
                self.edit = Some(
                    self.files
                        .get(self.selected - 1)?
                        .to_string_lossy()
                        .into_owned(),
                );
                self.overwrite = false;
                self.message = "Save current view over this version. Enter checks the destination; Esc cancels.".into();
            }
            KeyCode::Char('n') => {
                self.edit_action = 0;
                self.edit = Some(String::new());
                self.message = "Name this version (or enter an absolute/relative path)".into();
            }
            KeyCode::Char('o') if self.selected > 0 => {
                return self
                    .files
                    .get(self.selected - 1)
                    .cloned()
                    .map(|p| Action::Load(p, false));
            }
            KeyCode::Char('o') => {
                self.edit_action = 1;
                self.edit = Some(String::new());
                self.message = "Path to an existing state file".into();
            }
            KeyCode::Char('a') if self.selected == 0 => {
                self.edit_action = 2;
                self.edit = Some(String::new());
                self.message = "State file to apply to current files/frame".into();
            }
            KeyCode::Char('O') if self.selected == 0 => {
                self.edit_action = 3;
                self.edit = Some(String::new());
                self.message = "State file whose topology/trajectory should reopen".into();
            }
            KeyCode::Char('a') if self.selected > 0 => {
                return self
                    .files
                    .get(self.selected - 1)
                    .cloned()
                    .map(|p| Action::Load(p, true));
            }
            KeyCode::Char('O') if self.selected > 0 => {
                return self
                    .files
                    .get(self.selected - 1)
                    .cloned()
                    .map(Action::Reopen);
            }
            _ => {}
        }
        None
    }
    pub fn paths_relative(&mut self, relative: bool) {
        self.relative_paths = relative;
    }
    pub fn execute(
        &mut self,
        action: Action,
        app: &mut App,
        library: &mut materials::Library,
        trajectory: &mut Option<Trajectory>,
        source: &Source,
        viewport: Rect,
    ) -> Result<bool> {
        match action {
            Action::Save(path, overwrite) => {
                source.check_files()?;
                let saved =
                    SavedState::capture(app, library, trajectory.as_ref(), source, viewport);
                if let Some(reader) = trajectory.as_mut() {
                    reader.capture_state()?;
                    self.pending_save = Some((path, saved, overwrite));
                    self.message = "Saving current view and exact atom memberships…".into();
                } else {
                    self.start_write(path, saved, overwrite)?;
                }
            }
            Action::Load(path, settings) => {
                ensure!(
                    !source.topology.as_os_str().is_empty(),
                    "No molecule loaded; use Shift+O to reopen the saved files"
                );
                self.restore_viewport = viewport;
                let saved = SavedState::read(&path)?;
                let mut imported = saved.materials.clone();
                for (name, material) in &library.custom {
                    imported.custom.entry(name.clone()).or_insert(*material);
                }
                imported.bond_scale = saved.render_options.bond_scale;
                imported.tube_radius_scale = saved.render_options.tube_radius_scale;
                imported.silhouette = saved.render_options.silhouette;
                imported.flat_colours = saved.render_options.flat_colours;
                imported.brightness = saved.render_options.brightness;
                imported.axes = saved.render_options.axes;
                imported.ion_radius_scale = saved.render_options.ion_radius_scale;
                imported.ligand_radius_scale = saved.render_options.ligand_radius_scale;
                imported.validate()?;
                if saved.reader.is_none() {
                    saved.apply_native(app, library, trajectory.as_mut(), settings)?;
                    saved.adapt_viewport(app, viewport);
                    self.message = "View restored".into();
                    self.edit = None;
                } else {
                    self.pending_load = Some(PendingLoad {
                        saved,
                        settings,
                        sent: false,
                    });
                    self.message = "Restoring view…".into();
                    return Ok(trajectory.is_none());
                }
            }
            Action::Duplicate(source, path) => {
                let saved = SavedState::read(&source)?;
                self.start_write(path, saved, false)?;
            }
            Action::Reopen(path) => {
                SavedState::read(&path)?.source.check_files()?;
                self.reopen = Some(absolute(&path)?);
                app.should_quit = true;
            }
        }
        Ok(false)
    }
    fn start_write(&mut self, path: PathBuf, saved: SavedState, overwrite: bool) -> Result<()> {
        ensure!(
            self.write_rx.is_none(),
            "A visualization is already being saved"
        );
        let relative = self.relative_paths;
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("view-save".into())
            .spawn(move || {
                let result = saved
                    .write(&path, relative, overwrite)
                    .map(|()| path)
                    .map_err(|e| format!("{e:#}"));
                let _ = tx.send(result);
            })?;
        self.write_rx = Some(rx);
        self.message = "Compressing and saving view…".into();
        Ok(())
    }
    pub fn poll(&mut self, trajectory: &mut Option<Trajectory>) -> bool {
        let mut changed = false;
        if let Some(result) = self.write_rx.as_ref().map(|rx| rx.try_recv()) {
            match result {
                Ok(result) => {
                    self.write_rx = None;
                    match result {
                        Ok(path) => {
                            self.message = format!("Saved {}", path.display());
                            self.edit = None;
                            self.refresh();
                        }
                        Err(error) => self.message = error,
                    }
                    changed = true;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.write_rx = None;
                    self.message =
                        "View save worker stopped; the previous file is unchanged".into();
                    changed = true;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if let Some(reader) = trajectory.as_mut() {
            if let Some(error) = reader.error.as_ref()
                && self.busy()
            {
                self.message = error.clone();
                self.pending_save = None;
                self.pending_load = None;
            }
            if let Some(pending) = self.pending_load.as_mut()
                && !pending.sent
                && !reader.is_busy()
            {
                let p = pending.saved.playback.as_ref().unwrap();
                let target = if pending.settings {
                    reader.frame
                } else {
                    p.frame
                };
                let aligned = if pending.settings {
                    reader.aligned
                } else {
                    p.aligned
                };
                match reader.restore_state(
                    pending.saved.reader.clone().unwrap(),
                    pending.settings,
                    target,
                    aligned,
                ) {
                    Ok(()) => pending.sent = true,
                    Err(e) => {
                        self.message = e.to_string();
                        self.pending_load = None;
                    }
                }
            }
        }
        changed
    }
    pub fn on_frame(
        &mut self,
        app: &mut App,
        library: &mut materials::Library,
        reader: &mut Trajectory,
        frame: &mut Frame,
    ) -> Result<bool> {
        if let Some(state) = frame.reader_state.take()
            && let Some((path, mut saved, overwrite)) = self.pending_save.take()
        {
            saved.reader = Some(Arc::new(state));
            self.start_write(path, saved, overwrite)?;
            // A capture is a read of the displayed frame, not a scene change.
            return Ok(true);
        }
        if frame.restored_state
            && let Some(pending) = self.pending_load.take()
        {
            pending
                .saved
                .apply_frame(app, library, reader, frame, pending.settings)?;
            pending.saved.adapt_viewport(app, self.restore_viewport);
            self.edit = None;
            self.message = if pending.settings {
                "Settings applied; current files and frame retained"
            } else {
                "Exact view restored at its saved frame"
            }
            .into();
            return Ok(true);
        }
        Ok(false)
    }
    pub fn fail(&mut self, error: String) {
        self.message = error;
        self.pending_load = None;
        self.pending_save = None;
    }
    pub fn render(&self, frame: &mut TerminalFrame) {
        if let Some(finder) = &self.finder {
            finder.render(frame);
            return;
        }
        if !self.open {
            return;
        }
        let whole = frame.area();
        let width = whole.width.min(100);
        let area = crate::ui::layout::content_panel(whole, width, self.files.len() + 17);
        let height = area.height;
        if width < 25 || height < 10 {
            return;
        }
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Saved visualization versions ")
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let rows = usize::from(inner.height.saturating_sub(14));
        let start = self.selected.saturating_sub(rows);
        let mut lines = vec![
            Line::raw("Camera, frame, representations, colours, groups and materials"),
            Line::raw(""),
        ];
        if start == 0 {
            lines.push(Line::styled(
                format!(
                    "{} + Save new version…",
                    if self.selected == 0 { ">" } else { " " }
                ),
                Style::default().fg(Color::Cyan),
            ));
        }
        for (i, path) in self
            .files
            .iter()
            .enumerate()
            .skip(start.saturating_sub(1))
            .take(rows)
        {
            lines.push(Line::styled(
                format!(
                    "{} {}",
                    if self.selected == i + 1 { ">" } else { " " },
                    if *path == crate::backup::state_path() {
                        std::borrow::Cow::Borrowed("Latest automatic backup")
                    } else {
                        path.file_name().unwrap_or_default().to_string_lossy()
                    }
                ),
                Style::default().fg(if self.selected == i + 1 {
                    Color::Cyan
                } else {
                    Color::White
                }),
            ));
        }
        lines.push(Line::raw(""));
        if let Some(text) = &self.edit {
            lines.push(
                self.cursor
                    .line("Name / path: ", text, "", width.saturating_sub(2))
                    .style(Style::default().fg(Color::Cyan)),
            );
            lines.push(Line::raw(""));
        }
        lines.extend([
            Line::raw(format!(
                "p: file paths {} (Ctrl+R: reset to relative)",
                if self.relative_paths {
                    "relative to the state file"
                } else {
                    "absolute"
                }
            )),
            Line::raw(""),
            Line::raw("Ctrl+O: load view   a: apply settings to current files/frame"),
            Line::raw("Shift+O: reopen files"),
            Line::raw(""),
            Line::raw("Ctrl+N: new   Ctrl+S: save over selected   Ctrl+D: duplicate   Esc: close"),
            Line::raw(""),
            Line::raw(self.message.clone()),
        ]);
        frame.render_widget(Paragraph::new(lines), inner);
    }
}
