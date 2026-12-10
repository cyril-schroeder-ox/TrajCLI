//! Validated viewer commands shared by the terminal bar, files and control socket.
use crate::{
    app::{App, RenderMode, VizMode},
    layers, materials,
    render::{
        camera::{Projection, RotationAxis},
        color::ColorSchemeType,
    },
    scene_selection,
    trajectory::Trajectory,
    visualization_state::{self, Manager, Source},
};
use anyhow::{Context, Result, bail, ensure};
use ratatui::layout::Rect;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::Read,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
};

pub const MAX_LINE: usize = 65_536;
const MAX_COMMANDS: usize = 4096;
pub const HELP: &[(&str, &str)] = &[
    (
        "show",
        "show GROUP_OR_SELECTION (restore visibility of loaded atoms; show all restores all)",
    ),
    (
        "hide",
        "hide GROUP_OR_SELECTION (hide atoms without changing loaded atoms or group definitions)",
    ),
    ("help", "help [COMMAND|all]"),
    (
        "ask",
        "ask REQUEST (local Ollama; preview by default); ask mode on|off (persistent natural-language input; Esc leaves); ask retry (new proposal, always reviewed); ask confirm [on|off]; ask apply; ask cancel. TRAJCLI_OLLAMA_MODEL selects the installed model; see docs/NATURAL_LANGUAGE.md",
    ),
    ("state", "state"),
    ("undo", "undo"),
    ("redo", "redo"),
    ("history", "history"),
    ("select", "select EXPRESSION"),
    ("add", "add EXPRESSION"),
    ("remove", "remove EXPRESSION"),
    ("group", "group NAME EXPRESSION (add a fixed group)"),
    (
        "group-live",
        "group-live NAME EXPRESSION (add a group updated each frame)",
    ),
    (
        "style",
        "style backbone|tube|cartoon|newcartoon|wireframe|surface",
    ),
    (
        "color",
        "color structure|element|chain|bfactor|rainbow|plddt|hydrophobicity|restype|charge|potential|nucleotide|sasa|rmsf",
    ),
    (
        "material",
        "material PRESET; material list; material create NAME; material copy|rename OLD NEW; material set TARGET FIELD VALUE; material apply TARGET PRESET; material assign GROUP PRESET|inherit; material load|save PATH",
    ),
    (
        "render",
        "render ascii|braille|fine-dots|octant|quadrant|halfblock|pixels",
    ),
    (
        "layer",
        "layer add NAME STYLE EXPRESSION\nlayer color NAME #RRGGBB\nlayer material NAME PRESET\nlayer show|hide|delete NAME\nlayer copy NAME NEW_NAME\nlayer set NAME FIELD VALUE [REPRESENTATION_INDEX]\nFields: name, expression, style, add-style, remove-style, color, scheme, elements, material, opacity, radius, bond, material.ambient/diffuse/specular/shininess/glow",
    ),
    ("base", "base on|off"),
    ("rotate", "rotate x|y|z DEGREES"),
    ("pan", "pan DX DY (viewport units)"),
    ("zoom", "zoom FACTOR"),
    ("fit", "fit"),
    ("reset", "reset"),
    ("projection", "projection orthographic|perspective"),
    ("spin", "spin on|off; spin x|y|z forward|reverse|off"),
    (
        "box",
        "box on|off (show/hide the unit-cell outline; preserves PBC processing)",
    ),
    ("text", "text on|off"),
    ("ligands", "ligands on|off"),
    ("play", "play"),
    ("pause", "pause"),
    ("frame", "frame INDEX (zero-based)"),
    ("speed", "speed 0..10"),
    (
        "save",
        "save PATH [overwrite] [relative|absolute] (saved view)",
    ),
    ("load", "load PATH (restore view on current source)"),
    (
        "export",
        "export PATH.png [WIDTH HEIGHT] [--style pixels|viewport] [--quality low|medium|high] [--transparent] [--overwrite]",
    ),
    ("source", "source PATH (run a command file)"),
    (
        "set",
        "set SETTING VALUE (get lists settings; arrays use quoted JSON)",
    ),
    ("get", "get [SETTING]"),
    ("background", "background COLOR|default|random"),
    (
        "entity",
        "entity chain|ligand|ion|element NAME COLOR|default|random; entity ion '*' COLOR sets the fallback for ion elements without overrides; entity get KIND NAME",
    ),
    (
        "residue",
        "residue CHAIN:RES[ICODE] COLOR|default; residue clear",
    ),
    ("colormap", "colormap NAME|native|save-default"),
    (
        "palette",
        "palette INDEX (0..6); palette save; palette load PATH",
    ),
    ("group-edit", "group-edit SOURCE NAME fixed|live EXPRESSION"),
    ("group-copy", "group-copy SOURCE NAME fixed|live EXPRESSION"),
    ("group-toggle", "group-toggle NAME"),
    (
        "configure",
        "configure '{JSON}' (reader: pbc, fit, image_reference, group_a, group_b, cutoff, ions_cutoff, ions_around, water_cache, load_stride)",
    ),
    (
        "analysis",
        "analysis interface|interactions|off [FOCUS_CHAIN]",
    ),
    ("center", "center (follow molecular geometry centre)"),
    ("direction", "direction forward|reverse"),
    ("loop", "loop on|off"),
    ("stride", "stride POSITIVE_INTEGER"),
    ("align", "align on|off (toggle a configured fit)"),
    ("quit", "quit (exit viewer)"),
    ("open", "open TOPOLOGY [TRAJECTORY ...] [--load-stride N]"),
    ("fetch", "fetch RCSB_OR_ALPHAFOLD_ID"),
    ("append", "append TRAJECTORY ... [--load-stride N]"),
    ("reopen", "reopen STATE_FILE (source files and exact view)"),
    (
        "apply",
        "apply STATE_FILE (settings on current inputs/frame)",
    ),
    ("save-copy", "save-copy STATE_FILE DESTINATION"),
    (
        "backup",
        "backup now|load|reopen; backup auto on|off; backup interval MINUTES",
    ),
    (
        "settings",
        "settings save; settings mouse|wildcards on|off; settings keyboard english|swiss; settings downloads; settings export-dir PATH",
    ),
    (
        "keys",
        "keys list; keys bind ACTION KEY; keys load|save PATH [overwrite]; keys reset",
    ),
    (
        "coordinates",
        "coordinates PATH [SELECTION|displayed] [FIRST LAST STRIDE] (zero-based, inclusive)",
    ),
    (
        "record",
        "record start [viewport|pixels]; record stop; record save PATH [overwrite]; record discard; record status; record quality low|medium|high",
    ),
    (
        "movie",
        "movie PATH x|y|z FRAMES FPS [viewport|pixels] [--overwrite] (viewport dimensions)",
    ),
    ("cancel", "cancel coordinates|input|recording|all"),
    (
        "property",
        "property sasa [SAMPLES PROBE_ANGSTROM]; property rmsf FIRST LAST STRIDE [FIT_SELECTION [TARGET_SELECTION]] (zero-based inclusive frames); property values [START COUNT]",
    ),
    (
        "info",
        "info [START COUNT] (source mapping, units and frame metrics; max 10000 indices per page)",
    ),
    (
        "pbc",
        "pbc none|whole|continuous (coordinate reconstruction, not box visibility; rebuilds reader)",
    ),
    (
        "fit-selection",
        "fit-selection EXPRESSION|none (fit to frame 0)",
    ),
    ("image-reference", "image-reference EXPRESSION|none"),
    (
        "contacts",
        "contacts EXPRESSION_A EXPRESSION_B CUTOFF_ANGSTROM; contacts off",
    ),
    (
        "ions",
        "ions CUTOFF_ANGSTROM [REFERENCE_SELECTION]; ions off",
    ),
    ("load-stride", "load-stride POSITIVE_INTEGER"),
    ("water-cache", "water-cache on|off"),
    ("fps", "fps VALUE (legacy rate converted to speed 0..10)"),
];

pub fn help_text(topic: &str) -> Result<String> {
    if topic.is_empty() {
        return Ok(format!(
            "{} commands · help NAME: syntax · help all: full reference\n{}",
            HELP.len(),
            HELP.iter()
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if topic == "all" {
        return Ok(HELP
            .iter()
            .map(|(_, syntax)| *syntax)
            .collect::<Vec<_>>()
            .join("\n"));
    }
    let topic = if topic == "colour" { "color" } else { topic };
    HELP.iter()
        .find(|(name, _)| *name == topic)
        .map(|(_, syntax)| syntax.to_string())
        .with_context(|| format!("Unknown help topic: {topic}. Use help for the command list"))
}

#[derive(Clone, Debug)]
pub(crate) enum Command {
    Extra(Vec<String>),
    Help(String),
    Ask(String),
    LanguageRetry,
    LanguageMode(bool),
    LanguageEnd(Value),
    LanguageApply(Value),
    LanguageConfirm(bool),
    LanguageStatus,
    State,
    Undo,
    Redo,
    History,
    Select {
        mode: String,
        expression: String,
        name: Option<String>,
        live: bool,
    },
    Style(VizMode),
    Color(ColorSchemeType),
    Material(String),
    Render(RenderMode),
    LayerAdd(String, layers::Style, String),
    LayerColor(String, [u8; 3]),
    LayerMaterial(String, String),
    LayerVisible(String, bool),
    LayerDelete(String),
    Base(bool),
    Rotate(RotationAxis, f64),
    Pan(f64, f64),
    Zoom(f64),
    Fit,
    Reset,
    Projection(Projection),
    Spin(bool),
    Box(bool),
    Text(bool),
    Ligands(bool),
    Play(bool),
    Frame(usize),
    Speed(u8),
    Save(PathBuf),
    Load(PathBuf),
    Export(PathBuf, u32, u32),
}

/// Shell-style quoting only. No interpolation, shell execution or inline comments.
fn words(line: &str) -> Result<Vec<String>> {
    ensure!(line.len() <= MAX_LINE, "Command exceeds 65536 bytes");
    ensure!(
        !line.chars().any(|c| c.is_control() && c != '\t'),
        "Commands must be single lines without control characters"
    );
    if let Some(prompt) = line.trim_start().strip_prefix("ask")
        && prompt.starts_with(char::is_whitespace)
    {
        return Ok(vec!["ask".into(), prompt.trim().into()]);
    }
    let mut out = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut escape = false;
    let mut started = false;
    for c in line.chars() {
        if escape {
            word.push(c);
            escape = false;
            started = true;
            continue;
        }
        if c == '\\' && quote != Some('\'') {
            escape = true;
            started = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                word.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
            started = true;
        } else if c.is_whitespace() {
            if started {
                out.push(std::mem::take(&mut word));
                started = false;
            }
        } else {
            word.push(c);
            started = true;
        }
    }
    ensure!(
        !escape && quote.is_none(),
        "Unclosed quote or trailing escape"
    );
    if started {
        out.push(word);
    }
    Ok(out)
}
pub(crate) fn on(s: &str) -> Result<bool> {
    match s {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => bail!("Use on or off"),
    }
}
pub(crate) fn number(s: &str) -> Result<f64> {
    let n: f64 = s.parse().context("Expected a finite number")?;
    ensure!(
        n.is_finite() && n.abs() <= 1e6,
        "Number must be finite and within ±1000000"
    );
    Ok(n)
}
pub(crate) fn rgb(s: &str) -> Result<[u8; 3]> {
    let s = s.strip_prefix('#').unwrap_or(s);
    ensure!(s.len() == 6 && s.is_ascii(), "Use #RRGGBB");
    Ok([
        u8::from_str_radix(&s[0..2], 16)?,
        u8::from_str_radix(&s[2..4], 16)?,
        u8::from_str_radix(&s[4..6], 16)?,
    ])
}
pub(crate) fn style(s: &str) -> Result<layers::Style> {
    Ok(match s {
        "backbone" => layers::Style::Backbone,
        "tube" => layers::Style::Tube,
        "cartoon" => layers::Style::VmdCartoon,
        "newcartoon" => layers::Style::Cartoon,
        "wireframe" | "sticks" => layers::Style::Sticks,
        "surface" => layers::Style::Surface,
        "spheres" => layers::Style::Spheres,
        "sidechains" => layers::Style::Sidechains,
        "glycan-symbols" => layers::Style::GlycanSymbols,
        "sugar-rings" => layers::Style::SugarRings,
        "lipid-cartoon" => layers::Style::LipidCartoon,
        _ => {
            let n = match s {
                "plain" => crate::render::nucleotides::Style::Plain,
                "filled" => crate::render::nucleotides::Style::Filled,
                "slab" => crate::render::nucleotides::Style::Slab,
                "tube-slab" => crate::render::nucleotides::Style::TubeSlab,
                "tube-ellipsoid" => crate::render::nucleotides::Style::TubeEllipsoid,
                "tube-muffler" => crate::render::nucleotides::Style::TubeMuffler,
                "ladder" => crate::render::nucleotides::Style::Ladder,
                "stubs" => crate::render::nucleotides::Style::Stubs,
                _ => bail!("Unknown representation: {s}"),
            };
            layers::Style::Nucleotides(n)
        }
    })
}
fn parse(w: &[String]) -> Result<Command> {
    let a: Vec<&str> = w.iter().map(String::as_str).collect();
    Ok(match a.as_slice() {
        ["help"] => Command::Help(String::new()),
        ["help", topic] => {
            help_text(topic)?;
            Command::Help((*topic).into())
        }
        ["state"] => Command::State,
        ["ask"] => {
            bail!("Write ask and your request on the same line, e.g. ask hide the periodic box")
        }
        ["ask", prompt] => {
            ensure!(
                !prompt.is_empty() && prompt.chars().count() <= 4096,
                "Use ask REQUEST (1..4096 characters)"
            );
            match *prompt {
                "confirm on" => Command::LanguageConfirm(true),
                "confirm off" => Command::LanguageConfirm(false),
                "confirm" => Command::LanguageStatus,
                "apply" => Command::LanguageApply(Value::Null),
                "retry" => Command::LanguageRetry,
                "mode on" => Command::LanguageMode(true),
                "mode off" => Command::LanguageMode(false),
                _ => Command::Ask((*prompt).into()),
            }
        }
        ["undo"] => Command::Undo,
        ["redo"] => Command::Redo,
        ["history"] => Command::History,
        [mode @ ("select" | "add" | "remove"), expr @ ..] if !expr.is_empty() => Command::Select {
            mode: if *mode == "select" { "replace" } else { mode }.into(),
            expression: expr.join(" "),
            name: None,
            live: false,
        },
        [kind @ ("group" | "group-live"), name, expr @ ..] if !expr.is_empty() => {
            ensure!(
                !name.is_empty() && name.len() <= 128,
                "Group names require 1..128 bytes"
            );
            Command::Select {
                mode: "add".into(),
                expression: expr.join(" "),
                name: Some((*name).into()),
                live: *kind == "group-live",
            }
        }
        ["style", s] => Command::Style(match style(s)? {
            layers::Style::Backbone => VizMode::Backbone,
            layers::Style::Tube => VizMode::Tube,
            layers::Style::Cartoon => VizMode::Cartoon,
            layers::Style::VmdCartoon => VizMode::VmdCartoon,
            layers::Style::Sticks => VizMode::Wireframe,
            layers::Style::Surface => VizMode::Surface,
            _ => bail!("Use layer add for this representation"),
        }),
        ["color" | "colour", s] => Command::Color(match *s {
            "structure" => ColorSchemeType::Structure,
            "chain" => ColorSchemeType::Chain,
            "element" => ColorSchemeType::Element,
            "bfactor" => ColorSchemeType::BFactor,
            "rainbow" => ColorSchemeType::Rainbow,
            "plddt" => ColorSchemeType::Plddt,
            "hydrophobicity" => ColorSchemeType::Hydrophobicity,
            "restype" => ColorSchemeType::ResidueType,
            "charge" => ColorSchemeType::ResidueCharge,
            "potential" => ColorSchemeType::Electrostatic,
            "nucleotide" => ColorSchemeType::Nucleotide,
            "sasa" | "accessibility" => ColorSchemeType::Sasa,
            "rmsf" => ColorSchemeType::Rmsf,
            _ => bail!("Unknown color scheme: {s}"),
        }),
        ["material", s] if *s != "list" => Command::Material((*s).into()),
        ["render", s] => Command::Render(match *s {
            "ascii" => RenderMode::Ascii,
            "braille" => RenderMode::Braille,
            "fine-dots" => RenderMode::FineDots,
            "octant" => RenderMode::Octant,
            "quadrant" => RenderMode::Quadrant,
            "halfblock" => RenderMode::HalfBlock,
            "pixels" => RenderMode::FullHD,
            _ => bail!("Unknown render mode: {s}"),
        }),
        ["layer", "add", name, s, expr @ ..] if !expr.is_empty() => {
            Command::LayerAdd((*name).into(), style(s)?, expr.join(" "))
        }
        ["layer", "color" | "colour", name, c] => Command::LayerColor((*name).into(), rgb(c)?),
        ["layer", "material", name, p] => Command::LayerMaterial((*name).into(), (*p).into()),
        ["layer", mode @ ("show" | "hide"), name] => {
            Command::LayerVisible((*name).into(), *mode == "show")
        }
        ["layer", "delete", name] => Command::LayerDelete((*name).into()),
        ["base", s] => Command::Base(on(s)?),
        ["rotate", axis, n] => Command::Rotate(
            match *axis {
                "x" => RotationAxis::X,
                "y" => RotationAxis::Y,
                "z" => RotationAxis::Z,
                _ => bail!("Axis must be x, y or z"),
            },
            number(n)?.to_radians(),
        ),
        ["pan", x, y] => Command::Pan(number(x)?, number(y)?),
        ["zoom", n] => {
            let n = number(n)?;
            ensure!(n > 0. && n <= 100., "Zoom factor must be >0 and <=100");
            Command::Zoom(n)
        }
        ["fit"] => Command::Fit,
        ["reset"] => Command::Reset,
        ["projection", p] => Command::Projection(match *p {
            "orthographic" => Projection::Orthographic,
            "perspective" => Projection::Perspective,
            _ => bail!("Use orthographic or perspective"),
        }),
        ["spin", s] => Command::Spin(on(s)?),
        ["box", s] => Command::Box(on(s)?),
        ["text", s] => Command::Text(on(s)?),
        ["ligands", s] => Command::Ligands(on(s)?),
        ["play"] => Command::Play(true),
        ["pause"] => Command::Play(false),
        ["frame", s] => Command::Frame(s.parse().context("Frame must be a nonnegative integer")?),
        ["speed", s] => {
            let n: u8 = s.parse().context("Speed must be 0..10")?;
            ensure!(n <= 10, "Speed must be 0..10");
            Command::Speed(n)
        }
        ["save", p] => Command::Save((*p).into()),
        ["load", p] => Command::Load((*p).into()),
        ["export", p] => Command::Export((*p).into(), 1280, 960),
        ["export", p, w, h] => {
            let w = w.parse()?;
            let h = h.parse()?;
            crate::render::snapshot::validate_dimensions(w, h)?;
            Command::Export((*p).into(), w, h)
        }
        _ if w
            .first()
            .is_some_and(|name| HELP.iter().any(|(n, _)| n == name)) =>
        {
            crate::command_extra::validate(w)?;
            Command::Extra(w.to_vec())
        }
        _ => bail!("Unknown command or arguments; type help"),
    })
}

pub struct ContextData<'a> {
    pub app: &'a mut App,
    pub history: &'a mut crate::history::History,
    pub data: &'a mut crate::data_menu::Menu,
    pub recorder: &'a mut crate::recording::Recorder,
    pub viewport_cache: &'a crate::ui::viewport::TextViewportCache,
    pub python: &'a str,
    pub pbc: &'a str,
    pub water_cache: bool,
    pub backups: &'a mut crate::backup::Scheduler,
    pub mouse_enabled: &'a mut bool,
    pub bindings: &'a mut crate::keybindings::KeyBindings,
    pub keyboard_layout: &'a mut crate::keybindings::KeyboardLayout,
    pub materials_path: &'a Path,
    pub downloads_requested: &'a mut bool,
    pub export_dir: &'a mut Option<PathBuf>,
    pub trajectory: &'a mut Option<Trajectory>,
    pub selections: &'a mut scene_selection::Controller,
    pub library: &'a mut materials::Library,
    pub states: &'a mut Manager,
    pub source: &'a Source,
    pub viewport: Rect,
    pub terminal: (u16, u16),
}
pub(crate) fn preset(library: &materials::Library, name: &str) -> Result<materials::Material> {
    library
        .choices()
        .into_iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map(|(_, m)| m)
        .with_context(|| format!("Unknown material: {name}"))
}
fn layer<'a>(app: &'a mut App, name: &str) -> Result<&'a mut layers::Layer> {
    app.layers
        .items
        .iter_mut()
        .find(|l| l.name == name)
        .with_context(|| format!("Unknown layer: {name}"))
}

pub(crate) enum Wait {
    Language(crate::natural_language::Job),
    Backend(Command),
    Input(Option<PathBuf>),
    Recording,
    Coordinates(crate::coordinate_export::Job),
    Reader,
    Saved,
    History,
    Analysis,
    Export(Receiver<Result<()>>),
}
pub(crate) enum Step {
    Done(Value),
    Wait(Wait),
}
fn execute(command: Command, c: &mut ContextData<'_>) -> Result<Step> {
    let needs_backend = matches!(
        command,
        Command::Ask(_) | Command::Select { .. } | Command::LayerAdd(..)
    ) || matches!(&command, Command::Extra(w) if matches!(w[0].as_str(),"show"|"hide"|"group-edit"|"group-copy"|"group-toggle"|"configure"|"align"|"coordinates"|"property"|"pbc"|"fit-selection"|"image-reference"|"contacts"|"ions"|"load-stride"|"water-cache"|"info") || (w[0]=="layer" && w.get(1).is_some_and(|v| v=="set"||v=="copy")) || (w[0]=="material"&&w.get(1).is_some_and(|v|v=="assign")));
    if needs_backend
        && !matches!(&command,Command::Extra(w) if w[0]=="property"&&w.get(1).is_some_and(|s|s=="values"))
        && c.trajectory.is_none()
    {
        c.selections.ensure_backend(c.trajectory);
        return Ok(Step::Wait(Wait::Backend(command)));
    }
    let app = &mut *c.app;
    match command {
        Command::Extra(w) => return crate::command_extra::execute(&w, c),
        Command::Help(topic) => return Ok(Step::Done(json!(help_text(&topic)?))),
        Command::Ask(prompt) => {
            return Ok(Step::Wait(Wait::Language(
                crate::natural_language::Job::start(
                    c.python,
                    crate::natural_language::request(&prompt, c),
                )?,
            )));
        }
        Command::LanguageEnd(_)
        | Command::LanguageRetry
        | Command::LanguageMode(_)
        | Command::LanguageApply(_)
        | Command::LanguageConfirm(_)
        | Command::LanguageStatus => bail!("Internal language boundary"),
        Command::Undo | Command::Redo => {
            c.history.request(
                matches!(command, Command::Redo),
                c.app,
                c.library,
                c.trajectory,
            )?;
            return if c.history.busy() {
                Ok(Step::Wait(Wait::History))
            } else if c.app.interface_requested {
                Ok(Step::Wait(Wait::Analysis))
            } else {
                Ok(Step::Done(json!(c.history.message)))
            };
        }
        Command::History => return Ok(Step::Done(c.history.status())),
        Command::State => {
            return Ok(Step::Done(
                json!({"version":env!("CARGO_PKG_VERSION"),"atoms":app.protein.atom_count(),"loaded_atoms":c.trajectory.as_ref().map_or(app.protein.atom_count(),|r|r.topology.loaded_atoms),"hidden_atoms":c.trajectory.as_ref().map_or(0,|r|r.topology.hidden_atoms),"style":app.viz_mode.name(),"render":app.render_mode.name(),"color":app.color_scheme.scheme_type.name(),"colors":app.color_scheme.describe(),"appearance":app.appearance,"materials":app.render_options.materials,"material_library":c.library,"runtime":{"mouse":*c.mouse_enabled,"keyboard_layout":*c.keyboard_layout,"bindings":c.bindings.mapping(),"wildcards":crate::fuzzy::wildcards(),"backup":c.backups.settings,"recording":c.recorder.script_status(),"export_dir":c.export_dir},"camera":app.camera,"layers":app.layers.items,"base":app.layers.base_visible,"frame":c.trajectory.as_ref().map(|r|r.frame),"frames":c.trajectory.as_ref().map(|r|r.topology.frames),"playing":c.trajectory.as_ref().is_some_and(|r|r.playing),"settings":crate::command_settings::get(app,c.library,c.trajectory.as_ref(),c.source,c.viewport,None)?,"source":c.source,"groups":c.trajectory.as_ref().map(|r|&r.topology.catalog),"reader":c.trajectory.as_ref().map(|r|&r.topology.config),"history":c.history.status(),"playback":c.trajectory.as_ref().map(|r|json!({"speed":r.speed,"stride":r.stride,"reverse":r.reverse,"loop":r.looping,"aligned":r.aligned,"has_alignment":r.has_alignment})),"metrics":c.trajectory.as_ref().map(|r|&r.metrics)}),
            ));
        }
        Command::Select {
            mode,
            expression,
            name,
            live,
        } => {
            c.trajectory
                .as_mut()
                .unwrap()
                .select(expression, mode, name, Some(live))?;
            return Ok(Step::Wait(Wait::Reader));
        }
        Command::Style(mode) => {
            app.viz_mode = mode;
            app.invalidate_trajectory_caches();
        }
        Command::Color(scheme) => {
            app.dismiss_interface();
            app.set_color_scheme(scheme);
        }
        Command::Material(name) => {
            let m = preset(c.library, &name)?;
            for i in 0..4 {
                app.render_options.materials.set(i, m);
                c.library.active.set(i, m);
                c.library.selected[i] = name.clone();
            }
            app.invalidate_trajectory_caches();
        }
        Command::Render(mode) => {
            ensure!(
                mode != RenderMode::FullHD || crate::terminal_graphics::available(&app.picker),
                "Pixel graphics are unavailable in this terminal"
            );
            if mode == RenderMode::FullHD && app.render_mode != mode {
                app.toggle_fullhd(c.terminal.0, c.terminal.1);
            } else if app.render_mode != mode {
                app.render_mode = mode;
                app.recalculate_zoom(c.terminal.0, c.terminal.1);
                app.needs_clear = true;
            }
        }
        Command::LayerAdd(name, style, expression) => {
            ensure!(
                !name.is_empty() && name.len() <= 128,
                "Layer names require 1..128 bytes"
            );
            ensure!(app.layers.items.len() < 16, "At most 16 layers");
            ensure!(
                !app.layers.items.iter().any(|l| l.name == name),
                "Layer name already exists"
            );
            let mut state = app.layers.clone();
            state.items.push(layers::Layer {
                id: state.next_id(),
                name,
                expression,
                style,
                additional_representations: Vec::new(),
                material: materials::Material::MATTE,
                inherit_material: true,
                colour_scheme: None,
                colour: None,
                element_colours: false,
                visible: true,
                material_only: false,
                selection_group: None,
                radius_scale: 1.,
                bond_scale: None,
            });
            c.selections
                .apply_material_layers(state, c.trajectory, app)?;
            return Ok(Step::Wait(Wait::Reader));
        }
        Command::LayerColor(name, rgb) => {
            let l = layer(app, &name)?;
            l.colour = Some(rgb);
            l.colour_scheme = None;
            l.element_colours = false;
            app.layers.revision = app.layers.revision.wrapping_add(1);
            app.invalidate_trajectory_caches();
        }
        Command::LayerMaterial(name, p) => {
            let m = preset(c.library, &p)?;
            let l = layer(app, &name)?;
            l.material = m;
            l.inherit_material = false;
            app.layers.revision = app.layers.revision.wrapping_add(1);
            app.invalidate_trajectory_caches();
        }
        Command::LayerVisible(name, visible) => {
            let mut state = app.layers.clone();
            let l = state
                .items
                .iter_mut()
                .find(|l| l.name == name)
                .context("Unknown layer")?;
            l.visible = visible;
            c.selections
                .apply_material_layers(state, c.trajectory, app)?;
            return Ok(Step::Wait(Wait::Reader));
        }
        Command::LayerDelete(name) => {
            ensure!(
                app.layers.items.iter().any(|l| l.name == name),
                "Unknown layer"
            );
            let mut state = app.layers.clone();
            state.items.retain(|l| l.name != name);
            c.selections
                .apply_material_layers(state, c.trajectory, app)?;
            return Ok(Step::Wait(Wait::Reader));
        }
        Command::Base(show) => {
            app.layers.base_visible = show;
            app.invalidate_trajectory_caches();
        }
        Command::Rotate(axis, n) => app.camera.rotate_by(axis, n),
        Command::Pan(x, y) => {
            app.follow_center = false;
            app.camera.pan(x, y);
        }
        Command::Zoom(n) => {
            let zoom = app.camera.zoom * n;
            ensure!(
                (1e-6..=1e6).contains(&zoom),
                "Resulting zoom is outside 0.000001..1000000"
            );
            app.camera.zoom = zoom;
        }
        Command::Fit => app.fit_current_scene(c.terminal.0, c.terminal.1),
        Command::Reset => {
            let projection = app.camera.projection;
            app.camera.reset();
            app.camera.projection = projection;
            app.follow_center = false;
            app.camera.distance = (app.protein.bounding_radius() * 3.0).max(10.0);
            app.fit_current_scene(c.terminal.0, c.terminal.1);
        }
        Command::Projection(p) => app.camera.projection = p,
        Command::Spin(on) => {
            app.camera.stop_auto_rotate();
            if on {
                app.camera.toggle_auto_rotate(RotationAxis::Y);
            }
        }
        Command::Box(on) => app.show_box = on,
        Command::Text(on) => {
            app.hide_text = !on;
            app.needs_clear = true;
        }
        Command::Ligands(on) => app.show_ligands = on,
        Command::Play(false) => {
            if let Some(reader) = c.trajectory.as_mut() {
                reader.playing = false;
            }
        }
        Command::Play(true) => {
            let r = c
                .trajectory
                .as_mut()
                .filter(|_| app.trajectory_mode)
                .context("No trajectory loaded")?;
            r.play();
        }
        Command::Frame(n) => {
            let r = c
                .trajectory
                .as_mut()
                .filter(|_| app.trajectory_mode)
                .context("No trajectory loaded")?;
            ensure!(
                n < r.topology.frames,
                "Frame out of range (0..{})",
                r.topology.frames.saturating_sub(1)
            );
            r.playing = false;
            r.seek(n);
            return Ok(Step::Wait(Wait::Reader));
        }
        Command::Speed(n) => {
            c.trajectory
                .as_mut()
                .filter(|_| app.trajectory_mode)
                .context("No trajectory loaded")?
                .set_speed(n);
        }
        Command::Save(path) => {
            ensure!(!path.exists(), "Destination already exists");
            c.states.execute(
                visualization_state::Action::Save(path, false),
                app,
                c.library,
                c.trajectory,
                c.source,
                c.viewport,
            )?;
            return Ok(Step::Wait(Wait::Saved));
        }
        Command::Load(path) => {
            let needs_backend = c.states.execute(
                visualization_state::Action::Load(path, false),
                app,
                c.library,
                c.trajectory,
                c.source,
                c.viewport,
            )?;
            if needs_backend {
                c.selections.ensure_backend(c.trajectory);
            }
            return Ok(Step::Wait(Wait::Saved));
        }
        Command::Export(path, w, h) => {
            let path = crate::exports::path(&path.to_string_lossy(), c.export_dir.as_deref())?;
            ensure!(
                path.extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("png")),
                "Export path must end in .png"
            );
            ensure!(!path.exists(), "Destination already exists");
            crate::screenshot::Scene::preflight(app, w, h, app.render_options.quality)?;
            let scene = crate::screenshot::Scene::capture(app, c.viewport);
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(scene.save(&path, w, h, false, false));
            });
            return Ok(Step::Wait(Wait::Export(rx)));
        }
    }
    Ok(Step::Done(json!("OK")))
}

struct Work {
    commands: VecDeque<(String, Command)>,
    reply: Option<SyncSender<Value>>,
    wait: Option<Wait>,
    label: String,
    result: Value,
    language: Option<Value>,
    retry_language: bool,
}
#[derive(Default)]
pub struct Engine {
    queue: VecDeque<Work>,
    current: Option<Work>,
    pub message: String,
    pub failed: bool,
    pub exported: bool,
    pub cancellations: Vec<String>,
    backend_error: Option<String>,
    pub show_error: bool,
    help_visible: bool,
    auto_language: bool,
    preview: Option<Value>,
    pub language_input: Option<String>,
    pub language_clear: bool,
    pub language_mode: Option<bool>,
    last_language_prompt: Option<String>,
    last_language_plan: Option<Value>,
    language_attempt: u32,
}

fn language_commands(plan: &Value) -> Result<VecDeque<(String, Command)>> {
    let lines = crate::natural_language::lines(plan)?;
    let mut translated = VecDeque::new();
    for line in &lines {
        let words = words(line)?;
        ensure!(
            crate::natural_language::allowed(&words),
            "Model proposed an unsupported action: {line}. Use an explicit command for file operations and preferences"
        );
        let command = parse(&words).with_context(|| format!("Invalid model command: {line}"))?;
        ensure!(
            lines.len() == 1 || !matches!(command, Command::Undo | Command::Redo),
            "Undo/redo must be the only action in a language request"
        );
        translated.push_back((format!("ask: {line}"), command));
    }
    Ok(translated)
}

fn apply_language(plan: Value, work: &mut Work, c: &mut ContextData<'_>) -> Result<()> {
    let mut translated = language_commands(&plan)?;
    translated.push_back((String::new(), Command::LanguageEnd(plan.clone())));
    translated.append(&mut work.commands);
    work.commands = translated;
    if !matches!(
        work.commands.front(),
        Some((_, Command::Undo | Command::Redo))
    ) {
        c.history.begin(
            c.app,
            c.library,
            c.trajectory.as_ref(),
            c.source,
            c.viewport,
            &work.label,
            false,
            false,
        );
    }
    work.language = Some(plan);
    Ok(())
}

/// The review editor uses semicolons outside quotes to separate commands.
fn review_lines(text: &str) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    let (mut quote, mut escape, mut start) = (None, false, 0);
    for (i, ch) in text.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escape = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
        } else if ch == ';' {
            lines.push(text[start..i].trim().to_owned());
            start = i + 1;
        }
    }
    ensure!(
        quote.is_none() && !escape,
        "Unclosed quote or trailing escape in reviewed commands"
    );
    lines.push(text[start..].trim().to_owned());
    ensure!(
        lines.len() <= 12 && lines.iter().all(|s| !s.is_empty()),
        "Review 1..12 nonempty commands"
    );
    Ok(lines)
}
impl Engine {
    pub fn discard_language(&mut self) {
        self.preview = None;
        self.language_input = None;
        self.language_clear = true;
    }
    pub fn submit_reviewed(&mut self, text: &str) -> Result<()> {
        ensure!(self.queue.len() < 16, "Command queue is full");
        let mut plan = self
            .preview
            .clone()
            .context("No interpreted commands to review")?;
        let lines = review_lines(text)?;
        plan["edited"] = json!(plan["commands"] != json!(lines));
        plan["commands"] = json!(lines);
        plan["preview"] = json!(false);
        language_commands(&plan)?;
        self.discard_language();
        self.help_visible = false;
        self.queue.push_back(Work {
            commands: VecDeque::from([(
                "Reviewed language request".into(),
                Command::LanguageApply(plan),
            )]),
            reply: None,
            wait: None,
            label: String::new(),
            result: Value::Null,
            language: None,
            retry_language: false,
        });
        Ok(())
    }
    pub fn backend_failed(&mut self, error: &str) {
        if self
            .current
            .as_ref()
            .is_some_and(|work| matches!(work.wait, Some(Wait::Backend(_))))
        {
            self.backend_error = Some(error.to_owned());
        }
    }
    pub fn cancel_coordinates(&self) {
        if let Some(work) = &self.current
            && let Some(Wait::Coordinates(job)) = &work.wait
        {
            job.cancel();
        }
    }
    pub fn controls_recorder(&self) -> bool {
        let next = self
            .current
            .as_ref()
            .and_then(|w| w.commands.front())
            .or_else(|| self.queue.front().and_then(|w| w.commands.front()));
        next.is_some_and(
            |(_, c)| matches!(c,Command::Extra(w) if w.first().is_some_and(|v|v=="record")),
        )
    }
    pub fn owns_scene(&self) -> bool {
        self.current.is_some()
    }
    pub fn waiting(&self) -> bool {
        self.current.as_ref().is_some_and(|w| w.wait.is_some())
    }
    pub fn grouping_history(&self) -> bool {
        self.current.as_ref().is_some_and(|w| w.language.is_some())
    }
    pub fn busy(&self) -> bool {
        self.current.is_some() || !self.queue.is_empty()
    }
    pub fn submit(&mut self, lines: Vec<String>, reply: Option<SyncSender<Value>>) -> Result<()> {
        if lines.len() == 1 && lines[0].trim() == "ask cancel" {
            ensure!(
                self.preview.is_some()
                    || self.current.as_ref().is_some_and(|w| matches!(
                        w.wait,
                        Some(Wait::Language(_)) | Some(Wait::Backend(Command::Ask(_)))
                    )),
                "No language translation or review is pending"
            );
            if self.current.as_ref().is_some_and(|w| {
                matches!(
                    w.wait,
                    Some(Wait::Language(_)) | Some(Wait::Backend(Command::Ask(_)))
                )
            }) && let Some(mut work) = self.current.take()
                && let Some(reply) = work.reply.take()
            {
                let _ = reply.send(json!({"ok":false,"error":"Language translation cancelled"}));
            }
            self.discard_language();
            self.message = "Language translation cancelled".into();
            self.failed = false;
            if let Some(reply) = reply {
                let _ = reply.send(json!({"ok":true,"result":self.message}));
            }
            return Ok(());
        }
        if reply.is_none() {
            self.help_visible = false;
        }
        let mut commands = VecDeque::new();
        for (i, line) in lines.iter().enumerate() {
            if line.trim().is_empty() || line.trim_start().starts_with('#') {
                continue;
            }
            let w = words(line).with_context(|| format!("Line {}", i + 1))?;
            if w.first().is_some_and(|s| s == "source") {
                ensure!(w.len() == 2, "Use source PATH");
                for (j, line) in read_script(Path::new(&w[1]))?.iter().enumerate() {
                    if line.trim().is_empty() || line.trim_start().starts_with('#') {
                        continue;
                    }
                    let words = words(line).with_context(|| format!("{}:{}", w[1], j + 1))?;
                    ensure!(
                        words.first().is_none_or(|s| s != "source"),
                        "Nested source commands are not supported"
                    );
                    commands.push_back((
                        format!("{}:{}", w[1], j + 1),
                        parse(&words).with_context(|| format!("{}:{}", w[1], j + 1))?,
                    ));
                    ensure!(
                        commands.len() <= MAX_COMMANDS,
                        "At most 4096 commands per batch"
                    );
                }
            } else {
                commands.push_back((
                    format!(
                        "Line {}: {}",
                        i + 1,
                        line.chars().take(120).collect::<String>()
                    ),
                    parse(&w).with_context(|| format!("Line {}", i + 1))?,
                ));
            }
            ensure!(
                commands.len() <= MAX_COMMANDS,
                "At most 4096 commands per batch"
            );
        }
        // Reference queries do not depend on a frame or selection transaction.
        if commands.len() == 1
            && let Some((_, Command::Help(topic))) = commands.front()
        {
            let text = help_text(topic)?;
            if let Some(reply) = reply {
                let _ = reply.send(json!({"ok":true,"result":text}));
            } else {
                self.message = text;
                self.failed = false;
                self.help_visible = true;
            }
            return Ok(());
        }
        if commands.len() == 1
            && let Some((_, Command::Extra(w))) = commands.front()
            && w.first().is_some_and(|s| s == "cancel")
        {
            ensure!(
                w.len() == 2
                    && matches!(w[1].as_str(), "coordinates" | "input" | "recording" | "all"),
                "Use cancel coordinates|input|recording|all"
            );
            self.cancellations.push(w[1].clone());
            if let Some(reply) = reply {
                let _ = reply.send(json!({"ok":true,"result":"Cancellation requested"}));
            } else {
                self.message = "Cancellation requested".into();
                self.failed = false;
            }
            return Ok(());
        }
        ensure!(self.queue.len() < 16, "Command queue is full");
        self.queue.push_back(Work {
            commands,
            reply,
            wait: None,
            label: String::new(),
            result: Value::Null,
            language: None,
            retry_language: false,
        });
        Ok(())
    }
    pub fn tick(&mut self, c: &mut ContextData<'_>) -> bool {
        if self.current.is_none() {
            self.current = self.queue.pop_front();
        }
        let Some(mut work) = self.current.take() else {
            return false;
        };
        let progress = (|| -> Result<bool> {
            let had_wait = work.wait.is_some();
            if let Some(wait) = work.wait.take() {
                match wait {
                    Wait::Language(mut job) => match job.poll() {
                        None => {
                            work.wait = Some(Wait::Language(job));
                            return Ok(false);
                        }
                        Some(result) => {
                            let mut plan = result?;
                            language_commands(&plan)?;
                            self.last_language_plan = Some(plan.clone());
                            if self.auto_language && !work.retry_language {
                                plan["preview"] = json!(false);
                                apply_language(plan, &mut work, c)?;
                            } else {
                                plan["preview"] = json!(true);
                                self.language_input =
                                    Some(crate::natural_language::lines(&plan)?.join("; "));
                                self.preview = Some(plan.clone());
                                work.result = plan;
                            }
                        }
                    },
                    Wait::Backend(command) => {
                        if let Some(error) = self
                            .backend_error
                            .take()
                            .or_else(|| c.selections.initialization_error.take())
                        {
                            bail!("{error}");
                        }
                        if c.trajectory.is_none() {
                            work.wait = Some(Wait::Backend(command));
                            return Ok(false);
                        }
                        match execute(command, c)? {
                            Step::Done(value) => work.result = value,
                            Step::Wait(wait) => {
                                work.wait = Some(wait);
                                return Ok(true);
                            }
                        }
                    }
                    Wait::Input(restore) => {
                        match c.data.command_result.take() {
                            None => {
                                work.wait = Some(Wait::Input(restore));
                                return Ok(false);
                            }
                            Some(Err(error)) => bail!("{error}"),
                            Some(Ok(())) => {}
                        }
                        if let Some(path) = restore {
                            let needs = c.states.execute(
                                visualization_state::Action::Load(path, false),
                                c.app,
                                c.library,
                                c.trajectory,
                                c.source,
                                c.viewport,
                            )?;
                            if needs {
                                c.selections.ensure_backend(c.trajectory);
                            }
                            work.wait = Some(Wait::Saved);
                            return Ok(true);
                        }
                        work.result = json!("Inputs loaded");
                    }
                    Wait::Coordinates(mut job) => match job.poll() {
                        None => {
                            work.wait = Some(Wait::Coordinates(job));
                            return Ok(false);
                        }
                        Some(result) => {
                            work.result = result?;
                            self.exported = true;
                        }
                    },
                    Wait::Recording => match c.recorder.script_result() {
                        None => {
                            work.wait = Some(Wait::Recording);
                            return Ok(false);
                        }
                        Some(result) => {
                            result?;
                            work.result = json!(c.recorder.notice);
                        }
                    },
                    Wait::Analysis => {
                        if let Some(error) = &c.app.analysis_error {
                            bail!("{error}");
                        }
                        if c.app.interface_requested {
                            work.wait = Some(Wait::Analysis);
                            return Ok(false);
                        }
                        work.result = json!("Analysis ready");
                    }
                    Wait::History => {
                        if let Some(error) = c.history.error.take() {
                            bail!("{error}");
                        }
                        if c.history.busy() {
                            work.wait = Some(Wait::History);
                            return Ok(false);
                        }
                        if c.app.interface_requested {
                            work.wait = Some(Wait::Analysis);
                            return Ok(true);
                        }
                        work.result = json!(c.history.message);
                    }
                    Wait::Reader => {
                        let r = c.trajectory.as_ref().context("Selection reader stopped")?;
                        if let Some(error) = &r.error {
                            bail!("{error}");
                        }
                        if r.is_busy() {
                            work.wait = Some(Wait::Reader);
                            return Ok(false);
                        }
                        if work.language.is_some() {
                            c.app.ribbon_mesh();
                            if let Some(error) = &c.app.geometry_error {
                                bail!("{error}");
                            }
                        }
                        work.result = json!("OK");
                    }
                    Wait::Saved => {
                        if c.states.busy() {
                            work.wait = Some(Wait::Saved);
                            return Ok(false);
                        }
                        ensure!(
                            c.states.message.starts_with("Saved ")
                                || c.states.message == "View restored"
                                || c.states.message == "Exact view restored at its saved frame",
                            "{}",
                            c.states.message
                        );
                        if c.app.interface_requested {
                            work.wait = Some(Wait::Analysis);
                            return Ok(true);
                        }
                        work.result = json!(c.states.message);
                    }
                    Wait::Export(rx) => match rx.try_recv() {
                        Ok(result) => {
                            result?;
                            work.result = json!("PNG saved");
                            self.exported = true;
                        }
                        Err(TryRecvError::Empty) => {
                            work.wait = Some(Wait::Export(rx));
                            return Ok(false);
                        }
                        Err(TryRecvError::Disconnected) => bail!("Export worker stopped"),
                    },
                }
            }
            // Allow frame-derived geometry and camera updates before the next command.
            if had_wait {
                return Ok(true);
            }
            if let Some((label, command)) = work.commands.pop_front() {
                match command {
                    Command::LanguageMode(enabled) => {
                        self.discard_language();
                        self.language_mode = Some(enabled);
                        work.result = json!(if enabled {
                            "Natural-language mode on. Enter requests directly; Esc or ask mode off leaves."
                        } else {
                            "Natural-language mode off. Enter ordinary commands or ask followed by a request."
                        });
                        return Ok(true);
                    }
                    Command::Ask(ref prompt) => {
                        self.last_language_prompt = Some(prompt.clone());
                        self.last_language_plan = None;
                        self.language_attempt = 0;
                    }
                    Command::LanguageRetry => {
                        let prompt = self.last_language_prompt.as_ref().context(
                            "No language request to retry; enter ask followed by a request first",
                        )?;
                        let mut request = crate::natural_language::request(prompt, c);
                        self.language_attempt = self.language_attempt.saturating_add(1);
                        request["attempt"] = json!(self.language_attempt);
                        request["previous_commands"] = self
                            .last_language_plan
                            .as_ref()
                            .map(|p| p["commands"].clone())
                            .unwrap_or(json!([]));
                        self.discard_language();
                        work.retry_language = true;
                        work.label = "Retrying language request".into();
                        work.wait = Some(Wait::Language(crate::natural_language::Job::start(
                            c.python, request,
                        )?));
                        return Ok(true);
                    }
                    Command::LanguageConfirm(enabled) => {
                        self.auto_language = !enabled;
                        work.result = json!(if enabled {
                            "Language confirmation on: review commands, then Enter to run"
                        } else {
                            "Language confirmation off: interpreted commands execute directly"
                        });
                        return Ok(true);
                    }
                    Command::LanguageStatus => {
                        work.result = json!({"confirmation": !self.auto_language, "preview_pending": self.preview.is_some()});
                        return Ok(true);
                    }
                    Command::LanguageApply(mut plan) => {
                        if plan.is_null() {
                            plan = self
                                .preview
                                .take()
                                .context("No interpreted commands to apply")?;
                        }
                        plan["preview"] = json!(false);
                        self.discard_language();
                        apply_language(plan, &mut work, c)?;
                        return Ok(true);
                    }
                    _ => {}
                }
                if let Command::LanguageEnd(mut plan) = command {
                    plan["result"] = std::mem::take(&mut work.result);
                    plan["visible_atoms"] = json!(c.app.protein.atom_count());
                    plan["loaded_atoms"] = json!(
                        c.trajectory
                            .as_ref()
                            .map_or(c.app.protein.atom_count(), |r| r.topology.loaded_atoms)
                    );
                    work.result = plan;
                    work.language = None;
                    return Ok(true);
                }
                work.label = label;
                if !matches!(&command, Command::Extra(w) if crate::command_extra::read_only(w))
                    && !matches!(
                        command,
                        Command::Help(_)
                            | Command::Ask(_)
                            | Command::State
                            | Command::History
                            | Command::Undo
                            | Command::Redo
                            | Command::Save(_)
                            | Command::Export(..)
                    )
                {
                    c.history.begin(
                        c.app,
                        c.library,
                        c.trajectory.as_ref(),
                        c.source,
                        c.viewport,
                        &work.label,
                        matches!(
                            command,
                            Command::Rotate(..)
                                | Command::Pan(..)
                                | Command::Zoom(_)
                                | Command::Fit
                                | Command::Reset
                        ),
                        false,
                    );
                }
                match execute(command, c)? {
                    Step::Done(value) => work.result = value,
                    Step::Wait(wait) => work.wait = Some(wait),
                };
                return Ok(true);
            }
            Ok(true)
        })();
        match progress {
            Err(error) => {
                self.help_visible = false;
                self.failed = true;
                self.show_error = work.reply.is_none();
                self.message = format!("{}: {error:#}", work.label);
                if let Some(reply) = work.reply {
                    let _ = reply.send(json!({"ok":false,"error":self.message}));
                }
            }
            Ok(changed) => {
                if work.wait.is_none() && work.commands.is_empty() {
                    if !self.help_visible {
                        self.failed = false;
                        self.message = result_message(&work.result);
                    }
                    if let Some(reply) = work.reply {
                        let _ = reply.send(json!({"ok":true,"result":work.result}));
                    }
                } else {
                    if !self.help_visible {
                        self.message = format!("Running {}", work.label);
                    }
                    self.current = Some(work);
                }
                return changed;
            }
        }
        true
    }
}
fn result_message(value: &Value) -> String {
    if let (Some(commands), Some(preview)) =
        (value["commands"].as_array(), value["preview"].as_bool())
    {
        let heading = if preview {
            "Proposed commands (not applied):"
        } else {
            "Applied commands:"
        };
        let mut lines = vec![heading.to_owned()];
        lines.extend(
            commands
                .iter()
                .filter_map(Value::as_str)
                .map(|s| format!("  {s}")),
        );
        if let (Some(model), Some(seconds)) = (value["model"].as_str(), value["seconds"].as_f64()) {
            lines.push(format!("{model} · {seconds:.2} s"));
        }
        if !preview
            && let Some(result) = value.get("result")
            && !result.is_null()
            && result.as_str() != Some("OK")
        {
            lines.push(format!("Result:\n{}", result_message(result)));
        }
        return lines.join("\n");
    }
    if let Some(confirmation) = value["confirmation"].as_bool() {
        return format!(
            "Command review: {}\nPending proposal: {}",
            if confirmation { "on" } else { "off" },
            if value["preview_pending"].as_bool().unwrap_or(false) {
                "yes"
            } else {
                "no"
            }
        );
    }
    match value {
        Value::String(s) => s.clone(),
        v => serde_json::to_string_pretty(v).unwrap_or_default(),
    }
}

pub fn read_script(path: &Path) -> Result<Vec<String>> {
    let mut file = std::fs::File::open(path)
        .with_context(|| format!("Open {}", path.display()))?
        .take(1_048_577);
    let mut text = String::new();
    file.read_to_string(&mut text)?;
    ensure!(text.len() <= 1_048_576, "Script exceeds 1 MiB");
    let lines = text.lines().map(str::to_owned).collect::<Vec<_>>();
    ensure!(lines.len() <= MAX_COMMANDS, "At most 4096 lines per script");
    Ok(lines)
}

pub(crate) fn scheme(name: &str) -> Result<ColorSchemeType> {
    match parse(&["color".into(), name.into()])? {
        Command::Color(s) => Ok(s),
        _ => bail!("Unknown color scheme"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_results_are_readable_without_changing_api_values() {
        let mut plan = json!({"commands":["box off"],"clarification":"","model":"qwen3:4b","seconds":1.25,"preview":true});
        let text = result_message(&plan);
        assert!(text.contains("Proposed commands") && text.contains("box off"));
        assert!(!text.contains("\"commands\"") && !text.contains("\"preview\""));
        assert_eq!(plan["preview"], true);
        plan["preview"] = json!(false);
        assert!(result_message(&plan).contains("Applied commands"));
        plan["result"] = json!({"atoms":602});
        assert!(result_message(&plan).contains("602"));
        assert!(
            result_message(&json!({"confirmation":true,"preview_pending":false}))
                .contains("Command review: on")
        );
        assert_eq!(result_message(&json!("OK")), "OK");
        assert!(result_message(&json!({"atoms":602})).contains("\"atoms\""));
        assert!(
            parse(&words("ask").unwrap())
                .unwrap_err()
                .to_string()
                .contains("same line")
        );
    }
    #[test]
    fn reviewed_commands_preserve_quoted_semicolons_and_reject_empty_fragments() {
        assert_eq!(
            review_lines("layer color 'site; one' #FF0000; projection perspective").unwrap(),
            ["layer color 'site; one' #FF0000", "projection perspective"]
        );
        assert!(review_lines("pause; ; play").is_err());
        assert!(review_lines("layer color 'oops").is_err());
        assert!(matches!(
            parse(&words("ask confirm off").unwrap()).unwrap(),
            Command::LanguageConfirm(false)
        ));
        assert!(matches!(
            parse(&words("ask apply").unwrap()).unwrap(),
            Command::LanguageApply(_)
        ));
    }
    #[test]
    fn quoting_preserves_molecular_expressions_and_paths() {
        assert_eq!(
            words("group 'chain B' 'chainID B and name \"CA\"'").unwrap(),
            ["group", "chain B", "chainID B and name \"CA\""]
        );
        assert_eq!(
            words("save '/tmp/a b.pvstate.json.gz'").unwrap()[1],
            "/tmp/a b.pvstate.json.gz"
        );
        for line in ["'oops", "help\\", "help\nplay"] {
            assert!(words(line).is_err());
        }
    }
    #[test]
    fn reject_invalid_commands_before_queuing() {
        let mut e = Engine::default();
        for line in [
            "zoom NaN",
            "zoom 0",
            "rotate q 5",
            "speed 101",
            "export a.png 0 2",
            "layer color x #gg0000",
            "play extra",
        ] {
            assert!(
                e.submit(vec!["rotate y 20".into(), line.into()], None)
                    .is_err(),
                "{line}"
            );
            assert!(!e.busy());
        }
    }
    #[test]
    fn scripts_are_bounded_and_report_source_line() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("test script.traj");
        std::fs::write(&p, "# comment\nrotate y 30\nno-such-command\n").unwrap();
        let error = Engine::default()
            .submit(vec![format!("source '{}'", p.display())], None)
            .unwrap_err();
        assert!(format!("{error:#}").contains(":3"));
        std::fs::write(&p, "source recursive.traj\n").unwrap();
        assert!(
            Engine::default()
                .submit(vec![format!("source '{}'", p.display())], None)
                .is_err()
        );
    }
    #[test]
    fn help_overview_contains_every_command_and_topics_match_the_catalogue() {
        let overview = help_text("").unwrap();
        let names = overview
            .split(|c: char| !c.is_alphanumeric() && c != '-')
            .collect::<std::collections::BTreeSet<_>>();
        for (name, syntax) in HELP {
            assert!(names.contains(name), "missing {name}");
            assert_eq!(help_text(name).unwrap(), *syntax);
            assert!(help_text("all").unwrap().contains(syntax));
        }
        assert!(help_text("nonexistent").is_err());
        assert!(matches!(
            parse(&words("help zoom").unwrap()).unwrap(),
            Command::Help(_)
        ));
        assert!(parse(&words("help nonexistent").unwrap()).is_err());
    }
    #[test]
    fn help_is_read_only_and_not_blocked_by_queued_viewer_work() {
        let mut engine = Engine::default();
        engine.submit(vec!["rotate y 30".into()], None).unwrap();
        engine.submit(vec!["help".into()], None).unwrap();
        assert_eq!(engine.message, help_text("").unwrap());
        assert!(engine.busy());
        let (tx, rx) = mpsc::sync_channel(1);
        engine.submit(vec!["help zoom".into()], Some(tx)).unwrap();
        assert_eq!(rx.try_recv().unwrap()["result"], "zoom FACTOR");
        assert_eq!(engine.message, help_text("").unwrap());
    }
}
