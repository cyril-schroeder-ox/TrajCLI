mod analysis_worker;
mod app;
mod appearance;
mod backup;
mod binding_menu;
mod branding;
mod colour_picker;
mod colours;
mod command_bar;
mod command_completion;
mod command_extra;
mod command_settings;
mod commands;
mod completion;
mod control_socket;
mod coordinate_export;
mod data_menu;
mod elements;
mod event;
mod exports;
mod fuzzy;
mod group_material_menu;
mod group_materials;
mod guide_content;
mod guide_reference;
mod history;
mod interaction_trace;
mod keybindings;
mod layer_menu;
mod layers;
mod material_menu;
mod materials;
mod memory_recovery;
mod model;
mod mouse;
mod natural_language;
mod panel_server;
mod parser;
#[cfg(test)]
mod performance_benchmark;
mod periodic;
mod periodic_images;
mod picking;
#[cfg(test)]
mod playback_benchmark;
mod quit_menu;
mod recording;
mod render;
mod resources;
mod scene_selection;
mod screenshot;
mod selection_menu;
mod settings;
mod shortcuts;
mod terminal_graphics;
mod terminal_title;
mod text_input;
mod trajectory;
mod tutorial;
mod ui;
mod visualization_state;
mod worker_diagnostics;

use anyhow::{Context, Result};
use clap::Parser;
use crossterm::{
    event::KeyCode,
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::prelude::*;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use app::{App, AppConfig, ConnectionType, RenderMode, VizMode};
use model::selection::{ResidueColorSpec, resolve_residue_colors};

macro_rules! log {
    ($file:expr, $($arg:tt)*) => {
        if let Some(f) = $file.as_mut() {
            use std::io::Write;
            let _ = writeln!(f, $($arg)*);
            let _ = f.flush();
        }
    };
}

/// Terminal protein structure viewer
#[derive(Parser)]
#[command(
    name = "trajcli",
    version,
    about = "Molecular structures and trajectories in your terminal"
)]
struct Cli {
    /// Execute a command file after the molecule loads (repeatable)
    #[arg(long, action=clap::ArgAction::Append, conflicts_with_all=["panel_server", "snapshot", "trajectory_info", "export_coordinates"])]
    script: Vec<PathBuf>,

    /// Execute a viewer command after loading (repeatable; follows --script)
    #[arg(long, action=clap::ArgAction::Append, conflicts_with_all=["panel_server", "snapshot", "trajectory_info", "export_coordinates"])]
    command: Vec<String>,

    /// Accept Python/JSON control through a Unix socket in a private directory
    #[arg(long, conflicts_with_all=["panel_server", "snapshot", "trajectory_info", "export_coordinates"])]
    control_socket: Option<PathBuf>,

    /// Open the beginner walkthrough, even after choosing Don't show again
    #[arg(long, conflicts_with = "no_tutorial")]
    tutorial: bool,

    /// Skip the beginner walkthrough for this launch (does not change preferences)
    #[arg(long)]
    no_tutorial: bool,

    /// Reopen a saved visualization, including referenced files (or restore onto FILE)
    #[arg(long, alias = "state", conflicts_with = "apply_state")]
    load_state: Option<PathBuf>,

    /// Restore the latest automatic session backup, reopening its source files
    #[arg(long, conflicts_with_all = ["load_state", "apply_state", "fetch", "panel_server", "snapshot", "trajectory_info"])]
    backup: bool,

    /// Apply saved visualization settings to FILE/current trajectory; re-evaluate selections
    #[arg(long, requires = "file")]
    apply_state: Option<PathBuf>,
    /// Structure file; with --trajectory supply the full simulation topology (preferably TPR)
    file: Option<String>,
    /// Additional trajectory files or quoted wildcard patterns, in order
    #[arg(value_name = "TRAJECTORY")]
    trajectory_files: Vec<String>,
    /// Append another trajectory or quoted wildcard pattern
    #[arg(long, action=clap::ArgAction::Append)]
    append_trajectory: Vec<String>,
    /// Accept the reviewed input order without an interactive prompt
    #[arg(long)]
    yes: bool,

    /// Indexed trajectory (XTC, TRR, DCD, PDB or GRO); positional FILE is the full topology, preferably TPR
    #[arg(long, requires = "file", conflicts_with_all = ["fetch", "panel_server", "snapshot_interface_chain"])]
    trajectory: Option<String>,

    /// Python with MDAnalysis==2.11.0, on the same host as the viewer
    #[arg(long, default_value = "python3")]
    python: String,

    /// MDAnalysis atom selection; hidden atoms retain original trajectory indices
    #[arg(long, default_value = "protein or nucleic")]
    select: String,

    /// Fit this selection to frame 0; one rigid transform is applied to the entire scene
    #[arg(long)]
    align: Option<String>,

    /// PBC: continuous (whole + temporal no-jump), whole, or none
    #[arg(long, default_value = "continuous", value_parser = ["continuous", "whole", "none"])]
    pbc: String,

    /// Show the simulation cell (shown by default when present; B toggles it)
    #[arg(long = "box", conflicts_with = "no_box")]
    show_box: bool,

    /// Start with the simulation cell hidden
    #[arg(long)]
    no_box: bool,

    /// Optional frame-0 image anchor. Places other molecules near this selection ONCE
    #[arg(long)]
    image_reference: Option<String>,

    /// Optional first contact group (MDAnalysis selection; choose heavy atoms if desired)
    #[arg(long, requires = "contact_b")]
    contact_a: Option<String>,

    /// Optional second contact group, disjoint from the first
    #[arg(long, requires = "contact_a")]
    contact_b: Option<String>,

    /// Pair-contact cutoff in angstroms
    #[arg(long, default_value_t = 4.5)]
    contact_cutoff: f64,

    /// Playback speed 0-10: 0 holds, 10 is fastest available (starts paused)
    #[arg(long, default_value_t = trajectory::DEFAULT_SPEED, value_parser = clap::value_parser!(u8).range(0..=10))]
    speed: u8,

    /// Legacy FPS argument, translated to the nearest playback speed
    #[arg(long, hide = true, conflicts_with = "speed")]
    fps: Option<f64>,

    /// Saved frames per displayed frame; all intermediate PBC states are still tracked
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    stride: u32,

    /// Load only source frames 1, 1+N, ... from each trajectory (separate from playback stride)
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..))]
    load_stride: u32,

    /// Show the system-axis orientation widget (Ctrl+A toggles it)
    #[arg(long)]
    axes: bool,

    /// Place the system-axis widget at an edge or corner
    #[arg(long, value_enum)]
    axes_position: Option<render::axes::Position>,

    /// DNA/RNA depiction (N opens the style chooser in the viewer)
    #[arg(long, value_enum)]
    nucleotide_style: Option<render::nucleotides::Style>,

    /// Disable the reusable water-free XTC cache (original files are never modified)
    #[arg(long)]
    no_water_cache: bool,

    /// Key bindings JSON; defaults to $XDG_CONFIG_HOME/trajcli/keys.json
    #[arg(long)]
    keys: Option<PathBuf>,

    /// Keyboard profile; remembered across sessions (also available in D settings)
    #[arg(long, value_enum)]
    keyboard_layout: Option<keybindings::KeyboardLayout>,

    /// Override a key action, e.g. --bind zoom_in=y --bind zoom_out=x
    #[arg(long, action = clap::ArgAction::Append)]
    bind: Vec<String>,

    /// Camera projection (o toggles interactively)
    #[arg(long, default_value = "orthographic", value_parser = ["orthographic", "perspective"])]
    projection: String,

    /// Show monatomic non-water ions within this distance of the selection (angstroms)
    #[arg(long)]
    ions_cutoff: Option<f64>,

    /// Optional reference selection for nearby ions; defaults to --select
    #[arg(long, requires = "ions_cutoff")]
    ions_around: Option<String>,

    /// Initial playback direction; starts paused as usual
    #[arg(long)]
    reverse: bool,

    /// Stop at the end instead of looping (looping is the default)
    #[arg(long)]
    no_loop: bool,

    /// Initial zero-based trajectory frame (also used for --snapshot)
    #[arg(long, default_value_t = 0)]
    frame: usize,

    /// Print topology mapping and selected frame metrics as JSON, then exit
    #[arg(long, conflicts_with = "snapshot")]
    trajectory_info: bool,

    /// Cartoon geometry: auto adapts detail to text-cell resolution and zoom
    #[arg(long, default_value="auto", value_parser=["auto","full"])]
    detail: String,

    /// Use shaded text rendering (no graphics protocol required)
    #[arg(long)]
    hd: bool,

    /// Start with pixel graphics (Sixel/Kitty/iTerm2) when supported
    #[arg(long, alias = "pixel")]
    fullhd: bool,

    /// Preserve a terminal/multiplexer title instead of publishing viewer presence
    #[arg(long)]
    no_terminal_title: bool,

    /// Render mode: ascii, braille, fine-dots (custom font), octant, quadrant, halfblock, fullhd
    #[arg(long = "render", value_name = "MODE")]
    render_mode: Option<String>,

    /// Send 24-bit RGB colors instead of the default terminal-safe ANSI-256 palette
    #[arg(long)]
    truecolor: bool,

    /// Color scheme: structure, element, chain, plddt, bfactor, rainbow, hydrophobicity, charge, electrostatic, restype, sasa, rmsf
    #[arg(long, default_value = "structure")]
    color: String,

    /// Matplotlib colour map name (including _r reversed variants); E opens the browser
    #[arg(long, value_parser = parse_colormap, conflicts_with = "panel_server")]
    colormap: Option<colours::Map>,

    /// Override one exact polymer residue color: CHAIN:RES[ICODE]=RRGGBB
    #[arg(long, value_name = "SELECTOR=RRGGBB")]
    residue_color: Vec<ResidueColorSpec>,

    /// Visualization mode: newcartoon, cartoon (helix cylinders), tube, backbone, wireframe, surface
    #[arg(long, default_value = "newcartoon")]
    mode: String,

    /// Fetch an RCSB PDB ID (1UBQ) or AlphaFold DB accession (P69905)
    #[arg(long)]
    fetch: Option<String>,

    /// Run the persistent headless panel server over NDJSON stdin/stdout
    #[arg(long, requires = "output", conflicts_with = "snapshot")]
    panel_server: bool,

    /// PNG path atomically replaced by the panel server
    #[arg(long, value_name = "PNG", requires = "panel_server")]
    output: Option<PathBuf>,

    /// Initial panel framebuffer width in pixels
    #[arg(long, default_value_t = 960, value_name = "PX")]
    panel_width: u32,

    /// Initial panel framebuffer height in pixels
    #[arg(long, default_value_t = 540, value_name = "PX")]
    panel_height: u32,

    /// Render one FullHD pixel frame to a PNG and exit without starting the TUI
    #[arg(long, value_name = "PNG", conflicts_with = "panel_server")]
    snapshot: Option<PathBuf>,

    /// Export source coordinates to PDB/GRO/XTC/TRR/DCD, then exit
    #[arg(long, value_name="FILE", conflicts_with_all=["snapshot", "panel_server", "trajectory_info", "load_state", "apply_state", "backup"])]
    export_coordinates: Option<PathBuf>,
    /// Frozen MDAnalysis selection for coordinate export (defaults to --select)
    #[arg(long, requires = "export_coordinates")]
    export_select: Option<String>,
    /// Inclusive one-based export frame range, e.g. 10:100 (default: --frame)
    #[arg(long, requires = "export_coordinates", value_name = "FIRST:LAST")]
    export_range: Option<String>,
    /// Write every N-th frame in the coordinate export range
    #[arg(long, requires="export_coordinates", default_value_t=1, value_parser=clap::value_parser!(u32).range(1..))]
    export_stride: u32,

    /// Default directory for screenshots and recordings (created if needed)
    #[arg(long)]
    export_dir: Option<PathBuf>,
    /// Screenshot appearance; Ctrl+R switches it in the H menu
    #[arg(long, value_enum, default_value_t = exports::Style::Pixels)]
    screenshot_style: exports::Style,
    /// Mesh subdivisions, independent of pixel resolution
    #[arg(long,value_enum,default_value_t=render::quality::Quality::Low)]
    quality: render::quality::Quality,
    /// Recording appearance; W switches it before starting a recording
    #[arg(long, value_enum, default_value_t = exports::Style::Viewport)]
    record_style: exports::Style,
    /// Show hydrogen/deuterium/tritium atoms in atomistic representations (J toggles)
    #[arg(long)]
    hydrogens: bool,
    /// Draw black silhouettes around shapes and depth discontinuities
    #[arg(long, num_args=0..=1, default_missing_value="true")]
    silhouette: Option<bool>,
    /// Use assigned colours without lighting, depth fog or transparency stippling
    #[arg(long, num_args=0..=1, default_missing_value="true")]
    flat_colours: Option<bool>,

    /// Whole-view display brightness multiplier (0.25..3; 1 leaves colours unchanged)
    #[arg(long)]
    brightness: Option<f64>,
    /// Silhouette width in raster pixels (1..6)
    #[arg(long)]
    silhouette_width: Option<u8>,
    /// Silhouette depth discontinuity threshold as a fraction of scene depth
    #[arg(long)]
    silhouette_depth_jump: Option<f64>,
    /// Tube and coil radius multiplier (0.1..5)
    #[arg(long)]
    tube_radius_scale: Option<f64>,
    /// Base-view bond thickness multiplier, 0.1 to 3.0; layer sizes are independent
    #[arg(long)]
    bond_scale: Option<f64>,
    /// Display-radius multiplier for base-view ions, 0.1 to 5.0 (default 1)
    #[arg(long)]
    ion_radius_scale: Option<f64>,
    /// Display-radius multiplier for base-view ligand atoms, 0.1 to 5.0 (default 1)
    #[arg(long)]
    ligand_radius_scale: Option<f64>,

    /// Rendering material library (default: user configuration)
    #[arg(long)]
    materials: Option<PathBuf>,
    /// Helix ribbon width multiplier (0.1 to 3)
    #[arg(long)]
    helix_width: Option<f64>,
    /// Sheet ribbon/arrow width multiplier (0.1 to 3)
    #[arg(long)]
    sheet_width: Option<f64>,
    /// Requested Gaussian surface grid spacing in angstroms (0.75 to 4)
    #[arg(long)]
    surface_spacing: Option<f64>,
    /// Gaussian surface opacity (0 transparent, 1 opaque)
    #[arg(long)]
    surface_opacity: Option<f64>,

    /// Snapshot width in pixels
    #[arg(
        long,
        default_value_t = render::snapshot::DEFAULT_SNAPSHOT_WIDTH,
        value_name = "PX"
    )]
    snapshot_width: u32,

    /// Snapshot height in pixels
    #[arg(
        long,
        default_value_t = render::snapshot::DEFAULT_SNAPSHOT_HEIGHT,
        value_name = "PX"
    )]
    snapshot_height: u32,

    /// Transparent PNG with white/light grey geometry converted to black
    #[arg(long, requires = "snapshot")]
    snapshot_transparent: bool,

    /// Highlight the interface for this focus-chain ID in a snapshot
    #[arg(long, value_name = "CHAIN", requires = "snapshot")]
    snapshot_interface_chain: Option<String>,

    /// Overlay classified interface interaction lines in a snapshot
    #[arg(long, requires = "snapshot_interface_chain", requires = "snapshot")]
    snapshot_interactions: bool,

    /// Hide ligands and ions in a snapshot
    #[arg(long, requires = "snapshot")]
    snapshot_hide_ligands: bool,

    /// Write debug log to file (e.g. --log debug.log)
    #[arg(long)]
    log: Option<String>,

    /// Disable terminal mouse capture (Q toggles it during viewing)
    #[arg(long)]
    no_mouse: bool,

    /// Render threads; defaults to available CPUs, capped at 4
    #[arg(long)]
    threads: Option<usize>,
}

fn parse_colormap(name: &str) -> Result<colours::Map, String> {
    colours::Map::find(name)
        .ok_or_else(|| format!("Unknown Matplotlib colour map: {name}; open E for available maps"))
}

fn main() -> Result<()> {
    run()?;
    if memory_recovery::restart_requested() {
        // All viewer/reader owners have dropped before handing back the PTY.
        std::process::exit(75);
    }
    Ok(())
}

fn run() -> Result<()> {
    let mut cli = Cli::parse();
    let mut commands = commands::Engine::default();
    let mut startup_commands = cli
        .script
        .iter()
        .map(|path| {
            format!(
                "source {}",
                serde_json::to_string(&path.to_string_lossy()).expect("path string")
            )
        })
        .collect::<Vec<_>>();
    startup_commands.extend(cli.command.iter().cloned());
    if !startup_commands.is_empty() {
        commands.submit(startup_commands, None)?;
    }
    let control_server = cli
        .control_socket
        .as_deref()
        .map(control_socket::Server::bind)
        .transpose()?;
    if cli.backup {
        cli.load_state = Some(backup::state_path());
    }
    let loaded_state = cli
        .load_state
        .as_deref()
        .or(cli.apply_state.as_deref())
        .map(visualization_state::SavedState::read)
        .transpose()?;
    let applying_settings = cli.apply_state.is_some();
    if let Some(saved) = &loaded_state {
        anyhow::ensure!(
            !cli.panel_server && cli.snapshot.is_none() && !cli.trajectory_info,
            "Load states in the interactive viewer; H exports the restored view"
        );
        if cli.backup {
            backup::check_sources(
                &saved.source,
                cli.file.as_deref(),
                cli.trajectory.as_deref(),
            )?;
            cli.file = None; // Reopen the complete verified source pair from the backup.
        }
        if cli.file.is_none() {
            saved.source.check_files()?;
            cli.file = Some(saved.source.topology.to_string_lossy().into_owned());
            cli.append_trajectory = saved
                .source
                .additional_trajectories
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            cli.trajectory = saved
                .source
                .trajectory
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned());
        }
        if !applying_settings && let Some(p) = &saved.playback {
            cli.frame = p.frame;
        }
    }
    let patterns = cli
        .trajectory
        .iter()
        .cloned()
        .chain(std::mem::take(&mut cli.trajectory_files))
        .chain(std::mem::take(&mut cli.append_trajectory))
        .collect::<Vec<_>>();
    if !patterns.is_empty() {
        anyhow::ensure!(
            cli.file.is_some(),
            "Supply a topology before trajectory files"
        );
        let paths = trajectory::resolve_paths(
            &cli.python,
            &patterns,
            &cli.file.iter().cloned().collect::<Vec<_>>(),
        )?;
        let review = paths.len() > 1 || patterns.iter().any(|p| p.contains(['*', '?', '[']));
        if review && !cli.yes && loaded_state.is_none() {
            use std::io::{IsTerminal, Write};
            eprintln!("Topology: {}", cli.file.as_deref().unwrap_or("(missing)"));
            for (i, path) in paths.iter().enumerate() {
                eprintln!("{}. {}", i + 1, path);
            }
            anyhow::ensure!(
                std::io::stdin().is_terminal(),
                "Review the input order with --yes for non-interactive loading"
            );
            eprint!("Load these trajectories in this order? [y/N] ");
            std::io::stderr().flush()?;
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer)?;
            if !answer.trim().eq_ignore_ascii_case("y")
                && !answer.trim().eq_ignore_ascii_case("yes")
            {
                return Ok(());
            }
        }
        cli.trajectory = paths.first().cloned();
        cli.append_trajectory = paths.into_iter().skip(1).collect();
    }
    anyhow::ensure!(
        !cli.trajectory_info || cli.trajectory.is_some(),
        "--trajectory-info requires at least one trajectory file"
    );
    let background_append = !cli.append_trajectory.is_empty()
        && loaded_state.is_none()
        && cli.snapshot.is_none()
        && !cli.trajectory_info
        && cli.frame == 0;
    anyhow::ensure!(
        cli.snapshot.is_none() || cli.screenshot_style == exports::Style::Pixels,
        "Headless --snapshot uses pixels; use the H menu for current-viewport export"
    );
    let default_export_dir = (!cli.panel_server
        && cli.snapshot.is_none()
        && !cli.trajectory_info
        && cli.export_coordinates.is_none())
    .then(|| {
        std::env::var_os("HOME").map(|home| {
            crate::branding::compatible_directory(
                &PathBuf::from(home),
                "trajcli-exports",
                "proteinview-exports",
            )
        })
    })
    .flatten();
    let mut export_dir =
        exports::directory(cli.export_dir.as_deref().or(default_export_dir.as_deref()))?;
    let material_path = cli.materials.clone().unwrap_or_else(materials::config_path);
    let mut material_library = materials::Library::load(&material_path)?;
    if let Some(value) = cli.bond_scale {
        material_library.bond_scale = value;
    }
    if let Some(value) = cli.ion_radius_scale {
        material_library.ion_radius_scale = value;
    }
    if let Some(value) = cli.ligand_radius_scale {
        material_library.ligand_radius_scale = value;
    }
    if let Some(value) = cli.brightness {
        material_library.brightness = value;
    }
    material_library.validate()?;
    if let Some(value) = cli.helix_width {
        anyhow::ensure!(
            value.is_finite() && (0.1..=3.0).contains(&value),
            "--helix-width must be 0.1..3"
        );
        material_library.helix_width = value;
    }
    if let Some(value) = cli.sheet_width {
        anyhow::ensure!(
            value.is_finite() && (0.1..=3.0).contains(&value),
            "--sheet-width must be 0.1..3"
        );
        material_library.sheet_width = value;
    }
    if let Some(value) = cli.surface_spacing {
        anyhow::ensure!(
            value.is_finite() && (0.75..=4.0).contains(&value),
            "--surface-spacing must be 0.75..4 Å"
        );
        material_library.surface_spacing = value;
    }
    if let Some(value) = cli.surface_opacity {
        material_library.active.surface.set(4, value)?;
    }

    if let Some(v) = cli.flat_colours {
        material_library.flat_colours = v;
    }
    if let Some(v) = cli.silhouette {
        material_library.silhouette.enabled = v;
    }
    if let Some(v) = cli.silhouette_width {
        material_library.silhouette.width = v;
    }
    if let Some(v) = cli.silhouette_depth_jump {
        material_library.silhouette.depth_jump = v;
    }
    if let Some(v) = cli.tube_radius_scale {
        material_library.tube_radius_scale = v;
    }
    material_library.validate()?;
    let render_options = render::hd::RenderOptions {
        periodic_images: Default::default(),
        nucleotide_style: cli.nucleotide_style.unwrap_or_default(),
        hydrogens: cli.hydrogens,
        bond_scale: material_library.bond_scale,
        ion_radius_scale: material_library.ion_radius_scale,
        ligand_radius_scale: material_library.ligand_radius_scale,
        materials: material_library.active,
        helix_width: material_library.helix_width,
        sheet_width: material_library.sheet_width,
        surface_spacing: material_library.surface_spacing,
        tube_radius_scale: material_library.tube_radius_scale,
        silhouette: material_library.silhouette,
        flat_colours: material_library.flat_colours,
        brightness: cli.brightness.unwrap_or(material_library.brightness),
        axes: render::axes::Axes {
            visible: cli.axes || material_library.axes.visible,
            position: cli.axes_position.unwrap_or(material_library.axes.position),
        },
        dither: false,
        base_visible: true,
        high_quality: false,
        quality: cli.quality,
    };
    let mut keyboard_layout = match cli.keyboard_layout {
        Some(layout) => layout,
        None => keybindings::KeyboardLayout::preferred()?,
    };
    let mut bindings =
        keybindings::KeyBindings::for_layout(keyboard_layout, cli.keys.as_deref(), &cli.bind)?;
    if cli.keyboard_layout.is_some() {
        keyboard_layout.remember()?;
    }

    // Cap rayon thread pool. 4 threads is the sweet spot: the framebuffer
    // only has ~60 tiles (64x64) so more threads hit diminishing returns,
    // and 4 leaves cores free for the terminal emulator and OS.
    let num_threads = cli
        .threads
        .unwrap_or_else(|| {
            let available = std::thread::available_parallelism()
                .map(usize::from)
                .unwrap_or(1);
            let allocated = std::env::var("SLURM_CPUS_PER_TASK")
                .ok()
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(available);
            available.min(allocated).min(4)
        })
        .max(1);
    match rayon::ThreadPoolBuilder::new()
        .num_threads(num_threads)
        .build_global()
    {
        Ok(()) => {}
        Err(e) => eprintln!("Warning: failed to initialize rayon thread pool: {e}"),
    }

    // Persistent archive snapshots remain available for lazy selections and saved views.
    let fetched = cli
        .fetch
        .as_deref()
        .map(|id| parser::fetch::fetch_structure(id, &cli.python))
        .transpose()?;
    if let Some(model) = &fetched {
        eprintln!(
            "Downloaded {} from {}{}",
            model.accession,
            if model.provider == "alphafold" {
                "AlphaFold DB"
            } else {
                "RCSB PDB"
            },
            model
                .metadata
                .get("latestVersion")
                .map(|v| format!(" (model version {v}; pLDDT colours)"))
                .unwrap_or_default()
        );
    }
    let fetched_path = fetched
        .as_ref()
        .map(|v| v.path.to_string_lossy().into_owned());
    let file_path = if let Some(path) = fetched_path.as_ref() {
        path.clone()
    } else if let Some(path) = &cli.file {
        path.clone()
    } else {
        anyhow::ensure!(
            cli.snapshot.is_none() && !cli.panel_server,
            "Load a structure before exporting"
        );
        String::new()
    };

    if let Some(path) = &cli.export_coordinates {
        anyhow::ensure!(
            !file_path.is_empty(),
            "Load a topology before exporting coordinates"
        );
        let source = visualization_state::Source {
            topology: PathBuf::from(&file_path),
            trajectory: cli.trajectory.as_ref().map(PathBuf::from),
            additional_trajectories: cli.append_trajectory.iter().map(PathBuf::from).collect(),
        };
        let mut request = coordinate_export::request(&source, None, cli.frame);
        request["path"] = serde_json::json!(exports::path(
            &path.to_string_lossy(),
            export_dir.as_deref()
        )?);
        request["selection"] = serde_json::json!(cli.export_select.as_ref().unwrap_or(&cli.select));
        request["load_stride"] = serde_json::json!(cli.load_stride);
        request["stride"] = serde_json::json!(cli.export_stride);
        if let Some(range) = &cli.export_range {
            let (first, last) = range
                .split_once(':')
                .context("Use --export-range FIRST:LAST (one-based, inclusive)")?;
            let first: usize = first.parse()?;
            let last: usize = last.parse()?;
            anyhow::ensure!(first > 0 && last >= first, "Invalid one-based frame range");
            request["first"] = serde_json::json!(first - 1);
            request["last"] = serde_json::json!(last - 1);
        }
        let mut job = coordinate_export::Job::start(&cli.python, request)?;
        loop {
            if let Some(result) = job.poll() {
                println!("{}", serde_json::to_string_pretty(&result?)?);
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        return Ok(());
    }

    let title_loading = terminal_title::Loading::new(
        !cli.no_terminal_title
            && !cli.panel_server
            && cli.snapshot.is_none()
            && !cli.trajectory_info,
    );

    // Load protein structure (dispatch by file extension)
    let lower = file_path.to_lowercase();
    let is_xyz = lower.ends_with(".xyz");
    let mut trajectory = None;
    let mut raw_static_box = None;
    let protein_result = if file_path.is_empty() {
        Ok(model::protein::Protein {
            name: "No molecule loaded".into(),
            chains: Vec::new(),
            ligands: Vec::new(),
        })
    } else if cli.trajectory.is_some()
        || std::env::var_os("TRAJCLI_REMOTE_HOST").is_some()
        || lower.ends_with(".tpr")
        || lower.ends_with(".gro")
        || cli.ions_cutoff.is_some()
        || loaded_state.as_ref().is_some_and(|s| s.reader.is_some())
    {
        let static_tpr = cli.trajectory.is_none();
        let path = cli.trajectory.as_deref().unwrap_or("-");
        let mut args = vec![
            file_path.clone(),
            path.to_string(),
            "--select".into(),
            cli.select.clone(),
            "--pbc".into(),
            if static_tpr {
                "none".into()
            } else {
                cli.pbc.clone()
            },
            "--cutoff".into(),
            cli.contact_cutoff.to_string(),
            "--load-stride".into(),
            cli.load_stride.to_string(),
        ];
        if !applying_settings
            && let Some(config) = loaded_state
                .as_ref()
                .and_then(|s| s.reader.as_ref())
                .and_then(|s| s.get("config"))
            && let Some(steps) = config.get("trajectory_steps").filter(|s| !s.is_null())
        {
            args.extend(["--trajectory-steps".into(), steps.to_string()]);
        }
        if !background_append {
            for path in &cli.append_trajectory {
                args.extend(["--append-trajectory".into(), path.clone()]);
            }
        }
        if let Some(cutoff) = cli.ions_cutoff {
            args.extend(["--ions-cutoff".into(), cutoff.to_string()]);
        }
        if let Some(around) = &cli.ions_around {
            args.extend(["--ions-around".into(), around.clone()]);
        }
        if cli.no_water_cache || static_tpr {
            args.push("--no-water-cache".into());
        }
        for (flag, value) in [
            ("--fit", &cli.align),
            ("--group-a", &cli.contact_a),
            ("--group-b", &cli.contact_b),
            ("--image-reference", &cli.image_reference),
        ] {
            if let Some(value) = value {
                args.extend([flag.into(), value.clone()]);
            }
        }
        let (mut reader, protein) = trajectory::Trajectory::open(
            &cli.python,
            &args,
            cli.fps
                .map(trajectory::speed_from_legacy_fps)
                .transpose()?
                .unwrap_or(cli.speed),
            cli.frame,
            cli.align.is_some(),
        )?;
        reader.stride = cli.stride as usize;
        reader.reverse = cli.reverse;
        reader.looping = !cli.no_loop;
        if cli.trajectory_info {
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "topology_atoms":reader.topology.atom_count, "rendered_atoms":reader.topology.atoms.len(),
                    "decoded_atoms":reader.topology.decoded_atoms, "selection":reader.topology.selection, "water_cache":reader.topology.water_cache,
                    "original_indices_1based":reader.topology.atoms.iter().map(|a| a.index+1).collect::<Vec<_>>(),
                    "segments":reader.topology.segments, "frames":reader.topology.frames,
                    "frame":reader.frame, "time_ps":reader.time_ps, "metrics":reader.metrics,
                    "units":"angstrom", "pbc":cli.pbc,
                    "pbc_kernel":reader.topology.pbc_kernel,
                    "mapping_note":"XTC contains no atom identities; full topology order must match the trajectory"
                }))?
            );
            return Ok(());
        }
        trajectory = Some(reader);
        Ok(protein)
    } else if is_xyz {
        parser::xyz::load_xyz(&file_path)
    } else {
        parser::pdb::load_structure_with_cell(&file_path).map(|(protein, cell)| {
            raw_static_box = cell;
            protein
        })
    };
    let mut protein = protein_result?;
    if cli.trajectory.is_none() && cli.ions_cutoff.is_none() {
        protein
            .ligands
            .retain(|l| l.ligand_type != model::protein::LigandType::Ion);
    }
    let native_origin = periodic::geometry_center(&protein, true);
    let static_box = raw_static_box.map(|mut corners| {
        let center = periodic::geometry_center(&protein, true);
        for point in &mut corners {
            for i in 0..3 {
                point[i] -= center[i];
            }
        }
        corners
    });
    let residue_colors = resolve_residue_colors(&protein, &cli.residue_color)?;
    eprintln!(
        "Loaded: {} ({} chains, {} residues, {} atoms{})",
        protein.name,
        protein.chains.len(),
        protein.residue_count(),
        protein.atom_count(),
        if protein.ligands.is_empty() {
            String::new()
        } else {
            format!(", {} ligands", protein.ligand_count())
        },
    );

    // Open log file if requested
    let mut logfile: Option<std::fs::File> = match &cli.log {
        Some(path) => {
            let f = std::fs::File::create(path)
                .map_err(|e| anyhow::anyhow!("cannot create log file '{}': {}", path, e))?;
            Some(f)
        }
        None => None,
    };

    // Detect connection type
    let connection_type = ConnectionType::detect();
    log!(logfile, "connection type: {:?}", connection_type);

    // Determine render mode from CLI flags
    let render_mode = if let Some(saved) = &loaded_state {
        saved.render_mode()
    } else if let Some(mode_str) = &cli.render_mode {
        match mode_str.to_ascii_lowercase().as_str() {
            "ascii" => RenderMode::Ascii,
            "braille" => RenderMode::Braille,
            "fine-dots" => RenderMode::FineDots,
            "octant" | "octants" => RenderMode::Octant,
            "quadrant" | "blocks" => RenderMode::Quadrant,
            "halfblock" | "hd" | "half-block" => RenderMode::HalfBlock,
            "fullhd" | "pixel" | "full-hd" => RenderMode::FullHD,
            _ => {
                eprintln!("Warning: unknown render mode '{}', using default", mode_str);
                RenderMode::Braille
            }
        }
    } else if cli.fullhd {
        // --fullhd / --pixel always forces FullHD regardless of SSH
        RenderMode::FullHD
    } else if cli.hd {
        RenderMode::HalfBlock
    } else {
        RenderMode::Braille
    };

    let user_explicit_color =
        std::env::args().any(|argument| argument == "--color" || argument.starts_with("--color="));

    // Parse CLI color scheme override.
    let mut color_override = match cli.color.to_ascii_lowercase().as_str() {
        "structure" => None, // default, no override needed
        "element" => Some(render::color::ColorSchemeType::Element),
        "chain" => Some(render::color::ColorSchemeType::Chain),
        "bfactor" | "b-factor" => Some(render::color::ColorSchemeType::BFactor),
        "rainbow" => Some(render::color::ColorSchemeType::Rainbow),
        "plddt" => Some(render::color::ColorSchemeType::Plddt),
        "restype" | "residuetype" | "residue-type" | "vmd" => {
            Some(render::color::ColorSchemeType::ResidueType)
        }
        "hydrophobicity" => Some(render::color::ColorSchemeType::Hydrophobicity),
        "charge" => Some(render::color::ColorSchemeType::ResidueCharge),
        "electrostatic" => Some(render::color::ColorSchemeType::Electrostatic),
        "sasa" | "accessibility" => Some(render::color::ColorSchemeType::Sasa),
        "rmsf" => Some(render::color::ColorSchemeType::Rmsf),
        "nucleotide" => Some(render::color::ColorSchemeType::Nucleotide),
        _ => {
            eprintln!(
                "Warning: unknown color scheme '{}', using structure",
                cli.color
            );
            None
        }
    };

    if !user_explicit_color && let Some(model) = &fetched {
        color_override = Some(if model.provider == "alphafold" {
            render::color::ColorSchemeType::Plddt
        } else {
            render::color::ColorSchemeType::Chain
        });
    } else if !is_xyz && !user_explicit_color && !protein.has_plddt() {
        color_override = Some(render::color::ColorSchemeType::Chain);
    }

    // Parse CLI visualization mode override.
    let user_explicit_mode = !cli.mode.eq_ignore_ascii_case("newcartoon")
        || std::env::args().any(|a| a == "--mode" || a.starts_with("--mode="));
    let mut viz_mode = match cli.mode.to_ascii_lowercase().as_str() {
        "newcartoon" => VizMode::Cartoon,
        "cartoon" => VizMode::VmdCartoon,
        "tube" => VizMode::Tube,
        "backbone" => VizMode::Backbone,
        "wireframe" => VizMode::Wireframe,
        "surface" => VizMode::Surface,
        _ => {
            eprintln!(
                "Warning: unknown visualization mode '{}', using newcartoon",
                cli.mode
            );
            VizMode::Cartoon
        }
    };

    if trajectory.is_some() && protein.chains.is_empty() && !user_explicit_mode {
        viz_mode = VizMode::Wireframe;
    }

    // XYZ files default to Element coloring + Wireframe mode unless overridden.
    let (color_override, viz_mode) = if is_xyz {
        let color = if color_override.is_none() && !user_explicit_color {
            Some(render::color::ColorSchemeType::Element)
        } else {
            color_override
        };
        let viz = if !user_explicit_mode {
            VizMode::Wireframe
        } else {
            viz_mode
        };
        (color, viz)
    } else {
        (color_override, viz_mode)
    };

    let element_colours = elements::load(&elements::config_path())?;

    // The panel server owns a persistent, terminal-independent render session.
    // It must start before raw mode, terminal probing, alternate-screen setup,
    // or the crossterm input thread so its stdout remains strict NDJSON.
    if trajectory.is_some()
        && (cli.panel_server
            || (cli.snapshot.is_some()
                && (viz_mode.uses_mesh()
                    || color_override.unwrap_or(render::color::ColorSchemeType::Structure)
                        == render::color::ColorSchemeType::Structure)))
    {
        trajectory::update_secondary(&mut protein);
    }
    if cli.panel_server {
        let output_path = cli
            .output
            .as_deref()
            .expect("clap enforces --output with --panel-server");
        let stdin = io::stdin();
        let stdout = io::stdout();
        panel_server::serve(
            protein,
            output_path,
            panel_server::PanelServerOptions {
                render_options,
                analysis_box: raw_static_box,
                width: cli.panel_width,
                height: cli.panel_height,
                color_override,
                residue_colors: residue_colors.clone(),
                viz_mode,
                user_explicit_mode,
            },
            stdin.lock(),
            stdout.lock(),
        )?;
        return Ok(());
    }

    // A snapshot is the non-interactive form of TrajCLI's FullHD pixel
    // renderer. Exit before raw mode, terminal probing, or alternate-screen
    // setup so it is safe to call from an agent tool running inside a TUI.
    if let Some(snapshot_name) = cli.snapshot.as_deref() {
        let snapshot_path = exports::path(&snapshot_name.to_string_lossy(), export_dir.as_deref())?;
        if cli.snapshot_interface_chain.is_some() && (user_explicit_color || cli.colormap.is_some())
        {
            anyhow::bail!(
                "--snapshot-interface-chain uses TrajCLI's interface palette and cannot be combined with --color / --colormap"
            );
        }
        render::snapshot::save_png(
            protein,
            &snapshot_path,
            render::snapshot::SnapshotOptions {
                render_options,
                width: cli.snapshot_width,
                height: cli.snapshot_height,
                color_override,
                colormap: cli.colormap,
                residue_colors: residue_colors.clone(),
                viz_mode,
                user_explicit_mode,
                show_ligands: !cli.snapshot_hide_ligands,
                interface_chain: cli.snapshot_interface_chain.clone(),
                show_interactions: cli.snapshot_interactions,
                transparent_contrast: cli.snapshot_transparent,
                projection: render::camera::Projection::from_name(&cli.projection),
                box_geometry: trajectory
                    .as_ref()
                    .and_then(|r| r.display_box)
                    .or(raw_static_box),
                show_box: !cli.no_box,
            },
        )?;
        eprintln!(
            "Rendered FullHD PNG: {} ({}x{})",
            snapshot_path.display(),
            cli.snapshot_width,
            cli.snapshot_height
        );
        return Ok(());
    }

    let mut font_title = title_loading.finish();

    // Get terminal dimensions before entering alternate screen
    let (mut term_cols, mut term_rows) = crossterm::terminal::size().unwrap_or((80, 24));
    log!(logfile, "terminal size: {}x{}", term_cols, term_rows);

    // Install panic hook that restores the terminal
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = mouse::capture(false);
        event::restore_keyboard_protocol();
        let _ = disable_raw_mode();
        let _ = execute!(io::stderr(), LeaveAlternateScreen);
        original_hook(info);
    }));

    struct TerminalGuard;
    impl Drop for TerminalGuard {
        fn drop(&mut self) {
            let _ = mouse::capture(false);
            event::restore_keyboard_protocol();
            let _ = disable_raw_mode();
            let _ = execute!(io::stderr(), LeaveAlternateScreen);
        }
    }
    let _terminal_guard = TerminalGuard;

    // Setup terminal before querying its capabilities.
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    event::enable_keyboard_protocol()?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;
    let mut mouse_enabled = !cli.no_mouse;
    mouse::capture(mouse_enabled)?;
    let mut mouse_drag = mouse::Drag::default();
    let mut recovery_releases_mouse = false;

    // Paint immediately using text. The sole input thread discovers graphics
    // asynchronously and keeps forwarding controls while a silent SSH terminal
    // takes the full capability timeout.
    let picker = ratatui_image::picker::Picker::halfblocks();

    // Create app with actual terminal dimensions for dynamic zoom
    let mut app = App::new(
        protein,
        AppConfig {
            analysis_box: trajectory
                .as_ref()
                .and_then(|r| r.display_box)
                .or(static_box),
            render_mode,
            viz_mode,
            user_explicit_mode,
            color_override,
            residue_colors,
        },
        term_cols,
        term_rows,
        picker,
        trajectory.is_some(),
    );
    app.secondary_dirty = trajectory.is_some();
    app.appearance.entities.elements = element_colours;
    app.color_scheme = app
        .color_scheme
        .clone()
        .with_entity_colors(app.appearance.entities.clone());
    app.has_plddt |= fetched
        .as_ref()
        .is_some_and(|model| model.provider == "alphafold");
    app.render_options = render_options;
    app.full_detail = cli.detail == "full";
    app.show_box = !cli.no_box && app.box_geometry.is_some();

    app.camera.projection = render::camera::Projection::from_name(&cli.projection);
    app.camera.distance = (app.protein.bounding_radius() * 3.0).max(10.0);
    log!(
        logfile,
        "app created: render_mode={:?} chains={} zoom={:.2}",
        app.render_mode,
        app.protein.chains.len(),
        app.camera.zoom
    );

    if let Some(reader) = trajectory.as_mut() {
        // Keep the worker's fixed frame-0 scene transform and stable camera.
        reader.playing = false;
        app.invalidate_trajectory_caches();
    }

    let mut state_source = visualization_state::Source::new(&file_path, cli.trajectory.as_deref())?;
    if !background_append {
        state_source.additional_trajectories =
            cli.append_trajectory.iter().map(PathBuf::from).collect();
    }
    if let Some(saved) = &loaded_state {
        if let Some(state) = &saved.reader {
            let reader = trajectory.as_mut().expect("saved reader started above");
            let p = saved.playback.as_ref().unwrap();
            let target = if applying_settings {
                reader.frame
            } else {
                p.frame
            };
            let aligned = if applying_settings {
                reader.aligned
            } else {
                p.aligned
            };
            let mut frame =
                reader.restore_state_now(state.clone(), applying_settings, target, aligned)?;
            saved.apply_frame(
                &mut app,
                &mut material_library,
                reader,
                &mut frame,
                applying_settings,
            )?;
            reader.recycle_positions(frame.positions);
        } else {
            saved.apply_native(
                &mut app,
                &mut material_library,
                trajectory.as_mut(),
                applying_settings,
            )?;
        }
        saved.adapt_viewport(
            &mut app,
            ui::layout::screen(Rect::new(0, 0, term_cols, term_rows))[1],
        );
    }

    // Spawn dedicated input thread — decouples input from rendering so
    // quit always works even when HD rendering is slow
    let mut graphics_pending = true;
    let mut pending_pixel_view = app.render_mode == RenderMode::FullHD;
    if pending_pixel_view {
        app.render_mode = RenderMode::Braille;
    }
    terminal_graphics::query()?;
    let (input_rx, quit_flag, input_thread) = event::spawn_input_thread(render_mode);

    let interaction_trace = interaction_trace::Trace::from_env();

    // Main loop
    let mut frame_count: u64 = 0;
    // Track how long the previous terminal.draw() took so we can skip frames
    // when rendering is too slow (prevents PTY buffer saturation & freezes).
    let mut last_draw_duration = Duration::ZERO;
    if let Some(map) = cli.colormap {
        app.set_colormap(Some(map));
    }
    if let Some(style) = cli.nucleotide_style {
        app.render_options.nucleotide_style = style;
    }
    let mut nucleotide_menu: Option<fuzzy::Finder> = None;
    let mut appearance_menu: Option<appearance::Menu> = None;
    let mut material_menu: Option<group_material_menu::Menu> = None;
    let mut pending_group_materials: Option<layers::State> = None;
    let mut binding_menu: Option<binding_menu::Menu> = None;
    let mut settings_open = false;
    let mut settings_row = 0;
    let mut settings_axes_picker = false;
    let mut settings_notice = fuzzy::load_preferences()
        .err()
        .map_or_else(String::new, |e| {
            format!("Search preference not loaded: {e}")
        });
    let mut settings_finder: Option<fuzzy::Finder> = None;
    let mut states = visualization_state::Manager::default();
    let mut history = history::History::default();
    let mut backups = backup::Scheduler::new(backup::Settings::load()?, Instant::now());
    let mut downloads_requested = false;
    let mut selections =
        scene_selection::Controller::new(cli.python.clone(), file_path.clone(), native_origin);
    let mut command_bar = command_bar::Bar::default();
    let mut seek_input: Option<String> = None;
    let mut seek_cursor = text_input::Cursor::default();
    let mut stride_input = false;
    let mut resume_after_stride = false;
    let mut previous_render_mode = render_mode;
    let mut trajectory_header = ui::header::TrajectoryHeader::default();
    let mut geometry_version = 0u64;
    let mut recorder = recording::Recorder::new(export_dir.clone(), cli.record_style);
    recorder.quality = app.render_options.quality;
    let mut screenshot = screenshot::Capture::new(export_dir.clone(), cli.screenshot_style);
    let mut coordinate_export = coordinate_export::Menu::new(export_dir.clone());
    let mut picking = picking::Controller::default();
    let mut images_menu = periodic_images::Menu::default();
    let mut hover_reporting = false;
    let mut last_viewport = ratatui::layout::Rect::default();
    let mut quit_after_background = false;
    let mut immediate_quit = false;
    let mut quit_menu = quit_menu::Menu::default();
    let mut quit_save_started = false;
    let mut memory_menu = memory_recovery::Menu::default();
    let mut recording_framebuffer = render::framebuffer::Framebuffer::new(1, 1);
    let mut guide = ui::help_overlay::Guide::default();
    if cli.tutorial
        || (!cli.no_tutorial
            && crate::branding::var_os("TRAJCLI_NO_TUTORIAL").is_none()
            && tutorial::should_show())
    {
        guide.start_tutorial(true);
        app.show_help = true;
    }
    let mut data_menu = data_menu::Menu::default();
    let mut pending_append: Option<(Vec<String>, u32)> = None;
    let mut pending_replacement: Option<data_menu::Plan> = None;
    if background_append && let Some(reader) = trajectory.as_mut() {
        reader.append(cli.append_trajectory.clone(), cli.load_stride)?;
        data_menu.open = true;
        data_menu.loading = true;
    }
    let mut pending_analysis: Option<bool> = None;
    let mut viewport_cache = ui::viewport::TextViewportCache::default();
    let mut size_checked = Instant::now();
    let mut last_paint: Option<Instant> = None;
    loop {
        // Fresh input after idle paints immediately. During continuous paused
        // interaction, cap output at 60 Hz so pointer packets cannot flood the
        // terminal faster than it can consume frames. All actions still apply.
        if trajectory.as_ref().is_none_or(|r| !r.playing)
            && !recorder.active()
            && let Some(remaining) = last_paint
                .and_then(|at| Duration::from_secs_f64(1.0 / 60.0).checked_sub(at.elapsed()))
        {
            std::thread::sleep(remaining);
        }
        let iteration_start = Instant::now();
        let mut recording_changed =
            recorder.poll() | screenshot.poll() | coordinate_export.poll() | history.poll_notice();
        if recorder.take_completed() | screenshot.take_completed() {
            font_title.export_saved();
        }
        font_title.update(app.render_mode);
        if let Some(reader) = trajectory.as_mut() {
            recording_changed |= reader.poll_diagnostics();
        }
        recording_changed |= selections.poll(&mut trajectory);
        recording_changed |= data_menu.poll();
        if let Some(paths) = data_menu.command_append.take() {
            pending_append = Some(paths);
            selections.ensure_backend(&mut trajectory);
        }

        if pending_append.is_some()
            && let Some(reader) = trajectory.as_mut()
            && !reader.is_busy()
            && let (paths, step) = pending_append.take().unwrap()
            && let Err(error) = reader.append(paths, step)
        {
            data_menu.loading = false;
            data_menu.notice = error.to_string();
            data_menu.command_finished(Err(error.to_string()));
        }
        if data_menu.loading
            && !data_menu.replacing()
            && pending_append.is_none()
            && pending_replacement.is_none()
            && trajectory.as_ref().is_some_and(|r| !r.appending)
        {
            data_menu.loading = false;
            data_menu.notice = trajectory
                .as_ref()
                .and_then(|r| r.error.clone())
                .unwrap_or_else(|| "Trajectories loaded. Esc returns to the viewer.".into());
            data_menu.command_finished(if trajectory.as_ref().is_some_and(|r| r.error.is_some()) {
                Err(data_menu.notice.clone())
            } else {
                Ok(())
            });
            recording_changed = true;
        }
        if !quit_menu.open
            && let Some(result) = data_menu.poll_loaded()
        {
            recording_changed = true;
            match result {
                Err(error) => {
                    data_menu.notice = format!("Load failed: {error:#}");
                    data_menu.command_finished(Err(data_menu.notice.clone()));
                }
                Ok(loaded) => {
                    picking = picking::Controller::default();
                    let picker = std::mem::replace(
                        &mut app.picker,
                        ratatui_image::picker::Picker::halfblocks(),
                    );
                    let options = app.render_options;
                    let mut next = App::new(
                        loaded.protein,
                        AppConfig {
                            analysis_box: loaded.cell,
                            render_mode: app.render_mode,
                            viz_mode: app.viz_mode,
                            user_explicit_mode: true,
                            color_override: Some(if loaded.plan.confidence {
                                render::color::ColorSchemeType::Plddt
                            } else {
                                render::color::ColorSchemeType::Chain
                            }),
                            residue_colors: Default::default(),
                        },
                        term_cols,
                        term_rows,
                        picker,
                        loaded.reader.is_some(),
                    );
                    next.appearance.entities.elements = app.appearance.entities.elements.clone();
                    next.color_scheme = next
                        .color_scheme
                        .clone()
                        .with_entity_colors(next.appearance.entities.clone());
                    next.render_options = options;
                    next.render_options.base_visible = true;
                    pending_group_materials = None;
                    next.show_box = next.box_geometry.is_some();
                    next.connection_type = app.connection_type;
                    state_source = visualization_state::Source::new(
                        &loaded.plan.topology,
                        loaded.plan.trajectories.first().map(String::as_str),
                    )?;
                    state_source.additional_trajectories = loaded
                        .plan
                        .trajectories
                        .iter()
                        .skip(1)
                        .map(PathBuf::from)
                        .collect();
                    selections = scene_selection::Controller::new(
                        cli.python.clone(),
                        loaded.plan.topology,
                        loaded.origin,
                    );
                    trajectory = loaded.reader;
                    app = next;
                    app.needs_clear = true;
                    pending_append = None;
                    pending_analysis = None;
                    states = visualization_state::Manager::default();
                    trajectory_header = Default::default();
                    geometry_version = geometry_version.wrapping_add(1);
                    data_menu.open = false;
                    data_menu.command_finished(Ok(()));
                    recording_changed = true;
                }
            }
        }
        if data_menu.replacing() {
            recording_changed = true;
        }
        if let Some(error) = selections.initialization_error.take() {
            commands.backend_failed(&error);
            if pending_append.take().is_some() {
                data_menu.loading = false;
                data_menu.notice = error.clone();
            }
            states.fail(error);
        }
        recording_changed |= states.poll(&mut trajectory);
        backups.observe(&states);
        if let Some(refusal) = resources::take_refusal() {
            memory_menu.show(refusal);
            recording_changed = true;
        }
        if memory_menu.waiting
            && !states.busy()
            && !recorder.busy()
            && !screenshot.busy()
            && coordinate_export.job.is_none()
            && !data_menu.replacing()
            && trajectory.as_ref().is_none_or(|r| !r.is_busy())
        {
            if memory_menu.saving {
                if states.message.starts_with("Saved ") {
                    match memory_menu.saved() {
                        Ok(true) => app.should_quit = true,
                        Ok(false) => {}
                        Err(error) => memory_menu.fail(format!("Restart failed: {error:#}")),
                    }
                } else {
                    memory_menu.fail(format!("Save failed: {}", states.message));
                }
            } else {
                match states.execute(
                    visualization_state::Action::Save(memory_menu.path(), true),
                    &mut app,
                    &mut material_library,
                    &mut trajectory,
                    &state_source,
                    last_viewport,
                ) {
                    Ok(_) => memory_menu.saving = true,
                    Err(error) => memory_menu.fail(format!("Save failed: {error:#}")),
                }
            }
            recording_changed = true;
        }

        if quit_menu.waiting && !states.busy() && trajectory.as_ref().is_none_or(|r| !r.is_busy()) {
            if quit_save_started {
                quit_menu.waiting = false;
                quit_save_started = false;
                if states.message.starts_with("Saved ") {
                    quit_menu.open = false;
                    app.should_quit = true;
                } else {
                    quit_menu.message = format!("Save failed; session kept: {}", states.message);
                }
            } else {
                match states.execute(
                    visualization_state::Action::Save(backup::state_path(), true),
                    &mut app,
                    &mut material_library,
                    &mut trajectory,
                    &state_source,
                    last_viewport,
                ) {
                    Ok(_) => quit_save_started = true,
                    Err(error) => {
                        quit_menu.waiting = false;
                        quit_menu.message = format!("Save failed; session kept: {error:#}");
                    }
                }
            }
        }
        if pending_replacement.is_some() && !states.busy() && !quit_menu.open && !memory_menu.open {
            let plan = pending_replacement.take().unwrap();
            data_menu.loading = false;
            if data_menu.open && states.message.starts_with("Saved ") {
                if let Err(error) = data_menu.start_replace(
                    plan,
                    cli.python.clone(),
                    cli.pbc.clone(),
                    !cli.no_water_cache,
                ) {
                    data_menu.notice = error.to_string();
                }
            } else if data_menu.open {
                data_menu.notice = format!("Save failed; current session kept: {}", states.message);
            }
        }
        if quit_after_background {
            recorder.finish_for_quit();
        }
        if quit_after_background && !recorder.busy() && !states.busy() && !screenshot.busy() {
            app.should_quit = true;
        }
        // Give input a bounded turn, then paint before taking more queued work.
        let input_start = Instant::now();
        let mut input_count = 0;
        let mut had_input = false;
        let mut resized = None;
        while (input_count == 0 || input_start.elapsed() < Duration::from_millis(4))
            && let Ok((received, app_event)) = input_rx.try_recv()
        {
            input_count += 1;
            if let Some(trace) = &interaction_trace {
                trace.input(received, &app_event);
            }
            had_input = true;
            history.environment = history::Environment::capture(
                mouse_enabled,
                &bindings,
                keyboard_layout,
                backups.settings,
                recorder.style,
                recorder.quality,
                export_dir.clone(),
            );
            let is_mouse_up = matches!(&app_event,event::AppEvent::Mouse(m) if matches!(m.kind,crossterm::event::MouseEventKind::Up(_)));
            let record_input = match &app_event {
                event::AppEvent::Key(k) => {
                    !command_bar.open && k.kind != crossterm::event::KeyEventKind::Release
                }
                event::AppEvent::Mouse(m) => {
                    !matches!(m.kind, crossterm::event::MouseEventKind::Moved)
                }
                _ => false,
            };
            if matches!(&app_event,event::AppEvent::Key(k) if k.kind!=crossterm::event::KeyEventKind::Release)
            {
                history.release_gesture();
                history.environment = history::Environment::capture(
                    mouse_enabled,
                    &bindings,
                    keyboard_layout,
                    backups.settings,
                    recorder.style,
                    recorder.quality,
                    export_dir.clone(),
                );
                history.finish(
                    &app,
                    &material_library,
                    trajectory.as_ref(),
                    &state_source,
                    last_viewport,
                    selections.text_entry()
                        || material_menu.as_ref().is_some_and(|m| m.text_entry())
                        || appearance_menu.as_ref().is_some_and(|m| m.text_entry()),
                );
            }
            if record_input {
                let gesture = matches!(&app_event,event::AppEvent::Mouse(m) if matches!(m.kind,crossterm::event::MouseEventKind::Down(_)|crossterm::event::MouseEventKind::Drag(_)));
                let camera = match &app_event {
                    event::AppEvent::Mouse(m) => matches!(
                        m.kind,
                        crossterm::event::MouseEventKind::Drag(_)
                            | crossterm::event::MouseEventKind::ScrollUp
                            | crossterm::event::MouseEventKind::ScrollDown
                    ),
                    event::AppEvent::Key(k) => {
                        material_menu.is_none()
                            && appearance_menu.is_none()
                            && !selections.is_open()
                            && !settings_open
                            && !states.open
                            && !app.show_help
                            && bindings
                                .translate(shortcuts::normalize(*k))
                                .is_some_and(|k| {
                                    matches!(
                                        k.code,
                                        KeyCode::Left
                                            | KeyCode::Right
                                            | KeyCode::Up
                                            | KeyCode::Down
                                            | KeyCode::Char(
                                                'u' | 'i'
                                                    | 'w'
                                                    | 's'
                                                    | 'a'
                                                    | 'd'
                                                    | 'y'
                                                    | 'x'
                                                    | 'r'
                                                    | 'O'
                                            )
                                    )
                                })
                    }
                    _ => false,
                };
                let label = if material_menu.is_some() {
                    "material setting".into()
                } else if appearance_menu.is_some() {
                    "appearance setting".into()
                } else if selections.is_open() {
                    "selection or layer".into()
                } else if settings_open {
                    "viewer setting".into()
                } else if images_menu.open {
                    "periodic images".into()
                } else {
                    match &app_event {
                        event::AppEvent::Key(k) => bindings.history_label(shortcuts::normalize(*k)),
                        _ => "mouse drag or scroll".into(),
                    }
                };
                history.begin(
                    &app,
                    &material_library,
                    trajectory.as_ref(),
                    &state_source,
                    last_viewport,
                    &label,
                    camera,
                    gesture,
                );
            }
            if is_mouse_up {
                history.release_gesture();
            }
            'input_event: {
                match app_event {
                    event::AppEvent::GraphicsReady(picker) => {
                        log!(
                            logfile,
                            "picker: protocol={:?} font_size={:?}",
                            picker.protocol_type(),
                            picker.font_size()
                        );
                        app.finish_graphics_detection(
                            *picker,
                            pending_pixel_view,
                            term_cols,
                            term_rows,
                        );
                        graphics_pending = false;
                        pending_pixel_view = false;
                    }
                    event::AppEvent::Resize(cols, rows) => {
                        resized = Some((cols, rows));
                    }
                    event::AppEvent::Mouse(mouse) => {
                        if command_bar.open {
                            command_bar.mouse(mouse, Rect::new(0, 0, term_cols, term_rows));
                            mouse_drag.reset();
                            break 'input_event;
                        }
                        if mouse_enabled
                            && !command_bar.open
                            && !commands.owns_scene()
                            && !quit_menu.open
                            && !memory_menu.open
                            && nucleotide_menu.is_none()
                            && !data_menu.open
                            && !app.show_help
                            && !settings_open
                            && !images_menu.open
                            && !states.open
                            && !states.busy()
                            && !recorder.active()
                            && !screenshot.is_open()
                            && !coordinate_export.open
                            && !recorder.modal()
                        {
                            let whole = Rect::new(0, 0, term_cols, term_rows);
                            if let Some(menu) = material_menu.as_mut() {
                                menu.mouse(mouse, whole, &mut material_library, &mut app);
                            } else if let Some(menu) = appearance_menu.as_mut() {
                                menu.mouse(mouse, whole, &mut app);
                            } else {
                                selections.mouse(mouse, whole);
                            }
                        }
                        if mouse_enabled
                            && !command_bar.open
                            && !commands.owns_scene()
                            && !quit_menu.open
                            && !memory_menu.open
                            && nucleotide_menu.is_none()
                            && !data_menu.open
                            && !app.show_help
                            && !settings_open
                            && !images_menu.open
                            && !states.open
                            && !states.busy()
                            && !recorder.active()
                            && material_menu.is_none()
                            && nucleotide_menu.is_none()
                            && appearance_menu.is_none()
                            && !selections.is_open()
                            && !screenshot.is_open()
                            && !coordinate_export.open
                            && !recorder.modal()
                        {
                            let whole = Rect::new(0, 0, term_cols, term_rows);
                            picking.source(&state_source.topology);
                            let (handled, action) = picking.mouse(
                                mouse,
                                whole,
                                last_viewport,
                                picking::Scene {
                                    app: &app,
                                    reader: trajectory.as_ref(),
                                    cache: &viewport_cache,
                                    geometry: geometry_version,
                                },
                            );
                            if let Some(action) = action {
                                selections.open_picked(
                                    action,
                                    &mut trajectory,
                                    &app,
                                    &material_library,
                                );
                            }
                            if handled {
                                mouse_drag.reset();
                                break 'input_event;
                            }
                            let (fw, fh) = app.picker.font_size();
                            let graphics = app.render_mode == RenderMode::FullHD
                                && app.picker.protocol_type()
                                    != ratatui_image::picker::ProtocolType::Halfblocks
                                && fw > 0
                                && fh > 0;
                            mouse_drag.handle(
                                mouse,
                                last_viewport,
                                if graphics {
                                    [f64::from(fw), f64::from(fh)]
                                } else {
                                    [2.0, 4.0]
                                },
                                &mut app,
                            );
                        } else {
                            mouse_drag.reset();
                        }
                    }
                    event::AppEvent::Key(key) => {
                        if key.kind == crossterm::event::KeyEventKind::Release {
                            break 'input_event;
                        }
                        picking.source(&state_source.topology);
                        let key = shortcuts::normalize(key);
                        let command = bindings.translate(key).map(|k| k.code);
                        let shifted_undo = key
                            .modifiers
                            .contains(crossterm::event::KeyModifiers::CONTROL)
                            && key
                                .modifiers
                                .contains(crossterm::event::KeyModifiers::SHIFT)
                            && matches!(key.code, KeyCode::Char('z' | 'Z'));
                        let editing = seek_input.is_some()
                            || selections.text_entry()
                            || states.text_entry()
                            || screenshot.text_entry()
                            || recorder.text_entry()
                            || coordinate_export.open
                            || data_menu.open
                            || binding_menu.is_some()
                            || appearance_menu.as_ref().is_some_and(|m| m.text_entry())
                            || material_menu.as_ref().is_some_and(|m| m.text_entry());
                        if (command == Some(KeyCode::Char('↶'))
                            || command == Some(KeyCode::Char('↷'))
                            || shifted_undo)
                            && !editing
                            && (!command_bar.open || command_bar.input.is_empty())
                            && !quit_menu.open
                            && !memory_menu.open
                            && !(shortcuts::ctrl(key, 'y') && screenshot.is_open())
                        {
                            history.release_gesture();
                            history.environment = history::Environment::capture(
                                mouse_enabled,
                                &bindings,
                                keyboard_layout,
                                backups.settings,
                                recorder.style,
                                recorder.quality,
                                export_dir.clone(),
                            );
                            history.finish(
                                &app,
                                &material_library,
                                trajectory.as_ref(),
                                &state_source,
                                last_viewport,
                                false,
                            );
                            selections.close_menus();
                            images_menu.open = false;
                            states.open = false;
                            screenshot.dismiss();
                            recorder.dismiss_setup();
                            appearance_menu = None;
                            material_menu = None;
                            nucleotide_menu = None;
                            settings_open = false;
                            settings_finder = None;
                            app.show_help = false;
                            let text = if shifted_undo || command == Some(KeyCode::Char('↷')) {
                                "redo"
                            } else {
                                "undo"
                            };
                            if let Err(error) = commands.submit(vec![text.into()], None) {
                                commands.message = format!("{error:#}");
                                commands.failed = true;
                            }
                            break 'input_event;
                        }
                        if command_bar.open
                            && !shortcuts::plain(key)
                            && matches!(command, Some(KeyCode::Char('?' | '†' | '!')))
                        {
                            command_bar.open = false;
                            app.needs_clear = true;
                        }
                        if command_bar.open {
                            if shortcuts::ctrl(key, 'r') {
                                if let Err(error) = commands.submit(vec!["ask retry".into()], None)
                                {
                                    commands.message = format!("{error:#}");
                                    commands.failed = true;
                                }
                                break 'input_event;
                            }
                            command_bar.refresh(command_completion::candidates(
                                command_bar.prefix(),
                                &app,
                                &material_library,
                                trajectory.as_ref(),
                            ));
                            let reviewing = command_bar.reviewing;
                            if let Some(line) = command_bar.handle(key) {
                                let reviewed = reviewing && !line.trim_start().starts_with("ask ");
                                let result = if reviewed {
                                    commands.submit_reviewed(&line)
                                } else {
                                    if reviewing {
                                        commands.discard_language();
                                    }
                                    commands.submit(vec![line.clone()], None)
                                };
                                if let Err(error) = result {
                                    commands.message = format!("{error:#}");
                                    commands.failed = true;
                                    if reviewed {
                                        command_bar.review(line);
                                    }
                                }
                            } else if reviewing && !command_bar.reviewing {
                                commands.discard_language();
                            }
                            if !command_bar.open {
                                app.needs_clear = true;
                            }
                            break 'input_event;
                        }
                        if command == Some(KeyCode::Char('/'))
                            && !app.show_help
                            && !settings_open
                            && !images_menu.open
                            && !selections.is_open()
                            && appearance_menu.is_none()
                            && material_menu.is_none()
                            && nucleotide_menu.is_none()
                            && !data_menu.open
                            && !states.open
                            && !screenshot.is_open()
                            && !coordinate_export.open
                            && !recorder.modal()
                            && !quit_menu.open
                            && !memory_menu.open
                            && seek_input.is_none()
                            && binding_menu.is_none()
                        {
                            command_bar.show();
                            app.needs_clear = true;
                            break 'input_event;
                        }
                        if commands.owns_scene()
                            && !shortcuts::ctrl(key, 'c')
                            && !matches!(command, Some(KeyCode::Char('q' | '!')))
                            && !quit_menu.open
                            && !memory_menu.open
                        {
                            break 'input_event;
                        }
                        if command == Some(KeyCode::Char('!')) {
                            immediate_quit = true;
                            app.should_quit = true;
                            break 'input_event;
                        }
                        if shortcuts::ctrl(key, 'c') || command == Some(KeyCode::Char('q')) {
                            if quit_menu.open {
                                quit_menu.handle(crossterm::event::KeyEvent::from(KeyCode::Esc));
                            } else {
                                quit_menu.show();
                            }
                            if let Some(reader) = trajectory.as_mut() {
                                reader.playing = false;
                            }
                            break 'input_event;
                        }
                        if quit_menu.open {
                            if let Some(action) = quit_menu.handle(key) {
                                match action {
                                    quit_menu::Action::Discard => {
                                        quit_menu.open = false;
                                        app.should_quit = true;
                                        break 'input_event;
                                    }
                                    quit_menu::Action::Save => {
                                        if state_source.topology.as_os_str().is_empty() {
                                            quit_menu.open = false;
                                            app.should_quit = true;
                                            break 'input_event;
                                        }
                                        quit_menu.waiting = true;
                                        quit_menu.message = "Saving latest session backup…".into();
                                        quit_save_started = false;
                                    }
                                }
                            }
                            break 'input_event;
                        }
                        if memory_menu.open {
                            if memory_menu.handle(key) {
                                recorder.finish_for_quit();
                                if let Some(reader) = trajectory.as_mut() {
                                    reader.playing = false;
                                }
                            }
                            break 'input_event;
                        }
                        if command == Some(KeyCode::Char('†')) {
                            if app.show_help && guide.tutorial_active() {
                                if guide.handle(
                                    crossterm::event::KeyEvent::from(KeyCode::Esc),
                                    &bindings,
                                    terminal.size()?,
                                ) {
                                    app.show_help = false;
                                }
                            } else {
                                guide.start_tutorial(!app.show_help);
                                app.show_help = true;
                            }
                            break 'input_event;
                        }
                        if !app.show_help
                            && bindings
                                .translate(key)
                                .is_some_and(|k| k.code == KeyCode::Char('?'))
                        {
                            app.show_help = true;
                            break 'input_event;
                        }
                        // Export dialogs own their quality override; other windows change the scene.
                        if shortcuts::ctrl(key, 'q')
                            && !screenshot.is_open()
                            && !coordinate_export.open
                            && !recorder.configuring()
                        {
                            app.render_options.quality = app.render_options.quality.next();
                            break 'input_event;
                        }
                        log!(logfile, "key: {:?}", key.code);
                        if app.show_help {
                            if guide.handle(key, &bindings, terminal.size()?) {
                                app.show_help = false;
                            }
                            break 'input_event;
                        }
                        if data_menu.open {
                            let key = if shortcuts::ctrl(key, 'o') {
                                crossterm::event::KeyEvent::from(KeyCode::Esc)
                            } else {
                                key
                            };
                            if let Some(action) = data_menu.handle(
                                key,
                                &cli.python,
                                &state_source.topology,
                                trajectory.as_mut(),
                            ) {
                                match action {
                                    data_menu::Action::Replace(plan) => {
                                        if let Err(error) = data_menu.start_replace(
                                            plan,
                                            cli.python.clone(),
                                            cli.pbc.clone(),
                                            !cli.no_water_cache,
                                        ) {
                                            data_menu.notice = error.to_string();
                                        }
                                    }
                                    data_menu::Action::SaveThenReplace(plan) => {
                                        match states.execute(
                                            visualization_state::Action::Save(
                                                backup::state_path(),
                                                true,
                                            ),
                                            &mut app,
                                            &mut material_library,
                                            &mut trajectory,
                                            &state_source,
                                            last_viewport,
                                        ) {
                                            Ok(_) => {
                                                pending_replacement = Some(plan);
                                                data_menu.loading = true;
                                                data_menu.replacement_progress =
                                                    "Saving the current session backup…".into();
                                            }
                                            Err(error) => {
                                                data_menu.notice = format!(
                                                    "Save failed; current session kept: {error:#}"
                                                )
                                            }
                                        }
                                    }
                                    data_menu::Action::Append(paths, step) => {
                                        pending_append = Some((paths, step));
                                        selections.ensure_backend(&mut trajectory);
                                    }
                                }
                            }
                            if !data_menu.open {
                                pending_append = None;
                                pending_replacement = None;
                            }
                            break 'input_event;
                        }
                        if shortcuts::ctrl(key, 'o')
                            && !settings_open
                            && !images_menu.open
                            && !states.open
                            && !states.busy()
                            && !recorder.active()
                            && material_menu.is_none()
                            && nucleotide_menu.is_none()
                            && appearance_menu.is_none()
                            && !selections.is_open()
                            && !screenshot.is_open()
                            && !coordinate_export.open
                            && !recorder.modal()
                            && seek_input.is_none()
                        {
                            if let Some(reader) = trajectory.as_mut() {
                                reader.playing = false;
                            }
                            data_menu.show(&state_source.topology);
                            break 'input_event;
                        }
                        if shortcuts::ctrl(key, 'f')
                            && !settings_open
                            && !images_menu.open
                            && !states.open
                            && !states.busy()
                            && !recorder.active()
                            && material_menu.is_none()
                            && nucleotide_menu.is_none()
                            && appearance_menu.is_none()
                            && !selections.is_open()
                            && !screenshot.is_open()
                            && !coordinate_export.open
                            && !recorder.modal()
                            && seek_input.is_none()
                        {
                            app.show_help = true;
                            guide.handle(key, &bindings, terminal.size()?);
                            break 'input_event;
                        }
                        if let Some(menu) = &mut binding_menu {
                            if let Some(next) = menu.handle(key, &bindings) {
                                bindings = next;
                            }
                            if !menu.open {
                                binding_menu = None;
                            }
                            break 'input_event;
                        }
                        if settings_open {
                            let key = shortcuts::menu_key(
                                key,
                                command,
                                KeyCode::Char('D'),
                                settings_finder.is_some(),
                            );
                            if let Some(finder) = &mut settings_finder {
                                if let Some(choice) = finder.handle(key) {
                                    if let Some(row) = choice {
                                        if settings_axes_picker {
                                            app.render_options.axes.position =
                                                render::axes::Position::ALL[row];
                                        } else {
                                            settings_row = settings::ROWS[row];
                                        }
                                    }
                                    settings_finder = None;
                                    settings_axes_picker = false;
                                }
                                break 'input_event;
                            }
                            if shortcuts::ctrl(key, 'f') {
                                settings_finder = Some(fuzzy::Finder::new(
                                    "settings",
                                    [
                                        "Download folder",
                                        "Mouse capture",
                                        "Keyboard layout",
                                        "Keyboard bindings",
                                        "Search wildcards",
                                        "Silhouette outlines",
                                        "Outline width",
                                        "Outline depth jump",
                                        "Flat colours",
                                        "Automatic backup",
                                        "Backup interval",
                                        "Back up now",
                                        "System axes",
                                        "Axes position",
                                    ]
                                    .iter()
                                    .map(|s| s.to_string())
                                    .collect(),
                                ));
                                break 'input_event;
                            }
                            if key
                                .modifiers
                                .contains(crossterm::event::KeyModifiers::CONTROL)
                                && key.code == KeyCode::Char('c')
                            {
                                app.should_quit = true;
                            }
                            let Some(key) = shortcuts::list_key(key) else {
                                break 'input_event;
                            };
                            match key.code {
                                KeyCode::Esc => settings_open = false,
                                KeyCode::Up => settings_row = settings::step(settings_row, -1),
                                KeyCode::Down => settings_row = settings::step(settings_row, 1),
                                KeyCode::Left | KeyCode::Right if settings_row == 2 => {
                                    let layout = keyboard_layout.other();
                                    let result = keybindings::KeyBindings::from_map(
                                        layout,
                                        bindings.overrides(keyboard_layout),
                                    )
                                    .and_then(|next| {
                                        layout.remember()?;
                                        Ok(next)
                                    });
                                    match result {
                                        Ok(next) => {
                                            keyboard_layout = layout;
                                            bindings = next;
                                            settings_notice =
                                                "Keyboard layout remembered for future sessions"
                                                    .into();
                                        }
                                        Err(error) => {
                                            settings_notice =
                                                format!("Keyboard unchanged: {error:#}")
                                        }
                                    }
                                }
                                KeyCode::Left | KeyCode::Right | KeyCode::Char(' ')
                                    if settings_row == 13 =>
                                {
                                    settings_notice = match fuzzy::remember_wildcards(!fuzzy::wildcards()) {
                                    Ok(()) => "Search wildcard preference remembered; molecular selection expressions keep MDAnalysis syntax".into(),
                                    Err(e) => format!("Search preference unchanged: {e}"),
                                };
                                }
                                KeyCode::Left | KeyCode::Right | KeyCode::Char(' ')
                                    if settings_row == 1 =>
                                {
                                    mouse_enabled = !mouse_enabled;
                                    mouse::capture(mouse_enabled)?;
                                    mouse_drag.reset();
                                }
                                KeyCode::Enter | KeyCode::Right if settings_row == 12 => {
                                    binding_menu = Some(binding_menu::Menu::new(keyboard_layout));
                                }
                                KeyCode::Enter if settings_row == 11 => {
                                    settings_axes_picker = true;
                                    settings_finder = Some(fuzzy::Finder::new(
                                        "Axes position",
                                        render::axes::Position::ALL
                                            .iter()
                                            .map(|p| p.label().to_owned())
                                            .collect(),
                                    ));
                                }
                                KeyCode::Enter if settings_row == 9 => {
                                    backups.request();
                                    settings_notice = "Backup requested".into();
                                }
                                KeyCode::Char(' ')
                                | KeyCode::Left
                                | KeyCode::Right
                                | KeyCode::Char('r')
                                    if (7..=8).contains(&settings_row) =>
                                {
                                    let mut next = backups.settings;
                                    next.edit(key, settings_row);
                                    match next.save() {
                                        Ok(()) => {
                                            backups.configure(next, Instant::now());
                                            settings_notice = "Backup preference remembered".into();
                                        }
                                        Err(e) => settings_notice = e.to_string(),
                                    }
                                }
                                KeyCode::Enter if settings_row == 0 => {
                                    font_title.configure_downloads();
                                    downloads_requested = true;
                                }
                                KeyCode::Char('s') => {
                                    material_library.silhouette = app.render_options.silhouette;
                                    material_library.flat_colours = app.render_options.flat_colours;
                                    material_library.axes = app.render_options.axes;
                                    settings_notice = match material_library.save(&material_path) {
                                        Ok(()) => "Saved rendering choices for future runs".into(),
                                        Err(e) => e.to_string(),
                                    };
                                }
                                _ => {
                                    settings::edit_rendering(
                                        key,
                                        settings_row,
                                        &mut app.render_options,
                                    );
                                    material_library.silhouette = app.render_options.silhouette;
                                    material_library.flat_colours = app.render_options.flat_colours;
                                    material_library.axes = app.render_options.axes;
                                }
                            }
                            break 'input_event;
                        }
                        if states.open {
                            let key = shortcuts::menu_key(
                                key,
                                command,
                                KeyCode::Char('U'),
                                states.text_entry(),
                            );
                            if key.code == KeyCode::Char('c')
                                && key
                                    .modifiers
                                    .contains(crossterm::event::KeyModifiers::CONTROL)
                            {
                                app.should_quit = true;
                                states.open = false;
                                break 'input_event;
                            }
                            if let Some(action) = states.handle(key) {
                                match states.execute(
                                    action,
                                    &mut app,
                                    &mut material_library,
                                    &mut trajectory,
                                    &state_source,
                                    last_viewport,
                                ) {
                                    Ok(true) => selections.ensure_backend(&mut trajectory),
                                    Ok(false) => {}
                                    Err(error) => states.fail(error.to_string()),
                                }
                            }
                            break 'input_event;
                        }
                        let coordinate_key = if coordinate_export.open && shortcuts::ctrl(key, 'y')
                        {
                            crossterm::event::KeyEvent::from(KeyCode::Esc)
                        } else {
                            key
                        };
                        if coordinate_export.handle(
                            coordinate_key,
                            &cli.python,
                            &state_source,
                            &app,
                            trajectory.as_ref(),
                        ) {
                            break 'input_event;
                        }
                        if screenshot.is_open() && shortcuts::ctrl(key, 'y') {
                            selections.ensure_backend(&mut trajectory);
                            if let Some(reader) = trajectory.as_mut() {
                                reader.playing = false;
                            }
                            coordinate_export.show(trajectory.as_ref().map_or(0, |r| r.frame));
                            break 'input_event;
                        }
                        let screenshot_key = shortcuts::menu_key(
                            key,
                            command,
                            KeyCode::Char('H'),
                            screenshot.text_entry(),
                        );
                        if screenshot.handle(screenshot_key, &app, last_viewport, &viewport_cache) {
                            break 'input_event;
                        }
                        let recorder_key = shortcuts::menu_key(
                            key,
                            command,
                            KeyCode::Char('V'),
                            recorder.text_entry(),
                        );
                        if recorder.handle(recorder_key, last_viewport) {
                            recorder.start_requested(&app, last_viewport);
                            break 'input_event;
                        }
                        if let Some(menu) = nucleotide_menu.as_mut() {
                            let key = shortcuts::menu_key(
                                key,
                                command,
                                KeyCode::Char('~'),
                                menu.text_entry(),
                            );
                            if let Some(choice) = menu.handle(key) {
                                if let Some(i) = choice {
                                    app.set_nucleotide_style(render::nucleotides::Style::ALL[i]);
                                }
                                nucleotide_menu = None;
                            }
                            break 'input_event;
                        }
                        if let Some(menu) = material_menu.as_mut() {
                            menu.refresh(trajectory.as_ref(), &app);
                            let key = shortcuts::menu_key(
                                key,
                                command,
                                KeyCode::Char('K'),
                                menu.text_entry(),
                            );
                            menu.handle(key, &mut material_library, &mut app);
                            if let Some(state) = menu.pending.take() {
                                pending_group_materials = Some(state);
                            }
                            if !menu.open {
                                material_menu = None;
                            }
                            break 'input_event;
                        }
                        if let Some(menu) = appearance_menu.as_mut() {
                            let key = shortcuts::menu_key(
                                key,
                                command,
                                KeyCode::Char('E'),
                                menu.text_entry(),
                            );
                            menu.handle(key, &mut app);
                            if !menu.open {
                                appearance_menu = None;
                            }
                            break 'input_event;
                        }
                        if images_menu.open {
                            let key = shortcuts::menu_key(key, command, KeyCode::Char('¤'), false);
                            images_menu.key(key, &mut app);
                            recording_changed = true;
                            break 'input_event;
                        }
                        let selection_key = selections.menu_key(key, command);
                        if selections.handle(
                            selection_key,
                            &mut trajectory,
                            &mut app,
                            &material_library,
                        ) {
                            break 'input_event;
                        }
                        // Editors and overlays consume Escape before viewport picks.
                        // In particular, selection navigation must not take Tab/Enter
                        // from the frame/stride editor beneath an active pick mode.
                        let overlay_escape = key.code == KeyCode::Esc
                            && (recorder.active() || app.show_interface || app.interface_requested);
                        if seek_input.is_none() && (picking.open || !overlay_escape) {
                            if picking.navigate_key(key, &app, trajectory.as_ref()) {
                                break 'input_event;
                            }
                            let (handled, action) = picking.key(key);
                            if let Some(action) = action {
                                selections.open_picked(
                                    action,
                                    &mut trajectory,
                                    &app,
                                    &material_library,
                                );
                            }
                            if handled {
                                break 'input_event;
                            }
                        }
                        if key.code == KeyCode::Esc && recorder.active() && seek_input.is_none() {
                            recorder.cancel();
                            break 'input_event;
                        }
                        if let Some(reader) = trajectory.as_mut() {
                            if let Some(value) = seek_input.as_mut() {
                                let key = shortcuts::form_key(key);
                                if seek_cursor
                                    .handle(value, key, 20, |c| c.is_ascii_digit())
                                    .is_some()
                                {
                                    break 'input_event;
                                }
                                match key.code {
                                    KeyCode::Char('u') if shortcuts::ctrl(key, 'u') => {
                                        value.clear()
                                    }
                                    KeyCode::Char('c')
                                        if key
                                            .modifiers
                                            .contains(crossterm::event::KeyModifiers::CONTROL) =>
                                    {
                                        app.should_quit = true
                                    }
                                    KeyCode::Esc => {
                                        if stride_input {
                                            reader.playing = resume_after_stride;
                                        }
                                        seek_input = None;
                                    }
                                    KeyCode::Enter => {
                                        if let Ok(frame) = value.parse::<usize>() {
                                            if stride_input {
                                                if frame > 0 {
                                                    reader.stride = frame;
                                                }
                                                reader.playing = resume_after_stride;
                                            } else if (1..=reader.topology.frames).contains(&frame)
                                            {
                                                reader.seek(frame - 1);
                                            } else {
                                                break 'input_event;
                                            }
                                        }
                                        seek_input = None;
                                    }
                                    KeyCode::Backspace => {
                                        value.pop();
                                    }
                                    KeyCode::Char(c) if c.is_ascii_digit() && value.len() < 20 => {
                                        value.push(c)
                                    }
                                    _ => {}
                                }
                                break 'input_event;
                            }
                            let Some(key) = bindings.translate(key) else {
                                break 'input_event;
                            };
                            let handled = match key.code {
                                KeyCode::Char(' ') | KeyCode::Char('p') => {
                                    if reader.playing {
                                        reader.playing = false;
                                    } else {
                                        reader.play();
                                    }
                                    true
                                }
                                KeyCode::Char(',') | KeyCode::Char('b') => {
                                    reader.step(-1);
                                    true
                                }
                                KeyCode::Char('.') | KeyCode::Char('n') => {
                                    reader.step(1);
                                    true
                                }
                                KeyCode::PageUp => {
                                    reader.step(-10);
                                    true
                                }
                                KeyCode::PageDown => {
                                    reader.step(10);
                                    true
                                }
                                KeyCode::Home => {
                                    reader.seek(0);
                                    true
                                }
                                KeyCode::End => {
                                    reader.seek(reader.topology.frames - 1);
                                    true
                                }
                                KeyCode::Char('<') | KeyCode::Char('1') => {
                                    reader.set_speed(reader.speed.saturating_sub(1));
                                    true
                                }
                                KeyCode::Char('>') | KeyCode::Char('2') => {
                                    reader.set_speed(reader.speed.saturating_add(1));
                                    true
                                }
                                KeyCode::Char('0') => {
                                    reader.set_speed(0);
                                    true
                                }
                                KeyCode::Char('S') => {
                                    resume_after_stride = reader.playing;
                                    stride_input = true;
                                    reader.playing = false;
                                    seek_cursor.reset();
                                    seek_input = Some(String::new());
                                    true
                                }
                                KeyCode::Char('R') => {
                                    reader.reverse = !reader.reverse;
                                    reader.play();
                                    true
                                }
                                KeyCode::Char('F') => {
                                    reader.reverse = false;
                                    reader.play();
                                    true
                                }
                                KeyCode::Char('L') => {
                                    reader.looping = !reader.looping;
                                    true
                                }
                                KeyCode::Char('3') => {
                                    reader.stride = (reader.stride / 2).max(1);
                                    true
                                }
                                KeyCode::Char('4') => {
                                    reader.stride = reader
                                        .stride
                                        .saturating_mul(2)
                                        .min(reader.topology.frames.max(1));
                                    true
                                }
                                KeyCode::Char(':') | KeyCode::Char('t') => {
                                    stride_input = false;
                                    reader.playing = false;
                                    seek_cursor.reset();
                                    seek_input = Some(String::new());
                                    true
                                }
                                KeyCode::Char('A') => {
                                    reader.toggle_alignment();
                                    true
                                }
                                // Legacy Cartesian interface heuristics are not MD metrics.
                                KeyCode::Char('f') => {
                                    reader.playing = false;
                                    pending_analysis = Some(false);
                                    true
                                }
                                KeyCode::Char('I') => {
                                    reader.playing = false;
                                    pending_analysis = Some(true);
                                    true
                                }
                                _ => false,
                            };
                            if handled {
                                break 'input_event;
                            }
                        }
                        let Some(key) = bindings.translate(key) else {
                            break 'input_event;
                        };
                        match key.code {
                            KeyCode::Char('U') => {
                                if let Err(error) = states.open(trajectory.as_mut()) {
                                    app.analysis_error = Some(error.to_string());
                                }
                            }
                            KeyCode::Char('q') => app.should_quit = true,
                            KeyCode::Char('c')
                                if key
                                    .modifiers
                                    .contains(crossterm::event::KeyModifiers::CONTROL) =>
                            {
                                app.should_quit = true
                            }
                            KeyCode::Left => app.camera.rotate_y(-1.0),
                            KeyCode::Right => app.camera.rotate_y(1.0),
                            KeyCode::Down => app.camera.rotate_x(1.0),
                            KeyCode::Up => app.camera.rotate_x(-1.0),
                            KeyCode::Char('§') => app.camera.toggle_rotation_frame(),
                            KeyCode::Char('@') => {
                                app.render_options.axes.visible = !app.render_options.axes.visible
                            }
                            KeyCode::Char('u') => app.camera.rotate_z(-1.0),
                            KeyCode::Char('i') => app.camera.rotate_z(1.0),
                            KeyCode::Char('X') => app
                                .camera
                                .toggle_auto_rotate(render::camera::RotationAxis::X),
                            KeyCode::Char('Y') => app
                                .camera
                                .toggle_auto_rotate(render::camera::RotationAxis::Y),
                            KeyCode::Char('Z') => app
                                .camera
                                .toggle_auto_rotate(render::camera::RotationAxis::Z),
                            KeyCode::Char('z') => app.camera.stop_auto_rotate(),
                            KeyCode::Char('7') => app
                                .camera
                                .toggle_rotation_direction(render::camera::RotationAxis::X, -1.0),
                            KeyCode::Char('8') => app
                                .camera
                                .toggle_rotation_direction(render::camera::RotationAxis::Y, -1.0),
                            KeyCode::Char('9') => app
                                .camera
                                .toggle_rotation_direction(render::camera::RotationAxis::Z, -1.0),
                            KeyCode::Char('J') => {
                                app.render_options.hydrogens = !app.render_options.hydrogens
                            }
                            KeyCode::Char('¤') => {
                                images_menu.open = true;
                                if let Some(reader) = trajectory.as_mut() {
                                    reader.playing = false;
                                }
                            }
                            KeyCode::Char('¶') => {
                                picking.cycle_mode();
                                selections.ensure_backend(&mut trajectory);
                                if let Some(reader) = trajectory.as_mut() {
                                    reader.playing = false;
                                }
                            }
                            KeyCode::Char('κ') => {
                                selections.ensure_backend(&mut trajectory);
                                picking.toggle_lock();
                                mouse_drag.reset();
                                if let Some(reader) = trajectory.as_mut() {
                                    reader.playing = false;
                                }
                            }
                            KeyCode::Char('‡') => {
                                picking.toggle();
                                if picking.open {
                                    selections.ensure_backend(&mut trajectory);
                                    if let Some(reader) = trajectory.as_mut() {
                                        reader.playing = false;
                                    }
                                }
                            }
                            KeyCode::Char('W') => recorder.toggle_style(),
                            KeyCode::Char('V') => recorder.toggle(),
                            KeyCode::Char('H') => screenshot.open(app.render_options.quality),
                            KeyCode::Char('B') => {
                                app.show_box = !app.show_box;
                            }
                            KeyCode::Char('h') => {
                                app.hide_text = !app.hide_text;
                                app.needs_clear = true;
                                mouse_drag.reset();
                            }
                            KeyCode::Char('O') => {
                                let (cols, rows) =
                                    crossterm::terminal::size().unwrap_or((term_cols, term_rows));
                                app.fit_current_scene(cols, rows);
                            }
                            KeyCode::Char('P') => {
                                app.follow_center = !app.follow_center;
                                if app.follow_center {
                                    app.update_geometry_center();
                                }
                            }
                            KeyCode::Char('T') => {
                                selections.open_layers(
                                    &mut trajectory,
                                    &app,
                                    &material_library,
                                    None,
                                );
                                app.show_help = false;
                            }
                            KeyCode::Char('G') => {
                                appearance_menu = None;
                                selections.open(&mut trajectory);
                            }
                            KeyCode::Char('D') => {
                                settings_open = true;
                                settings_row = 0;
                                downloads_requested = false;
                                app.show_help = false;
                            }
                            KeyCode::Char('Q') => {
                                mouse_enabled = !mouse_enabled;
                                mouse::capture(mouse_enabled)?;
                                mouse_drag.reset();
                            }
                            KeyCode::Char('~') => {
                                nucleotide_menu = Some(fuzzy::Finder::new(
                                    "Nucleotide styles (colours: E → Nucleotide)",
                                    render::nucleotides::Style::ALL
                                        .iter()
                                        .map(|s| s.label().into())
                                        .collect(),
                                ));
                            }
                            KeyCode::Char('K') => {
                                selections.ensure_backend(&mut trajectory);
                                material_menu = Some(group_material_menu::Menu::new(
                                    material_path.clone(),
                                    &app,
                                ));
                                app.show_help = false;
                            }
                            KeyCode::Char('E') => {
                                appearance_menu = Some(appearance::Menu::new(&app));
                                app.show_help = false;
                            }
                            KeyCode::Char('5') => app.camera.scale_rotation_speed(0.5),
                            KeyCode::Char('6') => app.camera.scale_rotation_speed(2.0),
                            KeyCode::Char('y') => app.camera.zoom_in(),
                            KeyCode::Char('-') | KeyCode::Char('x') => app.camera.zoom_out(),
                            KeyCode::Char('w') => {
                                app.follow_center = false;
                                app.camera.pan(0.0, 1.0);
                            }
                            KeyCode::Char('s') => {
                                app.follow_center = false;
                                app.camera.pan(0.0, -1.0);
                            }
                            KeyCode::Char('a') => {
                                app.follow_center = false;
                                app.camera.pan(-1.0, 0.0);
                            }
                            KeyCode::Char('d') => {
                                app.follow_center = false;
                                app.camera.pan(1.0, 0.0);
                            }
                            KeyCode::Char('r') => {
                                let (cols, rows) =
                                    crossterm::terminal::size().unwrap_or((term_cols, term_rows));
                                let projection = app.camera.projection;
                                app.camera.reset();
                                app.follow_center = false;
                                app.camera.projection = projection;
                                app.camera.distance =
                                    (app.protein.bounding_radius() * 3.0).max(10.0);
                                app.fit_current_scene(cols, rows);
                            }
                            KeyCode::Char('e') => {
                                app.render_options.silhouette.enabled =
                                    !app.render_options.silhouette.enabled;
                                material_library.silhouette = app.render_options.silhouette;
                            }
                            KeyCode::Char('N') => {
                                app.render_options.flat_colours = !app.render_options.flat_colours;
                                material_library.flat_colours = app.render_options.flat_colours;
                                material_library.axes = app.render_options.axes;
                            }
                            KeyCode::Char('c') => app.cycle_color(),
                            KeyCode::Char('C') => app.cycle_chain_palette(),
                            KeyCode::Char('o') => app.camera.toggle_projection(),
                            KeyCode::Char('v') => app.cycle_viz_mode(),
                            KeyCode::Char('m') => {
                                pending_pixel_view = false;
                                let (cols, rows) =
                                    crossterm::terminal::size().unwrap_or((term_cols, term_rows));
                                app.toggle_hd(cols, rows);
                            }
                            KeyCode::Char('M') => {
                                let (cols, rows) =
                                    crossterm::terminal::size().unwrap_or((term_cols, term_rows));
                                if graphics_pending {
                                    pending_pixel_view = !pending_pixel_view;
                                } else {
                                    app.toggle_fullhd(cols, rows);
                                }
                            }
                            KeyCode::Char('[') => app.prev_chain(),
                            KeyCode::Char(']') => app.next_chain(),
                            KeyCode::Char(' ') => app
                                .camera
                                .toggle_auto_rotate(render::camera::RotationAxis::Y),
                            KeyCode::Char('f') => app.request_interface(false),
                            KeyCode::Char('I') => app.request_interface(true),
                            KeyCode::Char('g') => app.toggle_ligands(),
                            KeyCode::Char('?') => app.show_help = !app.show_help,
                            KeyCode::Esc if app.show_help => app.show_help = false,
                            KeyCode::Esc if app.show_interface || app.interface_requested => {
                                app.dismiss_interface();
                            }
                            _ => {}
                        }
                    }
                }
            }
            history.environment = history::Environment::capture(
                mouse_enabled,
                &bindings,
                keyboard_layout,
                backups.settings,
                recorder.style,
                recorder.quality,
                export_dir.clone(),
            );
            history.finish(
                &app,
                &material_library,
                trajectory.as_ref(),
                &state_source,
                last_viewport,
                states.busy()
                    || pending_group_materials.is_some()
                    || selections.text_entry()
                    || material_menu.as_ref().is_some_and(|m| m.text_entry())
                    || appearance_menu.as_ref().is_some_and(|m| m.text_entry()),
            );
            if app.should_quit {
                break;
            }
        }

        let inputs_done = Instant::now();

        // A font switch/SSH client may resize the PTY without delivering a
        // usable resize event. Check four times per second even while paused;
        // coalesce drag events and force a clear before drawing at the new size.
        if size_checked.elapsed() >= Duration::from_millis(250) {
            if let Ok(size) = crossterm::terminal::size() {
                resized = Some(size);
            }
            size_checked = Instant::now();
        }
        if let Some((cols, rows)) = resized
            && cols > 0
            && rows > 0
            && (cols, rows) != (term_cols, term_rows)
        {
            log!(logfile, "resize: {}x{}", cols, rows);
            app.resize_viewport((term_cols, term_rows), (cols, rows));
            (term_cols, term_rows) = (cols, rows);
            terminal.resize(Rect::new(0, 0, cols, rows))?;
            had_input = true;
        }

        if app.should_quit {
            if immediate_quit {
                break;
            }
            recorder.finish_for_quit();
            if recorder.busy() || states.busy() || screenshot.busy() {
                quit_after_background = true;
                app.should_quit = false;
            } else {
                break;
            }
        }

        let animation_fps = if app.camera.is_auto_rotating() {
            60.0
        } else {
            30.0
        };
        let mut tick_rate = Duration::from_secs_f64(1.0 / animation_fps);
        let mut new_frame = false;
        if let Some(reader) = trajectory.as_mut() {
            if reader.playing
                && let Some(interval) = trajectory::playback_interval(reader.speed)
            {
                tick_rate = tick_rate.min(interval);
            }
            let hold = backups.due(
                Instant::now(),
                !states.open && !states.busy() && !selections.is_open(),
            );
            if let Some(frame) = reader.poll(
                !hold
                    && !command_bar.open
                    && !commands.owns_scene()
                    && !guide.tutorial_active()
                    && !memory_menu.open,
            ) {
                new_frame = true;
                geometry_version = geometry_version.wrapping_add(1);
                let mut frame = frame;
                if let Some(top) = &frame.topology
                    && !top.trajectories.is_empty()
                {
                    state_source.trajectory = Some(PathBuf::from(&top.trajectories[0].path));
                    state_source.additional_trajectories = top
                        .trajectories
                        .iter()
                        .skip(1)
                        .map(|p| PathBuf::from(&p.path))
                        .collect();
                    app.trajectory_mode = true;
                }
                if frame.topology.is_some() {
                    picking.membership_changed();
                }
                history.observe_membership(
                    &app,
                    &material_library,
                    reader,
                    &state_source,
                    last_viewport,
                    &frame,
                );
                let applied = match history.on_frame(
                    &mut app,
                    &mut material_library,
                    reader,
                    &mut selections,
                    &mut frame,
                ) {
                    Ok(true) => Ok(true),
                    Ok(false) => {
                        states.on_frame(&mut app, &mut material_library, reader, &mut frame)
                    }
                    Err(error) => Err(error),
                };
                let result = match applied {
                    Ok(true) => Ok(()),
                    Ok(false) => selections.apply(&mut app, reader, &mut frame),
                    Err(error) => Err(error),
                };
                if let Err(error) = result {
                    states.fail(error.to_string());
                    reader.error = Some(error.to_string());
                    reader.playing = false;
                }
                reader.recycle_positions(frame.positions);
            }
        }

        if let Some(server) = &control_server {
            while let Ok(request) = server.requests.try_recv() {
                let reply = request.reply.clone();
                if let Err(error) = commands.submit(request.lines, Some(request.reply)) {
                    let _ =
                        reply.send(serde_json::json!({"ok":false,"error":format!("{error:#}")}));
                }
            }
        }
        for target in std::mem::take(&mut commands.cancellations) {
            if target == "coordinates" || target == "all" {
                commands.cancel_coordinates();
                if let Some(job) = &coordinate_export.job {
                    job.cancel();
                }
            }
            if target == "input" || target == "all" {
                data_menu.cancel_command();
                pending_append = None;
                if let Some(reader) = trajectory.as_mut() {
                    reader.cancel_append();
                }
            }
            if target == "recording" || target == "all" {
                recorder.cancel();
            }
        }
        let directory_before = export_dir.clone();
        let mut downloads_pulse = false;
        let commands_ready = !graphics_pending
            && last_viewport.width > 0
            && last_viewport.height > 0
            && !app.show_help
            && !settings_open
            && !images_menu.open
            && !selections.is_open()
            && appearance_menu.is_none()
            && material_menu.is_none()
            && nucleotide_menu.is_none()
            && !data_menu.open
            && !states.open
            && !states.busy()
            && !screenshot.is_open()
            && !screenshot.busy()
            && !coordinate_export.open
            && (!recorder.busy() || commands.controls_recorder())
            && (!recorder.modal() || commands.controls_recorder())
            && !quit_menu.open
            && !memory_menu.open
            && binding_menu.is_none()
            && seek_input.is_none()
            && trajectory.as_ref().is_none_or(|r| !r.is_busy());
        history.environment = history::Environment::capture(
            mouse_enabled,
            &bindings,
            keyboard_layout,
            backups.settings,
            recorder.style,
            recorder.quality,
            export_dir.clone(),
        );
        if (commands_ready || commands.waiting()) && !quit_menu.open && !memory_menu.open {
            had_input |= commands.tick(&mut commands::ContextData {
                app: &mut app,
                data: &mut data_menu,
                recorder: &mut recorder,
                viewport_cache: &viewport_cache,
                python: &cli.python,
                pbc: &cli.pbc,
                water_cache: !cli.no_water_cache,
                backups: &mut backups,
                mouse_enabled: &mut mouse_enabled,
                bindings: &mut bindings,
                keyboard_layout: &mut keyboard_layout,
                materials_path: &material_path,
                downloads_requested: &mut downloads_pulse,
                export_dir: &mut export_dir,
                history: &mut history,
                trajectory: &mut trajectory,
                selections: &mut selections,
                library: &mut material_library,
                states: &mut states,
                source: &state_source,
                viewport: last_viewport,
                terminal: {
                    let area = command_bar.area(Rect::new(0, 0, term_cols, term_rows));
                    (area.width, area.height)
                },
            });
        }

        if let Some(environment) = history.take_environment() {
            if mouse_enabled != environment.mouse {
                mouse::capture(environment.mouse)?;
                mouse_enabled = environment.mouse;
            }
            bindings = keybindings::KeyBindings::from_map(environment.layout, environment.keys)?;
            keyboard_layout = environment.layout;
            fuzzy::set_wildcards(environment.wildcards);
            backups.configure(environment.backups, Instant::now());
            recorder.style = if environment.record_pixels {
                exports::Style::Pixels
            } else {
                exports::Style::Viewport
            };
            recorder.quality = environment.quality;
            export_dir = environment.directory;
        }
        if directory_before != export_dir {
            screenshot.set_directory(export_dir.clone());
            recorder.set_directory(export_dir.clone());
            coordinate_export.set_directory(export_dir.clone());
        }
        if std::mem::take(&mut commands.exported) {
            font_title.export_saved();
        }
        if downloads_pulse {
            font_title.configure_downloads();
            downloads_requested = true;
        }
        let hints = bindings.hints();
        history.poll_error(trajectory.as_ref());
        history.environment = history::Environment::capture(
            mouse_enabled,
            &bindings,
            keyboard_layout,
            backups.settings,
            recorder.style,
            recorder.quality,
            export_dir.clone(),
        );
        history.finish(
            &app,
            &material_library,
            trajectory.as_ref(),
            &state_source,
            last_viewport,
            commands.waiting()
                || commands.grouping_history()
                || states.busy()
                || pending_group_materials.is_some()
                || selections.text_entry()
                || material_menu.as_ref().is_some_and(|m| m.text_entry())
                || appearance_menu.as_ref().is_some_and(|m| m.text_entry()),
        );

        if std::mem::take(&mut commands.show_error) {
            command_bar.show();
            app.needs_clear = true;
        }
        if std::mem::take(&mut commands.language_clear) {
            command_bar.discard_review();
        }
        if let Some(enabled) = commands.language_mode.take() {
            command_bar.ask_mode(enabled);
            app.needs_clear = true;
        }
        if let Some(text) = commands.language_input.take() {
            command_bar.review(text);
            app.needs_clear = true;
        }

        if trajectory.as_ref().is_some_and(|r| !r.is_busy())
            && let Some(interactions) = pending_analysis.take()
        {
            if app.trajectory_mode && app.box_geometry.is_none() {
                app.analysis_error =
                    Some("Periodic trajectory analysis requires a valid cell".into());
            }
            app.request_interface(interactions);
            had_input = true;
        }
        let analysis_before = (
            app.interface_computed,
            app.show_interface,
            app.interface_requested,
        );
        app.poll_background_interface();
        recording_changed |= analysis_before
            != (
                app.interface_computed,
                app.show_interface,
                app.interface_requested,
            );
        let status_changed = trajectory
            .as_ref()
            .is_some_and(|r| trajectory_header.update(r, had_input));
        let backup_ready = !state_source.topology.as_os_str().is_empty()
            && !app.should_quit
            && !quit_after_background
            && !quit_menu.open
            && !memory_menu.open
            && !states.open
            && !states.busy()
            && last_viewport.width > 0
            && last_viewport.height > 0
            && trajectory.as_ref().is_none_or(|r| !r.is_busy())
            && !selections.is_open()
            && !commands.busy()
            && !command_bar.open;
        let backup_due = backups.due(Instant::now(), backup_ready);
        if last_paint.is_some()
            && !had_input
            && !new_frame
            && !app.camera.is_auto_rotating()
            && !recorder.active()
            && !recording_changed
            && !backup_due
            && !app.needs_clear
            && !status_changed
            && !app.ssh_hd_warning
        {
            // Preserve the previous terminal buffer and geometry while idle.
            app.camera.reset_tick_timer();
            if let Some(reader) = trajectory.as_mut() {
                reader.wait_ready(if tick_rate.is_zero() {
                    Duration::from_millis(2)
                } else {
                    tick_rate.min(Duration::from_millis(10))
                });
            } else {
                std::thread::park_timeout(Duration::from_millis(10));
            }
            continue;
        }

        if app.follow_center && (new_frame || had_input) {
            app.update_geometry_center();
        }
        if !quit_menu.open
            && !memory_menu.open
            && !states.open
            && !guide.tutorial_active()
            && (!states.busy() || backups.active())
        {
            app.tick();
        } else {
            app.camera.reset_tick_timer();
        }

        let updates_done = Instant::now();

        // Absorb newly computed colors before generating/caching the mesh.
        if (!app.show_help || recorder.active()) && app.secondary_dirty && app.secondary_required()
        {
            trajectory::update_secondary(&mut app.protein);
            app.secondary_dirty = false;
        }
        // Also cover a pixel view restored from the in-session saved-view menu.
        if graphics_pending && app.render_mode == RenderMode::FullHD {
            pending_pixel_view = true;
            app.render_mode = RenderMode::Braille;
        }
        if !graphics_pending
            && app.render_mode == RenderMode::FullHD
            && !terminal_graphics::available(&app.picker)
        {
            app.render_mode = RenderMode::Braille;
            app.analysis_error =
                Some("Pixel graphics unavailable in this terminal; using Braille".into());
        }
        if backup_due {
            let result = states.execute(
                visualization_state::Action::Save(backup::state_path(), true),
                &mut app,
                &mut material_library,
                &mut trajectory,
                &state_source,
                last_viewport,
            );
            backups.started(Instant::now(), result.map(|_| ()));
        }

        if trajectory.as_ref().is_some_and(|r| !r.selecting)
            && let Some(state) = pending_group_materials.take()
            && let Err(e) = selections.apply_material_layers(state, &mut trajectory, &mut app)
        {
            app.analysis_error = Some(e.to_string());
        }
        let secondary_done = Instant::now();
        if let Some(menu) = &mut material_menu {
            menu.refresh(trajectory.as_ref(), &app);
        }
        let viewing_quality = app.render_options.quality;
        if recorder.active() && recorder.style == exports::Style::Pixels {
            app.render_options.quality = recorder.quality;
        }
        // Ensure ribbon mesh cache is fresh (rebuilds only when color scheme changes).
        // Must happen outside terminal.draw() since ribbon_mesh() needs &mut self.
        // Only rebuild for cartoon/surface — backbone/wireframe do not use the
        // ribbon mesh, so skipping this preserves the lazy-mesh optimization for
        // large structures that start in a non-Cartoon mode.
        if !app.show_help || recorder.active() {
            app.render_options.high_quality = app.render_mode == RenderMode::FullHD
                || (recorder.active() && recorder.style == exports::Style::Pixels);
            app.ribbon_mesh();
        }

        // Render
        frame_count += 1;
        if frame_count <= 3 || frame_count.is_multiple_of(300) {
            log!(
                logfile,
                "frame {} render start (render_mode={:?} viz={:?} interface={} last_draw={:?})",
                frame_count,
                app.render_mode,
                app.viz_mode,
                app.show_interface,
                last_draw_duration
            );
        }

        // After a render-mode switch, force ratatui to redraw every cell.
        // Without this, its diff-based rendering may leave stale characters
        // from the previous mode (e.g. braille dots under a FullHD image).
        if app.needs_clear {
            // Delete any Kitty graphics images that may be lingering from
            // a previous FullHD session.  Harmless no-op if there are none.
            if previous_render_mode == RenderMode::FullHD {
                let cleanup = render::kitty_png::KittyPngImage::cleanup_escape();
                execute!(terminal.backend_mut(), crossterm::style::Print(&cleanup))?;
            }
            previous_render_mode = app.render_mode;
            terminal.clear()?;
            app.needs_clear = false;
        }

        if memory_menu.open != recovery_releases_mouse {
            recovery_releases_mouse = memory_menu.open;
            mouse::capture_mode(mouse_enabled && !recovery_releases_mouse, false)?;
            mouse_drag.reset();
            hover_reporting = false;
        }
        let want_hover = mouse_enabled
            && !command_bar.open
            && !commands.owns_scene()
            && picking.hover
            && !app.show_help
            && !settings_open
            && !images_menu.open
            && !selections.is_open()
            && appearance_menu.is_none()
            && material_menu.is_none()
            && nucleotide_menu.is_none()
            && !data_menu.open
            && !states.open
            && !screenshot.is_open()
            && !coordinate_export.open
            && !recorder.modal()
            && !quit_menu.open
            && !memory_menu.open;
        if want_hover != hover_reporting {
            mouse::capture_mode(mouse_enabled && !recovery_releases_mouse, want_hover)?;
            hover_reporting = want_hover;
        }
        let draw_start = Instant::now();
        last_paint = Some(draw_start);
        viewport_cache.capture_requested = recorder.due();
        if command_bar.open {
            command_bar.refresh(command_completion::candidates(
                command_bar.prefix(),
                &app,
                &material_library,
                trajectory.as_ref(),
            ));
        }
        terminal.draw(|frame| {
            if app.show_help && !recorder.active() {
                guide.render(frame, &bindings);
                memory_menu.render(frame);
                quit_menu.render(frame, bindings.label("quit_immediate"));
                return;
            }
            // Contacts share the right-hand side used by the other controls.
            let show_text = !app.hide_text || seek_input.is_some();
            let content_area = command_bar.area(frame.area());
            let main_area = if app.show_interface && show_text {
                let horiz = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([
                        Constraint::Min(20),
                        Constraint::Length(ui::interface_panel::SIDEBAR_WIDTH),
                    ])
                    .split(content_area);

                let summary = app.interface_analysis.summary(&app.protein);
                let chain_names = app.chain_names();
                let interaction_counts = app.interface_analysis.interaction_counts();
                ui::interface_panel::render_interface_panel(
                    frame,
                    horiz[1],
                    &summary,
                    app.current_chain,
                    &chain_names,
                    app.show_interactions,
                    interaction_counts,
                );
                horiz[0]
            } else {
                content_area
            };

            let chunks = ui::layout::screen_mode(main_area, !show_text);

            let header = if app.trajectory_mode {
                trajectory_header.text.as_str()
            } else {
                app.protein.name.as_str()
            };
            last_viewport = chunks[1];
            if show_text {
                ui::header::render_header(frame, chunks[0], header);
            }
            ui::viewport::render_viewport_cached(
                frame,
                chunks[1],
                &app,
                &mut viewport_cache,
                geometry_version,
                cli.truecolor,
            );
            if show_text && state_source.topology.as_os_str().is_empty() {
                let area = chunks[1];
                frame.render_widget(ratatui::widgets::Paragraph::new("No molecule loaded\n\nCtrl+O: open topology, RCSB / AlphaFold / UniProt ID\nTrajectories are optional").alignment(Alignment::Center), Rect::new(area.x, area.y + area.height / 2, area.width, area.height.saturating_sub(area.height / 2)));
            }
            if show_text {
            ui::statusbar::render_statusbar(frame, chunks[2], &app);
            // Match the status text after its "│ " prefix, including sidebars.
            let controls = chunks[3];
            let inset = controls.width.min(2);
            let controls = Rect::new(
                controls.x + inset,
                controls.y,
                controls.width - inset,
                controls.height,
            );
            let pick_status = picking.status(bindings.label("pick_mode"), bindings.label("pick_lock"));
            let pick_width = if seek_input.is_some() { 0 } else {
                ratatui::text::Line::raw(pick_status.as_str()).width()
                    .min(usize::from(controls.width.saturating_sub(15))) as u16
            };
            let pick_area = Rect::new(controls.right() - pick_width, controls.y, pick_width, 1);
            let controls = Rect::new(controls.x, controls.y, controls.width.saturating_sub(pick_width + 2), controls.height);
            if seek_input.is_none() {
                frame.render_widget(ratatui::widgets::Paragraph::new(pick_status), pick_area);
            }
            if let Some(value) = &seek_input {
                let prompt = if stride_input {
                    "Show every N-th frame (N >= 1)".to_string()
                } else {
                    format!(
                        "Go to frame (1-{})",
                        trajectory.as_ref().map_or(1, |r| r.topology.frames)
                    )
                };
                frame.render_widget(
                    ratatui::widgets::Paragraph::new(seek_cursor.line(
                        &format!("{prompt}: "),
                        value,
                        "   Enter: apply   Esc: cancel",
                        controls.width,
                    )),
                    controls,
                );
            } else if !screenshot.notice.is_empty() && !screenshot.is_open() && !coordinate_export.open && !recorder.busy() {
                frame.render_widget(
                    ratatui::widgets::Paragraph::new(format!(
                        "{} | {}",
                        screenshot.notice, hints.compact
                    )),
                    controls,
                );
            } else if !recorder.notice.is_empty() {
                frame.render_widget(
                    ratatui::widgets::Paragraph::new(ratatui::text::Line::from(vec![
                        ratatui::text::Span::raw(recorder.notice.as_str()),
                        ratatui::text::Span::raw(" | "),
                        ratatui::text::Span::raw(hints.record.as_str()),
                    ])),
                    controls,
                );
            } else {
                frame.render_widget(
                    ratatui::widgets::Paragraph::new(
                        if usize::from(controls.width) < hints.full.chars().count() {
                            if usize::from(controls.width) < hints.medium.chars().count() {
                                if usize::from(controls.width) < hints.compact.chars().count() {
                                    hints.tiny.as_str()
                                } else {
                                    hints.compact.as_str()
                                }
                            } else {
                                hints.medium.as_str()
                            }
                        } else {
                            hints.full.as_str()
                        },
                    ),
                    controls,
                );
            }

            }
            if show_text || picking.open {
                picking.render(frame, &app, trajectory.as_ref(), last_viewport, geometry_version, &viewport_cache);
            }
            history.render_notice(frame,last_viewport,app.hide_text);
            images_menu.render(frame,&app);
            recorder.render(frame);
            screenshot.render(frame);
            coordinate_export.render(frame);
            selections.render(frame);
            if let Some(menu) = &appearance_menu {
                menu.render(frame, &app);
            }
            if let Some(menu) = &nucleotide_menu {
                menu.render(frame);
            }
            if let Some(menu) = &material_menu {
                menu.render(frame, &material_library, app.render_options.quality);
            }
            if settings_open {
                settings::render(
                    frame,
                    export_dir.as_deref(),
                    downloads_requested,
                    mouse_enabled,
                    settings_row,
                    keyboard_layout,
                    &settings_notice,
                    app.render_options,
                    &backups,
                );
            }
            if let Some(menu) = &binding_menu { menu.render(frame, &bindings); }
            if let Some(finder) = &settings_finder {
                finder.render(frame);
            }
            states.render(frame);
            data_menu.render(
                frame,
                trajectory.as_ref().map_or("", |r| r.progress.as_str()),
            );
            if app.show_help {
                guide.render(frame, &bindings);
            }
            command_bar.render(frame, &commands.message, commands.failed, commands.busy());
            {
                let [r, g, b] = app.appearance.background.unwrap_or(render::DEFAULT_BACKGROUND);
                for cell in &mut frame.buffer_mut().content {
                    if cell.bg == ratatui::style::Color::Reset {
                        cell.bg = ratatui::style::Color::Rgb(r, g, b);
                    }
                }
            }
            memory_menu.render(frame);
                quit_menu.render(frame, bindings.label("quit_immediate"));
            if !cli.truecolor {
                for cell in &mut frame.buffer_mut().content {
                    cell.fg = ui::palette::ansi256(cell.fg);
                    cell.bg = ui::palette::ansi256(cell.bg);
                }
            }
        })?;
        if viewport_cache.capture_requested {
            let pixel_override = (recorder.style == exports::Style::Pixels
                && app.render_mode != RenderMode::FullHD)
                .then(|| {
                    screenshot::render_current_pixels_into(
                        &mut recording_framebuffer,
                        &app,
                        last_viewport,
                        u32::from(last_viewport.width) * 8,
                        u32::from(last_viewport.height) * 16,
                        false,
                    )
                    .into_rgb8()
                });
            recorder.capture(
                viewport_cache.recording_cells(),
                if let Some(image) = pixel_override.as_ref() {
                    Some(image)
                } else if app.render_mode == RenderMode::FullHD {
                    viewport_cache.recording_pixels.as_ref()
                } else {
                    None
                },
                app.appearance.background,
            );
        }
        app.render_options.quality = viewing_quality;
        last_draw_duration = draw_start.elapsed();
        if let Some(trace) = &interaction_trace {
            trace.frame(
                [
                    input_start.duration_since(iteration_start).as_micros(),
                    inputs_done.duration_since(input_start).as_micros(),
                    updates_done.duration_since(inputs_done).as_micros(),
                    secondary_done.duration_since(updates_done).as_micros(),
                    draw_start.duration_since(secondary_done).as_micros(),
                    last_draw_duration.as_micros(),
                ],
                input_count,
                &app.camera,
                viewport_cache.rasterizations,
                geometry_version,
                viewport_cache.work_us,
            );
        }

        // Sleep for the remaining requested tick period; real throughput is hardware-limited.
        // Account for the time already spent drawing so the frame rate stays
        // consistent regardless of render cost.
        let elapsed = iteration_start.elapsed();
        if let Some(reader) = trajectory.as_mut() {
            let wait = if tick_rate.is_zero() {
                Duration::from_millis(2)
            } else {
                tick_rate.saturating_sub(elapsed)
            };
            reader.wait_ready(wait.min(Duration::from_millis(10)));
        } else if let Some(remaining) = tick_rate.checked_sub(elapsed) {
            std::thread::park_timeout(remaining);
        }
    }

    // Signal input thread to stop
    quit_flag.store(true, Ordering::Relaxed);
    let _ = input_thread.join();

    // Restore terminal
    event::restore_keyboard_protocol();
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    drop(control_server);
    if let Some(path) = states.reopen {
        let mut reopen = std::process::Command::new(std::env::current_exe()?);
        reopen
            .arg("--load-state")
            .arg(path)
            .arg("--python")
            .arg(&cli.python);
        if let Some(socket) = &cli.control_socket {
            reopen.arg("--control-socket").arg(socket);
        }
        let status = reopen.status()?;
        if status.code() == Some(75) && crate::branding::var_os("TRAJCLI_RELAUNCH_FILE").is_some() {
            memory_recovery::relay_restart();
        } else {
            anyhow::ensure!(status.success(), "Reopen saved visualization failed");
        }
    }

    Ok(())
}
