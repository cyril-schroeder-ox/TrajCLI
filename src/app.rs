use ratatui_image::picker::Picker;

use crate::model::interface::{InterfaceAnalysis, analyze_scene};
use crate::model::protein::Protein;
use crate::model::selection::ResidueColorOverrides;
use crate::render::camera::Camera;
use crate::render::color::{ColorScheme, ColorSchemeType};
use crate::render::ribbon::RibbonTriangle;

/// Structures with more residues than this threshold trigger performance
/// optimizations (background interface analysis, backbone default, reduced LOD).
pub const LARGE_STRUCTURE_THRESHOLD: usize = 5000;

/// Visualization mode
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum VizMode {
    Backbone,
    Cartoon,
    Wireframe,
    Surface,
    Tube,
    VmdCartoon,
}

impl VizMode {
    pub fn uses_mesh(self) -> bool {
        matches!(
            self,
            Self::Cartoon | Self::Surface | Self::Tube | Self::VmdCartoon
        )
    }

    pub fn ribbon_style(self) -> crate::render::ribbon::BackboneStyle {
        use crate::render::ribbon::BackboneStyle;
        match self {
            Self::Tube => BackboneStyle::Tube,
            Self::VmdCartoon => BackboneStyle::Cartoon,
            _ => BackboneStyle::NewCartoon,
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Backbone => Self::Tube,
            Self::Cartoon => Self::Wireframe,
            Self::Wireframe => Self::Surface,
            Self::Surface => Self::Backbone,
            Self::Tube => Self::VmdCartoon,
            Self::VmdCartoon => Self::Cartoon,
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Backbone => "Backbone",
            Self::Cartoon => "NewCartoon",
            Self::Wireframe => "Wireframe",
            Self::Surface => "Surface",
            Self::Tube => "Tube",
            Self::VmdCartoon => "Cartoon",
        }
    }
}

/// Rendering mode for the 3D viewport
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum RenderMode {
    /// Colored ASCII density characters, no Braille glyphs.
    Ascii,
    /// Standard Unicode Braille dots: 2x4 positions per terminal cell.
    Braille,
    /// A 3x5 dotted grid; requires the TrajCLI Geometry Fine Dots font.
    FineDots,
    /// Solid 2x4 octants; requires a font supporting Unicode 16 octants.
    Octant,
    /// Solid Unicode quadrants, without Braille's gaps between dot rows.
    #[serde(alias = "Blocks")]
    Quadrant,
    /// HD-quality colored braille via software rasterizer (Lambert shading,
    /// z-buffer, depth fog).  Fast everywhere including SSH.
    HalfBlock,
    /// Full pixel graphics via Sixel/Kitty/iTerm2 - best quality, high bandwidth
    FullHD,
}

impl RenderMode {
    pub fn name(&self) -> &str {
        match self {
            Self::Ascii => "ASCII",
            Self::Braille => "Braille",
            Self::FineDots => "FineDots",
            Self::Octant => "Octant",
            Self::Quadrant => "Quadrant",
            Self::HalfBlock => "HD",
            Self::FullHD => "FullHD",
        }
    }
}

/// Whether the terminal session is local or over SSH.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ConnectionType {
    Local,
    Ssh,
}

impl ConnectionType {
    /// Detect whether the current session is running over SSH.
    ///
    /// This checks the `SSH_CLIENT`, `SSH_TTY`, and `SSH_CONNECTION`
    /// environment variables. Note that this can produce false positives
    /// in containers, CI environments, or VS Code Remote sessions where
    /// these variables may be inherited. Graphics capabilities are queried
    /// independently; this flag only controls the SSH bandwidth notice.
    pub fn detect() -> Self {
        if std::env::var("SSH_CLIENT").is_ok()
            || std::env::var("SSH_TTY").is_ok()
            || std::env::var("SSH_CONNECTION").is_ok()
        {
            Self::Ssh
        } else {
            Self::Local
        }
    }
}

/// Configuration bundle for [`App::new`], replacing individual parameters
/// to avoid too_many_arguments.
pub struct AppConfig {
    pub analysis_box: Option<crate::periodic::BoxCorners>,
    pub render_mode: RenderMode,
    pub viz_mode: VizMode,
    pub user_explicit_mode: bool,
    pub color_override: Option<ColorSchemeType>,
    pub residue_colors: ResidueColorOverrides,
}

/// Main application state
pub struct App {
    pub render_options: crate::render::hd::RenderOptions,
    pub protein: Protein,
    pub appearance: crate::appearance::Appearance,
    pub box_geometry: Option<crate::periodic::BoxCorners>,
    pub show_box: bool,
    pub follow_center: bool,
    pub trajectory_mode: bool,
    pub analysis_error: Option<String>,
    pub interface_requested: bool,
    interactions_requested: bool,
    analysis_cell: Option<crate::periodic::Cell>,
    pub secondary_dirty: bool,
    pub camera: Camera,
    pub color_scheme: ColorScheme,
    potential_cache: crate::render::color::FieldCache,
    pub viz_mode: VizMode,
    pub current_chain: usize,
    pub render_mode: RenderMode,
    pub show_help: bool,
    /// Session-only molecule view; explicit menus can still be opened.
    pub hide_text: bool,
    pub show_ligands: bool,
    pub show_interface: bool,
    pub show_interactions: bool,
    pub interface_analysis: InterfaceAnalysis,
    pub should_quit: bool,
    /// Whether the B-factor column likely contains pLDDT confidence scores.
    pub has_plddt: bool,
    /// Cached ribbon mesh — regenerated only when color scheme changes.
    pub mesh_cache: Vec<RibbonTriangle>,
    mesh_dirty: bool,
    mesh_lod: Option<crate::render::ribbon::RibbonLod>,
    surface_cache: Vec<RibbonTriangle>,
    surface_key: Option<[u64; 7]>,
    pub layers: crate::layers::State,
    layer_mesh_cache: Vec<RibbonTriangle>,
    layer_mesh_key: Option<[u64; 11]>,
    pub full_detail: bool,
    pub geometry_error: Option<String>,
    /// ratatui-image protocol picker for Sixel/Kitty/iTerm2 graphics.
    pub picker: Picker,
    /// Detected connection type (local vs SSH).
    pub connection_type: ConnectionType,
    /// Temporary warning when user enters FullHD over SSH.
    pub ssh_hd_warning: bool,
    /// Countdown frames to auto-dismiss the SSH HD warning (~90 frames = 3 seconds at 30fps).
    pub ssh_hd_warning_frames: u8,
    /// Set to `true` after a render-mode switch so the main loop can call
    /// `terminal.clear()` before the next draw, forcing ratatui to redraw
    /// every cell and preventing stale content from the previous mode.
    pub needs_clear: bool,
    /// Saved color scheme type to restore when leaving interface mode.
    /// When interface mode is active, we display Interface colors but
    /// preserve the user's chosen scheme so it can be restored on exit.
    pub(crate) saved_color_scheme_type: ColorSchemeType,
    pub(crate) residue_colors: ResidueColorOverrides,
    /// Whether interface analysis has been computed. For large structures
    /// (> LARGE_STRUCTURE_THRESHOLD residues), computation starts on a
    /// background thread at startup and completes before the user needs it.
    /// If the user requests interface mode before computation completes,
    /// the toggle is a no-op until the next frame.
    pub(crate) interface_computed: bool,
    /// Receiver for background interface analysis (large structures only).
    interface_worker: crate::analysis_worker::Worker,
    /// Cached result of `total_residues > LARGE_STRUCTURE_THRESHOLD`, set once
    /// in `App::new` to avoid per-frame O(n) `residue_count()` calls.
    pub is_large: bool,
}

impl App {
    pub fn new(
        mut protein: Protein,
        config: AppConfig,
        term_cols: u16,
        term_rows: u16,
        picker: Picker,
        trajectory_mode: bool,
    ) -> Self {
        let AppConfig {
            analysis_box,
            render_mode,
            viz_mode,
            user_explicit_mode,
            color_override,
            residue_colors,
        } = config;
        if !trajectory_mode {
            protein.center();
        }
        // If user explicitly requested pLDDT via CLI, trust that even if
        // the heuristic disagrees.
        let has_plddt = protein.has_plddt() || color_override == Some(ColorSchemeType::Plddt);
        let total_residues = protein.residue_count();
        let radius = protein.bounding_radius().max(1.0);

        let viewport =
            crate::ui::layout::screen(ratatui::layout::Rect::new(0, 0, term_cols, term_rows))[1];
        let vp_rows = f64::from(viewport.height.max(1));
        let vp_cols = f64::from(viewport.width.max(1));
        let (font_w, font_h) = picker.font_size();

        let auto_zoom = match render_mode {
            RenderMode::FullHD => {
                let proto = picker.protocol_type();
                let (px_w, px_h) = if proto != ratatui_image::picker::ProtocolType::Halfblocks
                    && font_w > 0
                    && font_h > 0
                {
                    (vp_cols * font_w as f64, vp_rows * font_h as f64)
                } else {
                    // Fallback to braille-like resolution
                    (vp_cols * 2.0, vp_rows * 4.0)
                };
                0.9 * px_w.min(px_h) / (2.0 * radius)
            }
            RenderMode::Ascii | RenderMode::Quadrant | RenderMode::HalfBlock => {
                let px_w = vp_cols * 2.0;
                let px_h = vp_rows * 4.0;
                0.9 * px_w.min(px_h) / (2.0 * radius)
            }
            RenderMode::Braille | RenderMode::FineDots | RenderMode::Octant => {
                let px_w = vp_cols * 2.0;
                let px_h = vp_rows * 4.0;
                0.9 * px_w.min(px_h) / (2.0 * radius)
            }
        };
        let mut camera = Camera::default();
        camera.zoom = auto_zoom;

        let is_large = total_residues > LARGE_STRUCTURE_THRESHOLD;
        let validation = analysis_box
            .as_ref()
            .map(crate::periodic::Cell::from_corners)
            .transpose();
        let analysis_error = validation.as_ref().err().map(ToString::to_string);
        let analysis_cell = validation.ok().flatten();

        let mut interface_worker = crate::analysis_worker::Worker::new();
        if is_large && !trajectory_mode && analysis_error.is_none() {
            interface_worker.request(&protein, analysis_cell.clone());
        }

        let (interface_analysis, interface_computed) =
            if is_large || trajectory_mode || analysis_error.is_some() {
                let empty = InterfaceAnalysis {
                    contacts: Vec::new(),
                    interface_residues: std::collections::HashSet::new(),
                    chain_interface_counts: vec![0; protein.chains.len()],
                    total_interface_residues: 0,
                    binding_pockets: None,
                    interactions: Vec::new(),
                };
                (empty, false)
            } else {
                let ia = analyze_scene(&protein, 4.5, analysis_cell.as_ref());
                (ia, true)
            };

        // For large structures, default to Backbone mode for instant
        // interactivity — but only if the user didn't explicitly choose a mode.
        let viz_mode = if is_large && !user_explicit_mode && viz_mode == VizMode::Cartoon {
            VizMode::Backbone
        } else {
            viz_mode
        };

        let initial_scheme = color_override.unwrap_or(if has_plddt {
            ColorSchemeType::Plddt
        } else {
            ColorSchemeType::Structure
        });
        let color_scheme = ColorScheme::new(initial_scheme, total_residues)
            .with_map_defaults()
            .with_residue_colors(residue_colors.clone());
        // Only build ribbon mesh eagerly if we're actually in Cartoon mode.
        // For Backbone/Wireframe, defer until the user switches to Cartoon.
        let (mesh_cache, mesh_dirty) = (Vec::new(), true);

        let connection_type = ConnectionType::detect();

        Self {
            render_options: Default::default(),
            appearance: crate::appearance::Appearance::default(),
            box_geometry: analysis_box,
            show_box: false,
            follow_center: false,
            protein,
            trajectory_mode,
            analysis_cell,
            analysis_error,
            interface_requested: false,
            interactions_requested: false,
            secondary_dirty: false,
            camera,
            color_scheme,
            potential_cache: Default::default(),
            viz_mode,
            current_chain: 0,
            render_mode,
            show_help: false,
            hide_text: false,
            show_ligands: true,
            show_interface: false,
            show_interactions: false,
            interface_analysis,
            should_quit: false,
            has_plddt,
            mesh_cache,
            mesh_dirty,
            mesh_lod: None,
            surface_cache: Vec::new(),
            surface_key: None,
            layers: Default::default(),
            layer_mesh_cache: Vec::new(),
            layer_mesh_key: None,
            full_detail: false,
            geometry_error: None,
            picker,
            connection_type,
            ssh_hd_warning: false,
            ssh_hd_warning_frames: 0,
            needs_clear: false,
            saved_color_scheme_type: initial_scheme,
            residue_colors,
            interface_computed,
            interface_worker,
            is_large,
        }
    }

    pub fn set_appearance_color(
        &mut self,
        target: &crate::appearance::Target,
        color: Option<[u8; 3]>,
    ) {
        let previous = self.appearance.revision;
        self.appearance.set(target, color);
        if self.appearance.revision != previous {
            self.color_scheme = self
                .color_scheme
                .clone()
                .with_entity_colors(self.appearance.entities.clone());
            self.mesh_dirty = true;
        }
    }

    pub fn replace_visible_atoms(&mut self, mut protein: Protein) {
        protein.name = self.protein.name.clone();
        self.has_plddt |= protein.has_plddt();
        self.protein = protein;
        self.current_chain = self
            .current_chain
            .min(self.protein.chains.len().saturating_sub(1));
        let scheme = if self.color_scheme.scheme_type == ColorSchemeType::Interface {
            self.saved_color_scheme_type
        } else {
            self.color_scheme.scheme_type
        };
        self.color_scheme = ColorScheme::new(scheme, self.protein.residue_count())
            .with_residue_colors(self.residue_colors.clone())
            .with_entity_colors(self.appearance.entities.clone())
            .with_chain_palette(self.color_scheme.chain_palette())
            .with_property_maps_from(&self.color_scheme);
        self.follow_center = false;
        self.show_ligands = true;
        self.invalidate_trajectory_caches();
    }

    pub fn invalidate_trajectory_caches(&mut self) {
        // Coordinates, source charges or loaded membership may have changed.
        // Captured export scenes keep their own immutable Arc until completion.
        self.potential_cache = Default::default();
        self.color_scheme.set_field_cache(None);
        self.interface_requested = false;
        self.interactions_requested = false;
        if self.show_interface {
            self.toggle_interface();
        }
        self.secondary_dirty = true;
        self.mesh_dirty = true;
        self.mesh_cache.clear();
        // Dropping the receiver prevents an old frame's background result from
        // replacing the current frame. Static Cartesian contacts are not PBC-safe.
        self.interface_worker.cancel();
        self.interface_computed = false;
        self.show_interface = false;
        self.show_interactions = false;
        self.interface_analysis.contacts.clear();
        self.interface_analysis.interface_residues.clear();
        self.interface_analysis.chain_interface_counts.fill(0);
        self.interface_analysis.total_interface_residues = 0;
        self.interface_analysis.binding_pockets = None;
        self.interface_analysis.interactions.clear();
    }

    pub fn set_colormap(&mut self, map: Option<crate::colours::Map>) {
        self.interface_requested = false;
        if self.show_interface {
            self.toggle_interface();
        }
        self.color_scheme = self.color_scheme.clone().with_colormap(map);
        self.mesh_dirty = true;
    }

    pub fn cycle_chain_palette(&mut self) {
        let palette = self.color_scheme.chain_palette() + 1;
        self.show_interface = false;
        self.show_interactions = false;
        self.saved_color_scheme_type = ColorSchemeType::Chain;
        self.color_scheme = ColorScheme::new(ColorSchemeType::Chain, self.protein.residue_count())
            .with_residue_colors(self.residue_colors.clone())
            .with_entity_colors(self.appearance.entities.clone())
            .with_chain_palette(palette)
            .with_property_maps_from(&self.color_scheme);
        self.mesh_dirty = true;
    }

    pub fn set_color_scheme(&mut self, scheme: ColorSchemeType) {
        self.color_scheme = ColorScheme::new(scheme, self.protein.residue_count())
            .with_residue_colors(self.residue_colors.clone())
            .with_entity_colors(self.appearance.entities.clone())
            .with_chain_palette(self.color_scheme.chain_palette())
            .with_property_maps_from(&self.color_scheme);
        self.saved_color_scheme_type = scheme;
        self.mesh_dirty = true;
    }

    pub fn cycle_color(&mut self) {
        if self.show_interface {
            // While interface mode is active, cycle the saved scheme so the
            // user's preference is tracked, but keep displaying Interface colors.
            self.saved_color_scheme_type = self.saved_color_scheme_type.next(self.has_plddt);
        } else {
            let next = self.color_scheme.scheme_type.next(self.has_plddt);
            self.color_scheme = ColorScheme::new(next, self.protein.residue_count())
                .with_residue_colors(self.residue_colors.clone())
                .with_entity_colors(self.appearance.entities.clone())
                .with_chain_palette(self.color_scheme.chain_palette())
                .with_property_maps_from(&self.color_scheme);
            self.mesh_dirty = true;
        }
    }

    /// Poll the background interface analysis thread (non-blocking).
    /// Called each frame so results are absorbed as soon as they're ready.
    /// Analyse a frozen current frame off the UI thread. The caller pauses
    /// trajectory playback first; frame/selection changes discard this receiver.
    pub fn request_interface(&mut self, interactions: bool) {
        if self.analysis_error.is_some() {
            return;
        }
        if self.show_interface {
            if interactions {
                self.toggle_interactions();
            } else {
                self.toggle_interface();
            }
            return;
        }
        if self.interface_requested {
            self.interface_requested = false;
            self.interface_worker.cancel();
            return;
        }
        self.interface_requested = true;
        self.interactions_requested = interactions;
        if !self.interface_computed && !self.interface_worker.busy() {
            self.interface_worker
                .request(&self.protein, self.analysis_cell.clone());
        }
        self.poll_background_interface();
    }

    pub fn poll_background_interface(&mut self) {
        if self.interface_computed {
            self.activate_requested_interface();
            return;
        }
        if let Some(result) = self.interface_worker.poll() {
            match result {
                Ok(ia) => {
                    self.interface_analysis = ia;
                    self.interface_computed = true;
                }
                Err(error) => {
                    self.analysis_error = Some(error);
                    self.interface_requested = false;
                }
            }
        }
        self.activate_requested_interface();
    }

    fn activate_requested_interface(&mut self) {
        if self.interface_computed && self.interface_requested {
            self.interface_requested = false;
            self.toggle_interface();
            self.show_interactions = self.show_interface && self.interactions_requested;
            self.interactions_requested = false;
        }
    }

    pub fn set_nucleotide_style(&mut self, style: crate::render::nucleotides::Style) {
        self.render_options.nucleotide_style = style;
        self.viz_mode = VizMode::Cartoon;
        self.mesh_dirty = true;
    }
    pub fn cycle_viz_mode(&mut self) {
        self.viz_mode = self.viz_mode.next();
    }

    fn rebuild_interface_colors(&mut self) {
        self.color_scheme = ColorScheme::new_interface(
            self.protein.residue_count(),
            self.current_chain,
            &self.interface_analysis,
            &self.protein,
        )
        .with_residue_colors(self.residue_colors.clone())
        .with_entity_colors(self.appearance.entities.clone())
        .with_chain_palette(self.color_scheme.chain_palette())
        .with_property_maps_from(&self.color_scheme);
        self.mesh_dirty = true;
    }

    pub fn set_periodic_box(&mut self, corners: Option<crate::periodic::BoxCorners>) {
        if self.box_geometry == corners {
            return;
        }
        self.box_geometry = corners;
        match corners
            .as_ref()
            .map(crate::periodic::Cell::from_corners)
            .transpose()
        {
            Ok(cell) => {
                self.analysis_cell = cell;
                self.analysis_error = None;
            }
            Err(error) => {
                self.analysis_cell = None;
                self.analysis_error = Some(error.to_string());
            }
        }
        self.invalidate_trajectory_caches();
    }

    pub fn toggle_interface(&mut self) {
        if self.analysis_error.is_some() && !self.show_interface {
            return;
        }
        self.show_interface = !self.show_interface;
        if self.show_interface {
            if !self.interface_computed {
                self.show_interface = false;
                self.request_interface(false);
                return;
            }
            // Save the user's current color scheme before switching to Interface
            self.saved_color_scheme_type = self.color_scheme.scheme_type;
            self.rebuild_interface_colors();
        } else {
            self.show_interactions = false;
            // Restore the user's saved color scheme instead of hardcoding Structure
            self.color_scheme =
                ColorScheme::new(self.saved_color_scheme_type, self.protein.residue_count())
                    .with_residue_colors(self.residue_colors.clone())
                    .with_entity_colors(self.appearance.entities.clone())
                    .with_chain_palette(self.color_scheme.chain_palette())
                    .with_property_maps_from(&self.color_scheme);
            self.mesh_dirty = true;
        }
    }

    pub fn dismiss_interface(&mut self) {
        self.interface_requested = false;
        self.interface_worker.cancel();
        if self.show_interface {
            self.toggle_interface();
        }
    }

    pub fn toggle_interactions(&mut self) {
        if self.show_interface {
            self.show_interactions = !self.show_interactions;
        }
    }

    pub fn toggle_ligands(&mut self) {
        self.show_ligands = !self.show_ligands;
    }

    /// Get the cached ribbon mesh, regenerating if dirty.
    pub fn secondary_required(&self) -> bool {
        self.viz_mode.uses_mesh()
            || self.color_scheme.scheme_type == ColorSchemeType::Structure
            || self.layers.items.iter().any(|layer| {
                layer.visible
                    && layer.representations().any(|r| {
                        r.style.uses_spline() || r.colour_scheme == Some(ColorSchemeType::Structure)
                    })
            })
    }

    pub fn scene_mesh(&self) -> crate::render::mesh::MeshView<'_> {
        crate::render::mesh::MeshView {
            batches: [
                if self.layers.base_visible {
                    &self.mesh_cache
                } else {
                    &[]
                },
                if self.layers.base_visible {
                    &self.surface_cache
                } else {
                    &[]
                },
                &self.layer_mesh_cache,
            ],
        }
    }
    pub fn ribbon_mesh(&mut self) -> crate::render::mesh::MeshView<'_> {
        self.render_options
            .periodic_images
            .set_cell(self.box_geometry);
        if self.mesh_dirty {
            self.color_scheme
                .set_field_cache(Some(self.potential_cache.clone()));
            self.color_scheme.prepare(&self.protein);
            self.color_scheme
                .prepare_groups(&self.protein, &self.layers);
        }
        let detailed = self.full_detail
            || self.render_mode == RenderMode::FullHD
            || self.render_options.high_quality;
        let lod = if detailed {
            crate::render::ribbon::RibbonLod::for_residue_count(self.protein.residue_count())
        } else {
            crate::render::ribbon::RibbonLod::for_text(self.camera.zoom)
        }
        .with_widths(
            self.render_options.helix_width,
            self.render_options.sheet_width,
        )
        .with_quality(self.render_options.quality)
        .with_radius(self.render_options.tube_radius_scale)
        .with_nucleotides(
            self.render_options.nucleotide_style,
            self.render_options.hydrogens,
        );
        self.render_options.base_visible = self.layers.base_visible;
        // Each active base mesh and layer receives a share of one scene budget.
        // Reserving the base share while hidden avoids rebuilding all overlays for a visibility toggle.
        let active = self
            .layers
            .items
            .iter()
            .map(crate::layers::Layer::active_count)
            .sum::<usize>();
        let slots = active + 1;
        let share = self.render_options.quality.triangle_budget() / slots;
        let layer_key = [
            self.layers.revision,
            self.render_options.hydrogens as u64,
            self.render_options.helix_width.to_bits(),
            self.render_options.sheet_width.to_bits(),
            self.render_options.surface_spacing.to_bits(),
            self.render_options.bond_scale.to_bits(),
            detailed as u64,
            if detailed
                || !self
                    .layers
                    .items
                    .iter()
                    .any(|l| l.visible && l.representations().any(|r| r.style.uses_spline()))
            {
                0
            } else {
                lod.key()
            },
            share as u64,
            self.render_options.quality as u64,
            self.render_options.tube_radius_scale.to_bits(),
        ];
        let surface_key = [
            self.viz_mode as u64,
            self.render_options.surface_spacing.to_bits(),
            self.show_ligands as u64,
            self.render_options.hydrogens as u64,
            self.layers.base_visible as u64,
            self.render_options.high_quality as u64,
            self.render_options.quality as u64,
        ];
        let layers_changed = self.mesh_dirty
            || (self.geometry_error.is_some() && self.surface_key != Some(surface_key))
            || self.layer_mesh_key != Some(layer_key);
        let surface_changed = self.mesh_dirty
            || self.surface_key != Some(surface_key)
            || self.layer_mesh_key.is_none_or(|k| k[8] != share as u64);
        let base_changed = self.mesh_dirty
            || (self.geometry_error.is_some() && self.layer_mesh_key != Some(layer_key))
            || self.mesh_lod != Some(lod)
            || self.surface_key != Some(surface_key)
            || self.layer_mesh_key.is_none_or(|k| k[8] != share as u64);
        if !layers_changed && !base_changed {
            return self.scene_mesh();
        }
        self.geometry_error = None;
        if self.layer_mesh_key.is_some_and(|k| k[8] != share as u64) {
            self.mesh_cache = Vec::new();
            self.surface_cache = Vec::new();
            self.layer_mesh_cache = Vec::new();
        }
        let result: anyhow::Result<()> = (|| {
            anyhow::ensure!(
                share >= 100,
                "Too many visible layers for the scene geometry budget"
            );
            if layers_changed {
                // Release the previous allocation before constructing its replacement.
                if let Err(error) = self.layers.mesh_into(
                    &self.protein,
                    &self.color_scheme,
                    self.render_options,
                    self.analysis_cell.as_ref(),
                    share * active,
                    if detailed { None } else { Some(lod) },
                    &mut self.layer_mesh_cache,
                ) {
                    self.layer_mesh_cache.clear();
                    self.geometry_error = Some(format!(
                        "{error}. Layer overlays omitted; base view retained. Ctrl+Z or undo reverts the change."
                    ));
                }
            }
            if base_changed {
                self.mesh_cache.clear();
                if self.mesh_cache.capacity() > share * 2 {
                    self.mesh_cache = Vec::new();
                }
                if surface_changed {
                    self.surface_cache = Vec::new();
                }
                if self.layers.base_visible && self.viz_mode.uses_mesh() {
                    if self.viz_mode != VizMode::Surface {
                        let bounded = lod
                            .with_style(self.viz_mode.ribbon_style())
                            .bounded(&self.protein, share)?;
                        crate::render::ribbon::generate_ribbon_mesh_with_lod(
                            &self.protein,
                            &self.color_scheme,
                            bounded,
                            &mut self.mesh_cache,
                        );
                    }
                    if self.viz_mode == VizMode::Surface && surface_changed {
                        self.surface_cache = crate::render::surface::generate_bounded(
                            &self.protein,
                            &self.color_scheme,
                            self.render_options,
                            self.show_ligands,
                            share,
                        );
                    }
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.geometry_error = Some(error.to_string());
            self.mesh_cache = Vec::new();
            self.surface_cache = Vec::new();
            self.layer_mesh_cache = Vec::new();
            // Rebuild both after the user changes any relevant control.
        }
        self.layer_mesh_key = Some(layer_key);
        self.surface_key = Some(surface_key);
        self.mesh_lod = Some(lod);
        for tri in self.mesh_cache.iter_mut().chain(&mut self.surface_cache) {
            let centre =
                std::array::from_fn(|i| (tri.verts[0][i] + tri.verts[1][i] + tri.verts[2][i]) / 3.);
            tri.material = self.color_scheme.group_material(centre);
        }
        self.mesh_dirty = false;
        debug_assert!(self.scene_mesh().len() <= self.render_options.quality.triangle_budget());
        self.scene_mesh()
    }

    pub fn next_chain(&mut self) {
        if !self.protein.chains.is_empty() {
            self.current_chain = (self.current_chain + 1) % self.protein.chains.len();
            if self.show_interface {
                self.rebuild_interface_colors();
            }
        }
    }

    pub fn prev_chain(&mut self) {
        if !self.protein.chains.is_empty() {
            self.current_chain = if self.current_chain == 0 {
                self.protein.chains.len() - 1
            } else {
                self.current_chain - 1
            };
            if self.show_interface {
                self.rebuild_interface_colors();
            }
        }
    }

    pub fn chain_names(&self) -> Vec<String> {
        self.protein.chains.iter().map(|c| c.id.clone()).collect()
    }

    /// Returns `true` when the scene is being actively animated (e.g. auto-rotate).
    /// Used to trigger half-resolution rendering in FullHD mode for smoother
    /// frame rates on large structures.
    pub fn is_interacting(&self) -> bool {
        self.camera.is_auto_rotating()
    }

    pub fn tick(&mut self) {
        self.camera.tick();

        // Tick down SSH HD warning
        if self.ssh_hd_warning && self.ssh_hd_warning_frames > 0 {
            self.ssh_hd_warning_frames -= 1;
            if self.ssh_hd_warning_frames == 0 {
                self.ssh_hd_warning = false;
            }
        }
    }

    pub fn update_geometry_center(&mut self) {
        self.camera.target = crate::periodic::geometry_center(&self.protein, self.show_ligands);
        self.camera.pan_x = 0.0;
        self.camera.pan_y = 0.0;
    }
    fn scene_radius(&self) -> f64 {
        let center = self.camera.target;
        let points = crate::periodic::visible_points(&self.protein, self.show_ligands).chain(
            self.box_geometry
                .iter()
                .filter(|_| self.show_box)
                .flat_map(|b| b.iter().copied()),
        );
        points
            .map(|p| {
                p.iter()
                    .zip(center)
                    .map(|(a, b)| (a - b).powi(2))
                    .sum::<f64>()
                    .sqrt()
            })
            .fold(1.0, f64::max)
    }
    pub fn fit_current_scene(&mut self, cols: u16, rows: u16) {
        self.update_geometry_center();
        self.camera.distance = (self.scene_radius() * 3.0).max(10.0);
        self.recalculate_zoom(cols, rows);
    }

    /// Scale with the terminal while retaining the user's zoom relative to fit.
    pub fn resize_viewport(&mut self, old: (u16, u16), new: (u16, u16)) {
        let zoom = self.camera.zoom;
        self.recalculate_zoom(old.0, old.1);
        let old_fit = self.camera.zoom.max(1e-12);
        self.recalculate_zoom(new.0, new.1);
        self.camera.zoom *= zoom / old_fit;
        // Resizing changes ribbon detail, never the molecular density.
        self.mesh_lod = None;
        self.needs_clear = true;
    }

    /// Recalculate the zoom factor based on current render mode and terminal size.
    /// Call this after changing `render_mode` so the protein fills the viewport
    /// correctly for the new framebuffer dimensions.
    pub fn recalculate_zoom(&mut self, term_cols: u16, term_rows: u16) {
        let radius = self.scene_radius();
        let viewport = crate::ui::layout::screen_mode(
            ratatui::layout::Rect::new(0, 0, term_cols, term_rows),
            self.hide_text,
        )[1];
        let vp_rows = f64::from(viewport.height.max(1));
        let vp_cols = f64::from(viewport.width.max(1));
        let (font_w, font_h) = self.picker.font_size();

        let (px_w, px_h) = match self.render_mode {
            RenderMode::FullHD => {
                let proto = self.picker.protocol_type();
                if proto != ratatui_image::picker::ProtocolType::Halfblocks
                    && font_w > 0
                    && font_h > 0
                {
                    (vp_cols * font_w as f64, vp_rows * font_h as f64)
                } else {
                    (vp_cols * 2.0, vp_rows * 4.0)
                }
            }
            RenderMode::Ascii | RenderMode::Quadrant | RenderMode::HalfBlock => {
                (vp_cols * 2.0, vp_rows * 4.0)
            }
            RenderMode::Braille | RenderMode::FineDots | RenderMode::Octant => {
                (vp_cols * 2.0, vp_rows * 4.0)
            }
        };
        self.camera.zoom = 0.9 * px_w.min(px_h) / (2.0 * radius);
    }

    /// Cycle all text renderers, including the solid 2x4 octant mode.
    /// From FullHD, steps down to HalfBlock (next lower tier).
    /// Bound to `m`.
    pub fn toggle_hd(&mut self, term_cols: u16, term_rows: u16) {
        let zoom = self.camera.zoom;
        let old_fit = if self.render_mode == RenderMode::FullHD {
            self.recalculate_zoom(term_cols, term_rows);
            let fit = self.camera.zoom;
            self.camera.zoom = zoom;
            Some(fit)
        } else {
            None
        };
        self.render_mode = match self.render_mode {
            RenderMode::Ascii => RenderMode::Braille,
            RenderMode::Braille => RenderMode::FineDots,
            RenderMode::FineDots => RenderMode::Octant,
            RenderMode::Octant => RenderMode::Quadrant,
            RenderMode::Quadrant => RenderMode::HalfBlock,
            RenderMode::HalfBlock => RenderMode::Ascii,
            RenderMode::FullHD => RenderMode::HalfBlock,
        };
        // Dismiss any stale SSH warning (no longer in FullHD)
        self.ssh_hd_warning = false;
        self.ssh_hd_warning_frames = 0;
        self.needs_clear = true;
        if let Some(old_fit) = old_fit {
            self.recalculate_zoom(term_cols, term_rows);
            self.camera.zoom *= zoom / old_fit.max(1e-12);
        }
    }

    /// Toggle the graphics protocol discovered at startup (Ctrl+P).
    pub fn finish_graphics_detection(
        &mut self,
        picker: Picker,
        requested: bool,
        term_cols: u16,
        term_rows: u16,
    ) {
        // A saved pixel view can finish restoring during the probe. Its current
        // fit uses the text picker too; apply the same camera-preserving switch.
        let requested = requested || self.render_mode == RenderMode::FullHD;
        if self.render_mode == RenderMode::FullHD {
            self.render_mode = RenderMode::Braille;
        }
        self.picker = picker;
        if requested {
            self.toggle_fullhd(term_cols, term_rows);
        }
    }

    pub fn toggle_fullhd(&mut self, term_cols: u16, term_rows: u16) {
        if !crate::terminal_graphics::available(&self.picker) {
            self.analysis_error =
                Some("Pixel graphics unavailable in this terminal; keeping text view".into());
            return;
        }
        let zoom = self.camera.zoom;
        self.recalculate_zoom(term_cols, term_rows);
        let old_fit = self.camera.zoom;
        self.camera.zoom = zoom;
        self.render_mode = match self.render_mode {
            RenderMode::FullHD => RenderMode::HalfBlock,
            _ => RenderMode::FullHD,
        };

        self.needs_clear = true;

        if self.render_mode == RenderMode::FullHD && self.connection_type == ConnectionType::Ssh {
            self.ssh_hd_warning = true;
            self.ssh_hd_warning_frames = 90;
        } else {
            // Leaving FullHD — dismiss any active SSH warning
            self.ssh_hd_warning = false;
            self.ssh_hd_warning_frames = 0;
        }

        self.recalculate_zoom(term_cols, term_rows);
        self.camera.zoom *= zoom / old_fit.max(1e-12);
    }
}

#[cfg(test)]
mod camera_preservation_tests {
    use super::*;
    #[test]
    fn oversized_overlay_keeps_base_molecule_visible() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut app = App::new(
            protein,
            AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Braille,
                viz_mode: VizMode::VmdCartoon,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            120,
            40,
            ratatui_image::picker::Picker::halfblocks(),
            true,
        );
        assert!(!app.ribbon_mesh().is_empty());
        for id in 1..=16 {
            app.layers.items.push(crate::layers::Layer {
                id,
                name: format!("oversized-{id}"),
                expression: "all".into(),
                style: crate::layers::Style::Spheres,
                additional_representations: Vec::new(),
                material: Default::default(),
                inherit_material: false,
                colour_scheme: None,
                colour: None,
                element_colours: false,
                visible: true,
                material_only: false,
                selection_group: None,
                radius_scale: 1.,
                bond_scale: None,
            });
            app.layers.masks.push(crate::layers::Mask {
                id,
                indices: (0..app.protein.atom_count()).collect(),
            });
        }
        app.layers.revision += 1;
        assert!(
            !app.ribbon_mesh().is_empty(),
            "A rejected overlay blanked the base molecule"
        );
        assert!(
            app.geometry_error
                .as_ref()
                .is_some_and(|s| s.contains("budget"))
        );
        app.layers.items.clear();
        app.layers.masks.clear();
        app.layers.revision += 1;
        assert!(!app.ribbon_mesh().is_empty());
        assert!(app.geometry_error.is_none());
    }

    #[test]
    fn cartoon_overlay_requires_secondary_even_on_a_backbone_base() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut app = App::new(
            protein,
            AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Braille,
                viz_mode: VizMode::Backbone,
                user_explicit_mode: true,
                color_override: Some(ColorSchemeType::Chain),
                residue_colors: Default::default(),
            },
            120,
            40,
            ratatui_image::picker::Picker::halfblocks(),
            true,
        );
        assert!(!app.secondary_required());
        app.layers.items.push(crate::layers::Layer {
            id: 1,
            name: "Cartoon overlay".into(),
            expression: "protein".into(),
            style: crate::layers::Style::Cartoon,
            additional_representations: vec![],
            material: Default::default(),
            inherit_material: true,
            colour_scheme: None,
            colour: None,
            element_colours: false,
            visible: true,
            material_only: false,
            selection_group: None,
            radius_scale: 1.0,
            bond_scale: None,
        });
        assert!(app.secondary_required());
        app.layers.items[0].visible = false;
        assert!(!app.secondary_required());
        app.layers.items[0].visible = true;
        app.layers.items[0].style = crate::layers::Style::Spheres;
        app.layers.items[0].colour_scheme = Some(ColorSchemeType::Structure);
        assert!(app.secondary_required());
    }

    #[test]
    fn text_modes_and_representations_preserve_user_camera() {
        assert_eq!(
            serde_json::from_str::<RenderMode>("\"Blocks\"").unwrap(),
            RenderMode::Quadrant
        );
        assert_eq!(
            serde_json::to_string(&RenderMode::Quadrant).unwrap(),
            "\"Quadrant\""
        );
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut app = App::new(
            protein,
            AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Ascii,
                viz_mode: VizMode::Cartoon,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            120,
            40,
            ratatui_image::picker::Picker::halfblocks(),
            true,
        );
        app.camera.zoom *= 2.7;
        app.camera.pan_x = 7.0;
        app.camera.rot_y = 0.8;
        let camera = app.camera.clone();
        app.toggle_fullhd(120, 40);
        assert_eq!(app.render_mode, RenderMode::Ascii);
        assert_eq!(app.camera.zoom, camera.zoom);
        assert!(app.analysis_error.as_ref().unwrap().contains("unavailable"));
        app.picker
            .set_protocol_type(ratatui_image::picker::ProtocolType::Kitty);
        app.toggle_fullhd(120, 40);
        assert_eq!(app.render_mode, RenderMode::FullHD);
        // 10x20 physical pixels replace each 2x4 text raster cell.
        assert!((app.camera.zoom / camera.zoom - 5.0).abs() < 1e-12);
        app.toggle_fullhd(120, 40);
        assert!((app.camera.zoom - camera.zoom).abs() < 1e-12);
        // A view restored before the capability event is already marked FullHD.
        app.render_mode = RenderMode::FullHD;
        app.picker = Picker::halfblocks();
        let mut picker = Picker::halfblocks();
        picker.set_protocol_type(ratatui_image::picker::ProtocolType::Kitty);
        app.finish_graphics_detection(picker, false, 120, 40);
        assert_eq!(app.render_mode, RenderMode::FullHD);
        assert!((app.camera.zoom / camera.zoom - 5.0).abs() < 1e-12);
        assert_eq!(app.camera.pan_x, camera.pan_x);
        assert_eq!(app.camera.rot_y, camera.rot_y);
        app.render_mode = RenderMode::Ascii;
        app.camera = camera.clone();
        for mode in [
            RenderMode::Braille,
            RenderMode::FineDots,
            RenderMode::Octant,
            RenderMode::Quadrant,
            RenderMode::HalfBlock,
            RenderMode::Ascii,
        ] {
            app.toggle_hd(120, 40);
            assert_eq!(app.render_mode, mode);
            app.cycle_viz_mode();
            assert_eq!(app.camera.zoom, camera.zoom);
            assert_eq!(app.camera.pan_x, camera.pan_x);
            assert_eq!(app.camera.rot_y, camera.rot_y);
        }
        app.resize_viewport((120, 40), (80, 24));
        assert!(app.camera.zoom < camera.zoom);
        assert_eq!(app.camera.pan_x, camera.pan_x);
        assert_eq!(app.camera.rot_y, camera.rot_y);
        app.resize_viewport((80, 24), (120, 40));
        assert!((app.camera.zoom - camera.zoom).abs() < 1e-12);
        assert!(app.needs_clear);
    }
    #[test]
    fn camera_and_material_changes_keep_the_density_cache() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut app = App::new(
            protein,
            AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Braille,
                viz_mode: VizMode::Surface,
                user_explicit_mode: true,
                color_override: None,
                residue_colors: Default::default(),
            },
            120,
            40,
            ratatui_image::picker::Picker::halfblocks(),
            true,
        );
        app.ribbon_mesh();
        assert!(!app.surface_cache.is_empty());
        assert!(
            app.mesh_cache.is_empty(),
            "Surface must not implicitly add ribbons"
        );
        let allocation = app.surface_cache.as_ptr();
        let count = app.surface_cache.len();
        app.camera.rot_y += 0.5;
        app.camera.zoom *= 2.0;
        app.render_options.materials.surface.opacity = 0.2;
        app.render_options.helix_width = 0.6;
        app.ribbon_mesh();
        assert_eq!(app.surface_cache.as_ptr(), allocation);
        app.resize_viewport((120, 40), (80, 24));
        app.ribbon_mesh();
        assert_eq!(app.surface_cache.as_ptr(), allocation);
        assert_eq!(app.surface_cache.len(), count);
        app.layers.items.push(crate::layers::Layer {
            inherit_material: false,
            colour_scheme: None,
            id: 1,
            name: "Envelope".into(),
            expression: "protein".into(),
            style: crate::layers::Style::Surface,
            additional_representations: Vec::new(),
            material: crate::materials::Material {
                opacity: 0.3,
                ..Default::default()
            },
            colour: None,
            element_colours: false,
            radius_scale: 1.0,
            bond_scale: Some(1.0),
            material_only: false,
            selection_group: None,
            visible: true,
        });
        app.layers.masks = vec![crate::layers::Mask {
            id: 1,
            indices: (0..app.protein.atom_count()).collect(),
        }];
        app.layers.revision += 1;
        app.ribbon_mesh();
        let layer_allocation = app.layer_mesh_cache.as_ptr();
        assert!(!app.layer_mesh_cache.is_empty());
        app.camera.rot_y += 0.5;
        app.camera.zoom *= 1.1;
        app.ribbon_mesh();
        assert_eq!(app.layer_mesh_cache.as_ptr(), layer_allocation);
        let old_key = app.surface_key;
        app.render_options.surface_spacing = 3.0;
        app.ribbon_mesh();
        assert_ne!(app.surface_key, old_key);
    }
    #[test]
    fn potential_survives_colour_cycles_but_not_coordinate_or_membership_updates() {
        let protein = crate::parser::pdb::load_structure("examples/1UBQ.pdb").unwrap();
        let mut app = App::new(
            protein,
            AppConfig {
                analysis_box: None,
                render_mode: RenderMode::Braille,
                viz_mode: VizMode::Backbone,
                user_explicit_mode: true,
                color_override: Some(ColorSchemeType::Electrostatic),
                residue_colors: Default::default(),
            },
            120,
            40,
            ratatui_image::picker::Picker::halfblocks(),
            true,
        );
        app.ribbon_mesh();
        let first = app.potential_cache.get().unwrap().clone();
        let before = app.color_scheme.potential_color([1., 2., 3.]);
        app.cycle_color();
        app.ribbon_mesh();
        while app.color_scheme.scheme_type != ColorSchemeType::Electrostatic {
            app.cycle_color();
        }
        app.ribbon_mesh();
        assert!(std::sync::Arc::ptr_eq(
            &first,
            app.potential_cache.get().unwrap()
        ));
        assert_eq!(before, app.color_scheme.potential_color([1., 2., 3.]));
        let map = crate::colours::Map::find("viridis").unwrap();
        app.set_colormap(Some(map));
        app.ribbon_mesh();
        assert_eq!(app.color_scheme.scheme_type, ColorSchemeType::Electrostatic);
        assert!(std::sync::Arc::ptr_eq(
            &first,
            app.potential_cache.get().unwrap()
        ));
        app.protein.chains[0].residues[0].atoms[0].x += 10.;
        app.invalidate_trajectory_caches();
        app.ribbon_mesh();
        assert!(!std::sync::Arc::ptr_eq(
            &first,
            app.potential_cache.get().unwrap()
        ));
        let mut fresh =
            ColorScheme::new(ColorSchemeType::Electrostatic, app.protein.residue_count())
                .with_colormap(Some(map));
        fresh.prepare(&app.protein);
        assert_eq!(
            fresh.potential_color([1., 2., 3.]),
            app.color_scheme.potential_color([1., 2., 3.])
        );
        let second = app.potential_cache.get().unwrap().clone();
        app.replace_visible_atoms(app.protein.clone());
        app.ribbon_mesh();
        assert!(!std::sync::Arc::ptr_eq(
            &second,
            app.potential_cache.get().unwrap()
        ));
    }
}
