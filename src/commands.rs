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
    ("help", "help [COMMAND|all]"),
    ("state", "state"),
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
        "color structure|element|chain|bfactor|rainbow|plddt|hydrophobicity|restype|charge|potential|nucleotide",
    ),
    ("material", "material PRESET"),
    (
        "render",
        "render ascii|braille|fine-dots|octant|quadrant|halfblock|pixels",
    ),
    (
        "layer",
        "layer add NAME STYLE EXPRESSION\nlayer color NAME #RRGGBB\nlayer material NAME PRESET\nlayer show|hide|delete NAME",
    ),
    ("base", "base on|off"),
    ("rotate", "rotate x|y|z DEGREES"),
    ("pan", "pan DX DY (viewport units)"),
    ("zoom", "zoom FACTOR"),
    ("fit", "fit"),
    ("reset", "reset"),
    ("projection", "projection orthographic|perspective"),
    ("spin", "spin on|off"),
    ("box", "box on|off"),
    ("text", "text on|off"),
    ("ligands", "ligands on|off"),
    ("play", "play"),
    ("pause", "pause"),
    ("frame", "frame INDEX (zero-based)"),
    ("speed", "speed 0..10"),
    ("save", "save PATH (saved view, no overwrite)"),
    ("load", "load PATH (restore view on current source)"),
    (
        "export",
        "export PATH.png [WIDTH HEIGHT] (pixel rendering, no overwrite)",
    ),
    ("source", "source PATH (run a command file)"),
];

pub fn help_text(topic: &str) -> Result<String> {
    if topic.is_empty() {
        return Ok(format!(
            "{} commands · help NAME: syntax · help all: full reference\nSelections: select, add, remove, group, group-live\nAppearance: style, color, material, render, layer, base\nCamera: rotate, pan, zoom, fit, reset, projection, spin\nDisplay: box, text, ligands\nPlayback: play, pause, frame, speed\nFiles: save, load, export, source · Reference: help, state",
            HELP.len()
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
enum Command {
    Help(String),
    State,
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
fn on(s: &str) -> Result<bool> {
    match s {
        "on" => Ok(true),
        "off" => Ok(false),
        _ => bail!("Use on or off"),
    }
}
fn number(s: &str) -> Result<f64> {
    let n: f64 = s.parse().context("Expected a finite number")?;
    ensure!(
        n.is_finite() && n.abs() <= 1e6,
        "Number must be finite and within ±1000000"
    );
    Ok(n)
}
fn rgb(s: &str) -> Result<[u8; 3]> {
    let s = s.strip_prefix('#').unwrap_or(s);
    ensure!(s.len() == 6 && s.is_ascii(), "Use #RRGGBB");
    Ok([
        u8::from_str_radix(&s[0..2], 16)?,
        u8::from_str_radix(&s[2..4], 16)?,
        u8::from_str_radix(&s[4..6], 16)?,
    ])
}
fn style(s: &str) -> Result<layers::Style> {
    Ok(match s {
        "backbone" => layers::Style::Backbone,
        "tube" => layers::Style::Tube,
        "cartoon" => layers::Style::VmdCartoon,
        "newcartoon" => layers::Style::Cartoon,
        "wireframe" | "sticks" => layers::Style::Sticks,
        "surface" => layers::Style::Surface,
        "spheres" => layers::Style::Spheres,
        "sidechains" => layers::Style::Sidechains,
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
            _ => bail!("Unknown color scheme: {s}"),
        }),
        ["material", s] => Command::Material((*s).into()),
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
        _ => bail!("Unknown command or arguments; type help"),
    })
}

pub struct ContextData<'a> {
    pub app: &'a mut App,
    pub trajectory: &'a mut Option<Trajectory>,
    pub selections: &'a mut scene_selection::Controller,
    pub library: &'a mut materials::Library,
    pub states: &'a mut Manager,
    pub source: &'a Source,
    pub viewport: Rect,
    pub terminal: (u16, u16),
}
fn preset(library: &materials::Library, name: &str) -> Result<materials::Material> {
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

enum Wait {
    Backend(Command),
    Reader,
    Saved,
    Export(Receiver<Result<()>>),
}
enum Step {
    Done(Value),
    Wait(Wait),
}
fn execute(command: Command, c: &mut ContextData<'_>) -> Result<Step> {
    let needs_backend = matches!(command, Command::Select { .. } | Command::LayerAdd(..));
    if needs_backend && c.trajectory.is_none() {
        c.selections.ensure_backend(c.trajectory);
        return Ok(Step::Wait(Wait::Backend(command)));
    }
    let app = &mut *c.app;
    match command {
        Command::Help(topic) => return Ok(Step::Done(json!(help_text(&topic)?))),
        Command::State => {
            return Ok(Step::Done(
                json!({"version":env!("CARGO_PKG_VERSION"),"atoms":app.protein.atom_count(),"style":app.viz_mode.name(),"render":app.render_mode.name(),"color":app.color_scheme.scheme_type.name(),"camera":app.camera,"layers":app.layers.items,"base":app.layers.base_visible,"frame":c.trajectory.as_ref().map(|r|r.frame),"frames":c.trajectory.as_ref().map(|r|r.topology.frames),"playing":c.trajectory.as_ref().is_some_and(|r|r.playing)}),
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
            }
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
        Command::Pan(x, y) => app.camera.pan(x, y),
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
            app.camera.reset();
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
}
#[derive(Default)]
pub struct Engine {
    queue: VecDeque<Work>,
    current: Option<Work>,
    pub message: String,
    pub failed: bool,
    backend_error: Option<String>,
    pub show_error: bool,
    help_visible: bool,
}
impl Engine {
    pub fn backend_failed(&mut self, error: &str) {
        if self
            .current
            .as_ref()
            .is_some_and(|work| matches!(work.wait, Some(Wait::Backend(_))))
        {
            self.backend_error = Some(error.to_owned());
        }
    }
    pub fn owns_scene(&self) -> bool {
        self.current.is_some()
    }
    pub fn waiting(&self) -> bool {
        self.current.as_ref().is_some_and(|w| w.wait.is_some())
    }
    pub fn busy(&self) -> bool {
        self.current.is_some() || !self.queue.is_empty()
    }
    pub fn submit(&mut self, lines: Vec<String>, reply: Option<SyncSender<Value>>) -> Result<()> {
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
        ensure!(self.queue.len() < 16, "Command queue is full");
        self.queue.push_back(Work {
            commands,
            reply,
            wait: None,
            label: String::new(),
            result: Value::Null,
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
                    Wait::Reader => {
                        let r = c.trajectory.as_ref().context("Selection reader stopped")?;
                        if let Some(error) = &r.error {
                            bail!("{error}");
                        }
                        if r.is_busy() {
                            work.wait = Some(Wait::Reader);
                            return Ok(false);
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
                        work.result = json!(c.states.message);
                    }
                    Wait::Export(rx) => match rx.try_recv() {
                        Ok(result) => {
                            result?;
                            work.result = json!("PNG saved");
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
                work.label = label;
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
                        self.message = match &work.result {
                            Value::String(s) => s.clone(),
                            v => serde_json::to_string_pretty(v).unwrap_or_default(),
                        };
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

#[cfg(test)]
mod tests {
    use super::*;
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
