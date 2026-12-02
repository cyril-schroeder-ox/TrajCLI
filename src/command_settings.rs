//! Validated scalar settings shared by scripts, the command bar and undo.
use crate::{
    app::App,
    materials::Library,
    trajectory::Trajectory,
    visualization_state::{SavedState, Source},
};
use anyhow::{Context, Result, bail, ensure};
use ratatui::layout::Rect;
use serde_json::{Value, json};

pub const KEYS: &[&str] = &[
    "brightness",
    "hydrogens",
    "flat-colours",
    "quality",
    "nucleotide-style",
    "bond-scale",
    "tube-radius-scale",
    "ion-radius-scale",
    "ligand-radius-scale",
    "helix-width",
    "sheet-width",
    "surface-spacing",
    "surface-opacity",
    "silhouette",
    "silhouette-width",
    "silhouette-depth-jump",
    "axes",
    "axes-position",
    "images.counts",
    "images.symmetric",
    "follow",
    "detail",
    "chain",
    "rotation-frame",
    "rotation-speed",
    "camera.target",
    "camera.distance",
    "camera.rot_x",
    "camera.rot_y",
    "camera.rot_z",
    "camera.pan_x",
    "camera.pan_y",
    "camera.zoom",
    "camera.auto_rotate",
    "camera.auto_rotate_x",
    "camera.auto_rotate_z",
    "speed",
    "stride",
    "reverse",
    "loop",
    "material.protein.ambient",
    "material.protein.diffuse",
    "material.protein.specular",
    "material.protein.shininess",
    "material.protein.opacity",
    "material.protein.glow",
    "material.ligands.ambient",
    "material.ligands.diffuse",
    "material.ligands.specular",
    "material.ligands.shininess",
    "material.ligands.opacity",
    "material.ligands.glow",
    "material.ions.ambient",
    "material.ions.diffuse",
    "material.ions.specular",
    "material.ions.shininess",
    "material.ions.opacity",
    "material.ions.glow",
    "material.surface.ambient",
    "material.surface.diffuse",
    "material.surface.specular",
    "material.surface.shininess",
    "material.surface.opacity",
    "material.surface.glow",
];
fn path(key: &str) -> Result<String> {
    let p = match key {
        "follow" => "follow_center",
        "detail" => "full_detail",
        "chain" => "current_chain",
        "rotation-frame" => "camera.rotation_frame",
        "rotation-speed" => "camera.rotation_speed",
        "silhouette" => "render_options.silhouette.enabled",
        "silhouette-width" => "render_options.silhouette.width",
        "silhouette-depth-jump" => "render_options.silhouette.depth_jump",
        "axes" => "render_options.axes.visible",
        "axes-position" => "render_options.axes.position",
        "images.counts" => "render_options.periodic_images.counts",
        "images.symmetric" => "render_options.periodic_images.symmetric",
        "surface-opacity" => "render_options.materials.surface.opacity",
        "speed" => "playback.speed",
        "stride" => "playback.stride",
        "reverse" => "playback.reverse",
        "loop" => "playback.looping",
        k if k.starts_with("material.") && KEYS.contains(&k) => {
            return Ok(format!("render_options.materials.{}", &k[9..]));
        }
        k if k.starts_with("camera.") && KEYS.contains(&k) => k,
        k if KEYS.contains(&k) => return Ok(format!("render_options.{}", k.replace('-', "_"))),
        _ => bail!("Unknown setting: {key}. Use get for settings and current values"),
    };
    Ok(p.into())
}
pub fn values(key: &str) -> &'static [&'static str] {
    match key {
        "quality" => &["low", "medium", "high"],
        "nucleotide-style" => &[
            "plain",
            "filled",
            "slab",
            "tube-slab",
            "tube-ellipsoid",
            "tube-muffler",
            "ladder",
            "stubs",
        ],
        "rotation-frame" => &["screen", "molecule"],
        "axes-position" => &[
            "top-left",
            "top",
            "top-right",
            "left",
            "right",
            "bottom-left",
            "bottom",
            "bottom-right",
        ],
        "detail" => &["auto", "full"],
        "hydrogens"
        | "flat-colours"
        | "silhouette"
        | "axes"
        | "follow"
        | "reverse"
        | "loop"
        | "images.symmetric"
        | "camera.auto_rotate"
        | "camera.auto_rotate_x"
        | "camera.auto_rotate_z" => &["on", "off"],
        _ => &[],
    }
}
fn pointer(path: &str) -> String {
    format!("/{}", path.replace('.', "/"))
}
fn capture(
    app: &App,
    lib: &Library,
    r: Option<&Trajectory>,
    source: &Source,
    viewport: Rect,
) -> SavedState {
    let mut state = SavedState::capture_history(app, lib, r, source, viewport);
    state.strip_calculated();
    if r.is_some() {
        state.reader = Some(std::sync::Arc::new(json!({})));
    }
    state
}
pub fn get(
    app: &App,
    lib: &Library,
    r: Option<&Trajectory>,
    source: &Source,
    viewport: Rect,
    key: Option<&str>,
) -> Result<Value> {
    let state = serde_json::to_value(capture(app, lib, r, source, viewport))?;
    if let Some(key) = key {
        return state
            .pointer(&pointer(&path(key)?))
            .cloned()
            .context("No trajectory loaded");
    }
    let mut result = serde_json::Map::new();
    for key in KEYS {
        if let Some(v) = state.pointer(&pointer(&path(key)?)) {
            result.insert((*key).into(), v.clone());
        }
    }
    Ok(Value::Object(result))
}
#[allow(clippy::too_many_arguments)]
pub fn set(
    app: &mut App,
    lib: &mut Library,
    r: &mut Option<Trajectory>,
    source: &Source,
    viewport: Rect,
    key: &str,
    text: &str,
) -> Result<()> {
    let path = path(key)?;
    let mut value = serde_json::to_value(capture(app, lib, r.as_ref(), source, viewport))?;
    let slot = value
        .pointer_mut(&pointer(&path))
        .context("No trajectory loaded")?;
    *slot = if slot.is_boolean() {
        json!(match (key, text) {
            ("detail", "full") => true,
            ("detail", "auto") => false,
            (_, "on" | "true") => true,
            (_, "off" | "false") => false,
            _ => bail!("Use on or off (detail: auto or full)"),
        })
    } else if slot.is_string() {
        let normalized = |s: &str| {
            s.chars()
                .filter(|c| !matches!(c, '-' | '_' | ' '))
                .flat_map(char::to_lowercase)
                .collect::<String>()
        };
        let choice = values(key)
            .iter()
            .find(|v| normalized(v) == normalized(text))
            .context("Unknown setting value")?;
        let current = slot.as_str().unwrap();
        if key == "nucleotide-style" || current.chars().next().is_some_and(char::is_uppercase) {
            json!(
                choice
                    .split('-')
                    .map(|s| {
                        let mut c = s.chars();
                        c.next()
                            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                            .unwrap_or_default()
                    })
                    .collect::<String>()
            )
        } else {
            json!(choice)
        }
    } else if slot.is_u64() {
        json!(
            text.parse::<u64>()
                .context("Expected a nonnegative integer")?
        )
    } else if slot.is_number() {
        let n = text.parse::<f64>().context("Expected a finite number")?;
        ensure!(
            n.is_finite() && n.abs() <= 1e6,
            "Expected finite number within ±1000000"
        );
        json!(n)
    } else if slot.is_array() {
        serde_json::from_str(text).context("Use a JSON array, e.g. '[1,0,0]'")?
    } else {
        bail!("This setting is not scalar");
    };
    let next: SavedState = serde_json::from_value(value)?;
    next.validate()?;
    if key == "rotation-speed" {
        ensure!(
            (0.0001..=100.0).contains(&text.parse::<f64>()?),
            "Rotation speed must be 0.0001..100 radians/s"
        );
    }
    if key == "chain" {
        let n = text.parse::<usize>()?;
        ensure!(
            n < app.protein.chains.len(),
            "Chain index out of range (zero-based)"
        );
    }
    if key.starts_with("images.") {
        ensure!(app.box_geometry.is_some(), "No valid unit cell available");
    }
    let playing = r.as_ref().is_some_and(|r| r.playing);
    let calculated = app.color_scheme.clone();
    next.apply_history_visual(app, lib, r.as_mut())?;
    app.color_scheme = app.color_scheme.clone().with_calculated_from(&calculated);
    lib.sync_options(app.render_options);
    app.render_options
        .periodic_images
        .set_cell(app.box_geometry);
    if let Some(r) = r {
        r.playing = playing;
    }
    Ok(())
}
