//! Domain operations that extend the compact command parser.
use crate::{
    appearance::Target,
    commands::{ContextData, Step, Wait, number, on, preset, scheme, style},
    materials::Material,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::json;
use std::path::Path;

fn color(text: &str) -> Result<[u8; 3]> {
    crate::appearance::parse_hex(text)
        .or_else(|| crate::colours::named(text))
        .context("Use #RRGGBB or a named colour")
}
fn optional_color(text: &str) -> Result<Option<[u8; 3]>> {
    if text == "random" {
        return Ok(Some(crate::appearance::random_color()));
    }
    if text == "default" || text == "inherit" {
        Ok(None)
    } else {
        color(text).map(Some)
    }
}
fn parameter(material: &mut Material, field: &str, text: &str) -> Result<()> {
    let i = [
        "ambient",
        "diffuse",
        "specular",
        "shininess",
        "opacity",
        "glow",
    ]
    .iter()
    .position(|v| *v == field)
    .context("Material field: ambient, diffuse, specular, shininess, opacity or glow")?;
    material.set(i, number(text)?)
}
pub fn execute(words: &[String], c: &mut ContextData<'_>) -> Result<Step> {
    let w = words.iter().map(String::as_str).collect::<Vec<_>>();
    match w.as_slice() {
        [op @ ("show" | "hide"), expression @ ..] if !expression.is_empty() => {
            c.trajectory
                .as_mut()
                .context("Selection reader unavailable")?
                .visibility(expression.join(" "), *op == "show")?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["cancel", target] if matches!(*target, "coordinates" | "input" | "recording" | "all") => {
            if matches!(*target, "input" | "all") {
                c.data.cancel_command();
            }
            if matches!(*target, "recording" | "all") {
                c.recorder.cancel();
            }
        }
        ["keys", "save", path, "overwrite"] => {
            c.bindings
                .write_map(Path::new(path), *c.keyboard_layout, true, true)?
        }

        ["property", "values", args @ ..] if args.is_empty() || args.len() == 2 => {
            return Ok(Step::Done(c.app.color_scheme.property_page(
                if args.is_empty() { 0 } else { args[0].parse()? },
                if args.is_empty() {
                    1000
                } else {
                    args[1].parse()?
                },
            )?));
        }

        ["settings", "export-dir", path] => {
            *c.export_dir = crate::exports::directory(Some(Path::new(path)))?
        }

        ["entity", "get", kind, name] => {
            let target = match *kind {
                "chain" => Target::Chain((*name).into()),
                "ligand" => Target::Ligand((*name).into()),
                "ion" => Target::Ion((*name).into()),
                "element" => Target::Element(name.to_ascii_uppercase()),
                _ => bail!("Use chain, ligand, ion or element"),
            };
            return Ok(Step::Done(json!(crate::appearance::resolved_color(
                c.app, &target
            ))));
        }

        ["fps", value] => {
            c.trajectory
                .as_mut()
                .context("No trajectory loaded")?
                .set_speed(crate::trajectory::speed_from_legacy_fps(number(value)?)?);
        }
        [
            key @ ("pbc" | "fit-selection" | "image-reference" | "load-stride" | "water-cache"),
            value,
        ] => {
            let (key, value) = match *key {
                "pbc" => ("pbc", json!(value)),
                "fit-selection" => (
                    "fit",
                    if *value == "none" {
                        serde_json::Value::Null
                    } else {
                        json!(value)
                    },
                ),
                "image-reference" => (
                    "image_reference",
                    if *value == "none" {
                        serde_json::Value::Null
                    } else {
                        json!(value)
                    },
                ),
                "load-stride" => ("load_stride", json!(value.parse::<u32>()?)),
                _ => ("water_cache", json!(on(value)?)),
            };
            let mut updates = serde_json::Map::new();
            updates.insert(key.into(), value);
            c.trajectory
                .as_mut()
                .context("No reader")?
                .configure(serde_json::Value::Object(updates))?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["contacts", "off"] => {
            c.trajectory
                .as_mut()
                .context("No reader")?
                .configure(json!({"group_a":null,"group_b":null}))?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["contacts", a, b, cutoff] => {
            c.trajectory
                .as_mut()
                .context("No reader")?
                .configure(json!({"group_a":a,"group_b":b,"cutoff":number(cutoff)?}))?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["ions", "off"] => {
            c.trajectory
                .as_mut()
                .context("No reader")?
                .configure(json!({"ions_cutoff":null,"ions_around":null}))?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["ions", cutoff, rest @ ..] if rest.len() <= 1 => {
            let mut config = json!({"ions_cutoff":number(cutoff)?});
            if let Some(reference) = rest.first() {
                config["ions_around"] = json!(reference);
            }
            c.trajectory
                .as_mut()
                .context("No reader")?
                .configure(config)?;
            return Ok(Step::Wait(Wait::Reader));
        }

        ["info", args @ ..] if args.is_empty() || args.len() == 2 => {
            let r = c
                .trajectory
                .as_ref()
                .context("No selection/trajectory reader active")?;
            let start = if args.is_empty() {
                0
            } else {
                args[0].parse::<usize>()?
            };
            let count = if args.is_empty() {
                1000
            } else {
                args[1].parse::<usize>()?
            };
            ensure!(
                count <= 10000 && start <= r.topology.atoms.len(),
                "Mapping range invalid; count must be <=10000"
            );
            return Ok(Step::Done(
                json!({"topology_atoms":r.topology.atom_count,"rendered_atoms":r.topology.atoms.len(),"decoded_atoms":r.topology.decoded_atoms,"selection":r.topology.selection,"water_cache":r.topology.water_cache,"original_indices_1based":r.topology.atoms.iter().skip(start).take(count).map(|a|a.index+1).collect::<Vec<_>>(),"mapping_start":start,"mapping_total":r.topology.atoms.len(),"segments":r.topology.segments,"frames":r.topology.frames,"frame":r.frame,"time_ps":r.time_ps,"metrics":r.metrics,"units":"angstrom","pbc":r.topology.config["pbc"],"pbc_kernel":r.topology.pbc_kernel,"trajectories":r.topology.trajectories,"mapping_note":"XTC contains no atom identities; full topology order must match the trajectory"}),
            ));
        }

        ["property", "sasa", args @ ..] if args.is_empty() || args.len() == 2 => {
            let mut options = json!({"kind":"sasa"});
            if args.len() == 2 {
                options["samples"] = json!(args[0].parse::<usize>()?);
                options["probe"] = json!(number(args[1])?);
            }
            c.trajectory
                .as_mut()
                .context("Selection reader unavailable")?
                .property(options)?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["property", "rmsf", first, last, stride, rest @ ..] if rest.len() <= 2 => {
            let mut options = json!({"kind":"rmsf","first":first.parse::<usize>()?,"last":last.parse::<usize>()?,"stride":stride.parse::<usize>()?});
            if let Some(fit) = rest.first() {
                options["fit"] = json!(fit);
            }
            if let Some(selection) = rest.get(1) {
                options["selection"] = json!(selection);
            }
            c.trajectory
                .as_mut()
                .context("Selection reader unavailable")?
                .property(options)?;
            return Ok(Step::Wait(Wait::Reader));
        }

        [op @ ("open" | "fetch" | "append"), args @ ..] if !args.is_empty() => {
            let mut args = args.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
            let mut stride = 1;
            if let Some(i) = args.iter().position(|s| s == "--load-stride") {
                ensure!(i + 2 == args.len(), "--load-stride N must be last");
                stride = args[i + 1].parse::<u32>()?;
                args.truncate(i);
            }
            let append = *op == "append";
            let topology = if append {
                c.source.topology.to_string_lossy().into_owned()
            } else {
                ensure!(!args.is_empty(), "Supply an input");
                args.remove(0)
            };
            let existing = c
                .trajectory
                .as_ref()
                .map(|r| {
                    r.topology
                        .trajectories
                        .iter()
                        .map(|p| p.path.clone())
                        .collect()
                })
                .unwrap_or_default();
            c.data.command_open(
                topology,
                args,
                append,
                stride,
                c.python.into(),
                c.pbc.into(),
                c.water_cache,
                existing,
            )?;
            return Ok(Step::Wait(Wait::Input(None)));
        }
        ["reopen", path] => {
            let saved = crate::visualization_state::SavedState::read(Path::new(path))?;
            saved.source.check_files()?;
            let paths = saved
                .source
                .trajectory
                .iter()
                .chain(&saved.source.additional_trajectories)
                .map(|p| p.to_string_lossy().into_owned())
                .collect();
            c.data.command_open(
                saved.source.topology.to_string_lossy().into_owned(),
                paths,
                false,
                1,
                c.python.into(),
                c.pbc.into(),
                c.water_cache,
                Vec::new(),
            )?;
            return Ok(Step::Wait(Wait::Input(Some((*path).into()))));
        }
        ["apply", path] => {
            let needs = c.states.execute(
                crate::visualization_state::Action::Load((*path).into(), true),
                c.app,
                c.library,
                c.trajectory,
                c.source,
                c.viewport,
            )?;
            if needs {
                c.selections.ensure_backend(c.trajectory);
            }
            return Ok(Step::Wait(Wait::Saved));
        }
        ["save", path, flags @ ..] if !flags.is_empty() => {
            ensure!(
                flags
                    .iter()
                    .all(|s| matches!(*s, "overwrite" | "relative" | "absolute")),
                "Use overwrite, relative or absolute"
            );
            c.states.paths_relative(!flags.contains(&"absolute"));
            c.states.execute(
                crate::visualization_state::Action::Save(
                    (*path).into(),
                    flags.contains(&"overwrite"),
                ),
                c.app,
                c.library,
                c.trajectory,
                c.source,
                c.viewport,
            )?;
            return Ok(Step::Wait(Wait::Saved));
        }
        ["save-copy", source, destination] => {
            c.states.execute(
                crate::visualization_state::Action::Duplicate(
                    (*source).into(),
                    (*destination).into(),
                ),
                c.app,
                c.library,
                c.trajectory,
                c.source,
                c.viewport,
            )?;
            return Ok(Step::Wait(Wait::Saved));
        }
        ["backup", mode @ ("now" | "load" | "reopen")] => {
            let path = crate::backup::state_path();
            if *mode == "reopen" {
                return execute(&["reopen".into(), path.to_string_lossy().into_owned()], c);
            }
            let action = if *mode == "now" {
                crate::visualization_state::Action::Save(path, true)
            } else {
                crate::visualization_state::Action::Load(path, false)
            };
            let needs =
                c.states
                    .execute(action, c.app, c.library, c.trajectory, c.source, c.viewport)?;
            if needs {
                c.selections.ensure_backend(c.trajectory);
            }
            return Ok(Step::Wait(Wait::Saved));
        }
        ["backup", setting, value] => {
            let mut next = c.backups.settings;
            match *setting {
                "auto" => next.enabled = on(value)?,
                "interval" => next.minutes = value.parse()?,
                _ => bail!("Use backup auto on|off or backup interval MINUTES"),
            };
            next.save()?;
            c.backups.configure(next, std::time::Instant::now());
        }
        ["settings", "save"] => {
            c.library.active = c.app.render_options.materials;
            c.library.silhouette = c.app.render_options.silhouette;
            c.library.flat_colours = c.app.render_options.flat_colours;
            c.library.axes = c.app.render_options.axes;
            c.library.brightness = c.app.render_options.brightness;
            c.library.bond_scale = c.app.render_options.bond_scale;
            c.library.tube_radius_scale = c.app.render_options.tube_radius_scale;
            c.library.ion_radius_scale = c.app.render_options.ion_radius_scale;
            c.library.ligand_radius_scale = c.app.render_options.ligand_radius_scale;
            c.library.helix_width = c.app.render_options.helix_width;
            c.library.sheet_width = c.app.render_options.sheet_width;
            c.library.surface_spacing = c.app.render_options.surface_spacing;
            c.library.save(c.materials_path)?;
        }
        ["settings", "mouse", value] => {
            let yes = on(value)?;
            crate::mouse::capture(yes)?;
            *c.mouse_enabled = yes;
        }
        ["settings", "wildcards", value] => crate::fuzzy::remember_wildcards(on(value)?)?,
        ["settings", "keyboard", value] => {
            let layout = match *value {
                "english" => crate::keybindings::KeyboardLayout::English,
                "swiss" => crate::keybindings::KeyboardLayout::Swiss,
                _ => bail!("Use english or swiss"),
            };
            let next = crate::keybindings::KeyBindings::from_map(
                layout,
                c.bindings.overrides(*c.keyboard_layout),
            )?;
            layout.remember()?;
            *c.bindings = next;
            *c.keyboard_layout = layout;
        }
        ["settings", "downloads"] => *c.downloads_requested = true,
        ["keys", "list"] => return Ok(Step::Done(json!(c.bindings.mapping()))),
        ["keys", "bind", action, key] => {
            let mut map = c.bindings.overrides(*c.keyboard_layout);
            map.insert((*action).into(), (*key).into());
            *c.bindings = crate::keybindings::KeyBindings::from_map(*c.keyboard_layout, map)?;
        }
        ["keys", "load", path] => {
            *c.bindings = crate::keybindings::KeyBindings::from_map(
                *c.keyboard_layout,
                crate::keybindings::KeyBindings::read_map(Path::new(path))?,
            )?
        }
        ["keys", "save", path] => {
            c.bindings
                .write_map(Path::new(path), *c.keyboard_layout, true, false)?
        }
        ["keys", "reset"] => {
            *c.bindings =
                crate::keybindings::KeyBindings::from_map(*c.keyboard_layout, Default::default())?
        }
        ["coordinates", path, args @ ..]
            if args.is_empty() || args.len() == 1 || args.len() == 4 =>
        {
            let reader = c
                .trajectory
                .as_ref()
                .context("Selection reader unavailable")?;
            let mut request =
                crate::coordinate_export::request(c.source, Some(reader), reader.frame);
            request["path"] = json!(crate::exports::path(path, c.export_dir.as_deref())?);
            let selection = args.first().copied().unwrap_or("displayed");
            if selection == "displayed" {
                request["indices"] =
                    json!(crate::coordinate_export::displayed_indices(c.app, reader)?);
            } else {
                request["selection"] = json!(selection);
            }
            if args.len() == 4 {
                let first = args[1].parse::<usize>()?;
                let last = args[2].parse::<usize>()?;
                let stride = args[3].parse::<usize>()?;
                ensure!(
                    first <= last && last < reader.topology.frames && stride > 0,
                    "Invalid zero-based range or stride"
                );
                request["first"] = json!(first);
                request["last"] = json!(last);
                request["stride"] = json!(stride);
            }
            return Ok(Step::Wait(Wait::Coordinates(
                crate::coordinate_export::Job::start(c.python, request)?,
            )));
        }
        ["record", "quality", value] => c.recorder.quality = quality_value(value)?,
        ["record", "status"] => return Ok(Step::Done(c.recorder.script_status())),
        ["record", "start", args @ ..] if args.len() <= 1 => {
            let style = export_style(args.first().copied().unwrap_or("viewport"))?;
            c.recorder.script_start(c.viewport, style)?;
        }
        ["record", "stop"] => {
            c.recorder.stop();
        }
        ["record", "discard"] => c.recorder.cancel(),
        ["record", "save", path, flags @ ..] if flags.is_empty() || *flags == ["overwrite"] => {
            c.recorder
                .script_save((*path).into(), flags.contains(&"overwrite"))?;
            return Ok(Step::Wait(Wait::Recording));
        }
        ["movie", path, axis, frames, fps, rest @ ..] if rest.len() <= 2 => {
            let axis = match *axis {
                "x" => 0,
                "y" => 1,
                "z" => 2,
                _ => bail!("Axis must be x, y or z"),
            };
            ensure!(
                rest.iter()
                    .all(|s| matches!(*s, "viewport" | "pixels" | "--overwrite")),
                "Unknown movie option"
            );
            let style = export_style(
                rest.iter()
                    .find(|s| **s != "--overwrite")
                    .copied()
                    .unwrap_or("viewport"),
            )?;
            c.recorder.script_movie(
                c.app,
                c.viewport,
                (*path).into(),
                axis,
                frames.parse()?,
                fps.parse()?,
                style,
                rest.contains(&"--overwrite"),
            )?;
            return Ok(Step::Wait(Wait::Recording));
        }
        ["export", raw_path, options @ ..] => {
            let destination = crate::exports::path(raw_path, c.export_dir.as_deref())?;
            let path = destination.to_str().context("Export path must be UTF-8")?;
            ensure!(
                Path::new(path)
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("png")),
                "Use a .png path"
            );
            let mut width = 1280;
            let mut height = 960;
            let mut transparent = false;
            let mut replace = false;
            let mut style = crate::exports::Style::Pixels;
            let mut quality = c.app.render_options.quality;
            let mut i = 0;
            if options.first().is_some_and(|s| !s.starts_with("--")) {
                ensure!(options.len() >= 2, "Supply width and height");
                width = options[0].parse()?;
                height = options[1].parse()?;
                i = 2;
            }
            while i < options.len() {
                match options[i] {
                    "--transparent" => transparent = true,
                    "--overwrite" => replace = true,
                    "--style" | "--quality" => {
                        ensure!(i + 1 < options.len(), "Missing option value");
                        let key = options[i];
                        i += 1;
                        if key == "--style" {
                            style = export_style(options[i])?;
                        } else {
                            quality = quality_value(options[i])?;
                        }
                    }
                    _ => bail!("Unknown export option"),
                };
                i += 1;
            }
            ensure!(
                !Path::new(path).exists() || replace,
                "Destination already exists"
            );
            crate::render::snapshot::validate_dimensions(width, height)?;
            crate::screenshot::Scene::preflight(c.app, width, height, quality)?;
            let scene = crate::screenshot::Scene::capture(c.app, c.viewport).with_quality(quality);
            let viewport = if style == crate::exports::Style::Viewport {
                if c.app.render_mode == crate::app::RenderMode::FullHD {
                    Some(
                        crate::screenshot::render_current_pixels(
                            c.app,
                            c.viewport,
                            u32::from(c.viewport.width) * 8,
                            u32::from(c.viewport.height) * 16,
                            transparent,
                        )
                        .into_rgba8(),
                    )
                } else {
                    Some(crate::recording::text_image(
                        c.viewport_cache
                            .recording_cells()
                            .context("Viewport has not been rendered yet")?,
                        c.app.appearance.background,
                        transparent,
                    ))
                }
            } else {
                None
            };
            let path = std::path::PathBuf::from(path);
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let result = if let Some(image) = viewport {
                    crate::screenshot::save_viewport(
                        image,
                        &path,
                        width,
                        height,
                        transparent,
                        replace,
                    )
                } else {
                    scene.save(&path, width, height, transparent, replace)
                };
                let _ = tx.send(result);
            });
            return Ok(Step::Wait(Wait::Export(rx)));
        }

        ["get"] => {
            return Ok(Step::Done(crate::command_settings::get(
                c.app,
                c.library,
                c.trajectory.as_ref(),
                c.source,
                c.viewport,
                None,
            )?));
        }
        ["get", key] => {
            return Ok(Step::Done(crate::command_settings::get(
                c.app,
                c.library,
                c.trajectory.as_ref(),
                c.source,
                c.viewport,
                Some(key),
            )?));
        }
        ["set", key, text] => crate::command_settings::set(
            c.app,
            c.library,
            c.trajectory,
            c.source,
            c.viewport,
            key,
            text,
        )?,
        [key @ ("stride" | "loop"), text] => crate::command_settings::set(
            c.app,
            c.library,
            c.trajectory,
            c.source,
            c.viewport,
            key,
            text,
        )?,
        ["direction", mode] => crate::command_settings::set(
            c.app,
            c.library,
            c.trajectory,
            c.source,
            c.viewport,
            "reverse",
            match *mode {
                "forward" => "off",
                "reverse" => "on",
                _ => bail!("Use forward or reverse"),
            },
        )?,
        ["background", text] => {
            c.app
                .appearance
                .set(&Target::Background, optional_color(text)?);
            c.app.needs_clear = true;
        }
        ["entity", kind, name, text] => {
            ensure!(
                !name.is_empty() && name.len() <= 128,
                "Entity name must be 1..128 bytes"
            );
            let target = match *kind {
                "chain" => Target::Chain((*name).into()),
                "ligand" => Target::Ligand((*name).into()),
                "ion" => Target::Ion((*name).into()),
                "element" => Target::Element(name.to_ascii_uppercase()),
                _ => bail!("Use chain, ligand, ion or element"),
            };
            let mut appearance = c.app.appearance.clone();
            appearance.set(&target, optional_color(text)?);
            crate::elements::validate(&appearance.entities.elements)?;
            c.app.appearance = appearance;
            c.app.color_scheme = c
                .app
                .color_scheme
                .clone()
                .with_entity_colors(c.app.appearance.entities.clone());
            c.app.invalidate_trajectory_caches();
        }
        ["residue", "clear"] => {
            c.app.residue_colors = Default::default();
            c.app.color_scheme = c
                .app
                .color_scheme
                .clone()
                .with_residue_colors(c.app.residue_colors.clone());
            c.app.invalidate_trajectory_caches();
        }
        ["residue", selector, text] => {
            use crate::model::selection::{ResidueColorSpec, resolve_residue_colors};
            let target: ResidueColorSpec = format!("{selector}=FFFFFF").parse()?;
            let mut specs = c
                .app
                .residue_colors
                .entries()
                .iter()
                .filter(|e| {
                    !(e.chain_id == target.chain_id
                        && e.residue_number == target.residue_number
                        && e.insertion_code == target.insertion_code)
                })
                .map(|e| {
                    ResidueColorSpec::new(
                        e.chain_id.clone(),
                        e.residue_number,
                        e.insertion_code.clone(),
                        e.color,
                    )
                })
                .collect::<Result<Vec<_>>>()?;
            if let Some(rgb) = optional_color(text)? {
                specs.push(ResidueColorSpec {
                    color: rgb,
                    ..target
                });
            }
            c.app.residue_colors = resolve_residue_colors(&c.app.protein, &specs)?;
            c.app.color_scheme = c
                .app
                .color_scheme
                .clone()
                .with_residue_colors(c.app.residue_colors.clone());
            c.app.invalidate_trajectory_caches();
        }
        ["colormap", "save-default"] => c.app.color_scheme.save_map_default()?,
        ["colormap", name] => {
            let map = if *name == "native" {
                None
            } else {
                Some(crate::colours::Map::find(name).context("Unknown Matplotlib colormap")?)
            };
            c.app.set_colormap(map);
        }
        ["palette", "save"] => crate::elements::save(
            &c.app.appearance.entities.elements,
            &crate::elements::config_path(),
        )?,
        ["palette", "load", path] => {
            c.app.appearance.entities.elements = crate::elements::load(Path::new(path))?;
            c.app.color_scheme = c
                .app
                .color_scheme
                .clone()
                .with_entity_colors(c.app.appearance.entities.clone());
            c.app.invalidate_trajectory_caches();
        }
        ["palette", n] => {
            let n: usize = n.parse()?;
            ensure!(n < 7, "Palette must be 0..6");
            c.app.color_scheme = c.app.color_scheme.clone().with_chain_palette(n);
            c.app.invalidate_trajectory_caches();
        }
        [
            kind @ ("group-edit" | "group-copy"),
            source,
            name,
            live,
            expr @ ..,
        ] if !expr.is_empty() => {
            ensure!(matches!(*live, "fixed" | "live"), "Use fixed or live");
            let reader = c
                .trajectory
                .as_mut()
                .context("Selection reader unavailable")?;
            let source = source.strip_prefix("Custom: ").unwrap_or(source);
            let source = reader
                .topology
                .catalog
                .iter()
                .find(|g| g.label == source || g.label == format!("Custom: {source}"))
                .filter(|g| g.custom)
                .map(|_| source.to_owned());
            reader.select_group(
                expr.join(" "),
                if *kind == "group-copy" {
                    "duplicate"
                } else {
                    "edit"
                }
                .into(),
                Some((*name).into()),
                Some(*live == "live"),
                source,
            )?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["group-toggle", name] => {
            let reader = c
                .trajectory
                .as_mut()
                .context("Selection reader unavailable")?;
            let group = reader
                .topology
                .catalog
                .iter()
                .find(|g| g.label == *name || g.label == format!("Custom: {name}"))
                .context("Unknown group")?
                .clone();
            reader.select(
                group.expression,
                "toggle".into(),
                group.custom.then(|| group.label[8..].into()),
                Some(group.recompute),
            )?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["configure", text] => {
            let updates: serde_json::Value =
                serde_json::from_str(text).context("Use a JSON object")?;
            c.trajectory
                .as_mut()
                .context("No reader")?
                .configure(updates)?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["align", text] => {
            let r = c.trajectory.as_mut().context("No reader")?;
            let yes = on(text)?;
            ensure!(!yes || r.has_alignment, "Configure a fit selection first");
            r.aligned = yes;
            r.seek(r.frame);
            return Ok(Step::Wait(Wait::Reader));
        }
        ["analysis", kind, args @ ..] if args.len() <= 1 => {
            ensure!(
                matches!(*kind, "off" | "interface" | "interactions"),
                "Use interface, interactions or off"
            );
            if let Some(chain) = args.first() {
                c.app.current_chain = c
                    .app
                    .protein
                    .chains
                    .iter()
                    .position(|c| c.id == *chain)
                    .context("Unknown chain")?;
            }
            if *kind == "off" {
                c.app.dismiss_interface();
            } else {
                ensure!(
                    c.app.analysis_error.is_none(),
                    "{}",
                    c.app.analysis_error.as_deref().unwrap_or("")
                );
                if c.app.show_interface {
                    c.app.show_interactions = *kind == "interactions";
                } else if !c.app.interface_requested {
                    c.app.request_interface(*kind == "interactions");
                }
                return Ok(Step::Wait(Wait::Analysis));
            }
        }
        ["center"] => {
            c.app.follow_center = true;
            c.app.update_geometry_center();
        }
        ["spin", axis, mode] => {
            let axis = match *axis {
                "x" => crate::render::camera::RotationAxis::X,
                "y" => crate::render::camera::RotationAxis::Y,
                "z" => crate::render::camera::RotationAxis::Z,
                _ => bail!("Use x, y or z"),
            };
            match *mode {
                "on" | "forward" => {
                    c.app.camera.set_auto_rotate(axis, true);
                }
                "off" => c.app.camera.set_auto_rotate(axis, false),
                "reverse" => {
                    c.app.camera.set_auto_rotate(axis, true);
                    c.app.camera.reverse_auto_rotate(axis);
                }
                _ => bail!("Use on, off, forward or reverse"),
            }
        }
        ["material", "assign", name, preset_name] => {
            let mut state = c.app.layers.clone();
            let material = if *preset_name == "inherit" {
                None
            } else {
                Some(preset(c.library, preset_name)?)
            };
            let group = c
                .trajectory
                .as_ref()
                .context("Selection reader unavailable")?
                .topology
                .catalog
                .iter()
                .find(|g| g.label == *name || g.label == format!("Custom: {name}"))
                .context("Unknown group; use layer material for representation layers")?;
            let custom = group.label.strip_prefix("Custom: ").map(str::to_owned);
            let exists = state.items.iter().position(|l| {
                l.material_only && l.expression == group.expression && l.selection_group == custom
            });
            match (exists, material) {
                (Some(i), Some(m)) => {
                    state.items[i].material = m;
                    state.items[i].visible = true;
                }
                (Some(i), None) => {
                    state.items.remove(i);
                }
                (None, Some(material)) => {
                    ensure!(state.items.len() < 16, "At most 16 layers and assignments");
                    state.items.push(crate::layers::Layer {
                        id: state.next_id(),
                        name: format!("Material: {}", group.label),
                        expression: group.expression.clone(),
                        style: crate::layers::Style::Cartoon,
                        additional_representations: Vec::new(),
                        material,
                        inherit_material: false,
                        colour_scheme: None,
                        colour: None,
                        element_colours: false,
                        visible: true,
                        material_only: true,
                        selection_group: custom,
                        radius_scale: 1.0,
                        bond_scale: None,
                    });
                }
                (None, None) => {}
            }
            c.selections
                .apply_material_layers(state, c.trajectory, c.app)?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["material", "list"] => return Ok(Step::Done(json!(c.library.choices()))),
        ["material", "save", path] => c.library.save(Path::new(path))?,
        ["material", "load", path] => {
            let next = crate::materials::Library::load(Path::new(path))?;
            c.app.render_options.materials = next.active;
            c.app.render_options.helix_width = next.helix_width;
            c.app.render_options.sheet_width = next.sheet_width;
            c.app.render_options.surface_spacing = next.surface_spacing;
            c.app.render_options.ion_radius_scale = next.ion_radius_scale;
            c.app.render_options.ligand_radius_scale = next.ligand_radius_scale;
            c.app.render_options.bond_scale = next.bond_scale;
            c.app.render_options.tube_radius_scale = next.tube_radius_scale;
            c.app.render_options.silhouette = next.silhouette;
            c.app.render_options.flat_colours = next.flat_colours;
            c.app.render_options.brightness = next.brightness;
            c.app.render_options.axes = next.axes;
            *c.library = next;
            c.app.invalidate_trajectory_caches();
        }
        ["material", "create", name] => c.library.copy(name, Material::MATTE)?,
        ["material", "copy", old, new] => {
            let m = preset(c.library, old)?;
            c.library.copy(new, m)?;
        }
        ["material", "rename", old, new] => {
            let m = *c
                .library
                .custom
                .get(*old)
                .context("Only custom materials can be renamed")?;
            c.library.copy(new, m)?;
            c.library.custom.remove(*old);
            for label in &mut c.library.selected {
                if label == old {
                    *label = (*new).into();
                }
            }
        }
        ["material", "set", target, field, value] => {
            if let Some(i) = ["protein", "ligands", "ions", "surface"]
                .iter()
                .position(|s| s == target)
            {
                let mut m = c.app.render_options.materials.get(i);
                parameter(&mut m, field, value)?;
                c.app.render_options.materials.set(i, m);
                c.library.active.set(i, m);
            } else {
                let mut m = preset(c.library, target)?;
                parameter(&mut m, field, value)?;
                c.library.update(target, m)?;
                c.app.render_options.materials = c.library.active;
            }
            c.app.invalidate_trajectory_caches();
        }
        ["material", "apply", target, name] => {
            let i = ["protein", "ligands", "ions", "surface"]
                .iter()
                .position(|s| s == target)
                .context("Use protein, ligands, ions or surface")?;
            let m = preset(c.library, name)?;
            c.app.render_options.materials.set(i, m);
            c.library.active.set(i, m);
            c.library.selected[i] = (*name).into();
            c.app.invalidate_trajectory_caches();
        }
        ["layer", "copy", name, new] => {
            let mut state = c.app.layers.clone();
            ensure!(
                state.items.len() < 16 && !state.items.iter().any(|l| l.name == *new),
                "Layer limit or duplicate name"
            );
            let mut l = state
                .items
                .iter()
                .find(|l| l.name == *name)
                .context("Unknown layer")?
                .clone();
            l.id = state.next_id();
            l.name = (*new).into();
            state.items.push(l);
            c.selections
                .apply_material_layers(state, c.trajectory, c.app)?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["layer", "set", name, field, text, rest @ ..] if rest.len() <= 1 => {
            let mut state = c.app.layers.clone();
            if *field == "name" {
                ensure!(
                    !text.is_empty()
                        && text.len() <= 128
                        && !state
                            .items
                            .iter()
                            .any(|l| l.name == *text && l.name != *name),
                    "Invalid or duplicate layer name"
                );
            }
            let l = state
                .items
                .iter_mut()
                .find(|l| l.name == *name)
                .context("Unknown layer")?;
            let index = rest
                .first()
                .map(|v| v.parse::<usize>())
                .transpose()?
                .unwrap_or(0);
            ensure!(
                index < 1 + l.additional_representations.len(),
                "Representation index out of range (zero-based)"
            );
            let mut r = l.representation(index);
            match *field {
                "name" => l.name = (*text).into(),
                "expression" => {
                    ensure!(
                        !text.trim().is_empty() && text.len() <= 65536,
                        "Invalid expression"
                    );
                    l.expression = (*text).into();
                }
                "style" => r.style = style(text)?,
                "add-style" => l.add_representation(style(text)?),
                "remove-style" => {
                    ensure!(
                        l.remove_representation(style(text)?),
                        "Cannot remove the last representation"
                    );
                }
                "color" => {
                    r.colour = optional_color(text)?;
                    r.colour_scheme = None;
                    r.element_colours = false;
                }
                "scheme" => {
                    r.colour_scheme = if *text == "inherit" {
                        None
                    } else {
                        Some(scheme(text)?)
                    };
                    r.colour = None;
                    r.element_colours = false;
                }
                "elements" => {
                    r.element_colours = on(text)?;
                    r.colour = None;
                    r.colour_scheme = None;
                }
                "material" => {
                    r.inherit_material = *text == "inherit";
                    if !r.inherit_material {
                        r.material = preset(c.library, text)?;
                    }
                }
                "opacity" => {
                    r.material.opacity = number(text)?;
                    r.inherit_material = false;
                }
                "radius" => r.radius_scale = number(text)?,
                "bond" => {
                    r.bond_scale = if *text == "inherit" {
                        None
                    } else {
                        Some(number(text)?)
                    }
                }
                f if f.starts_with("material.") => {
                    parameter(&mut r.material, &f[9..], text)?;
                    r.inherit_material = false;
                }
                _ => bail!("Unknown layer field"),
            }
            if !matches!(*field, "name" | "expression" | "add-style" | "remove-style") {
                l.set_representation(index, r);
            }
            l.validate_geometry()?;
            c.selections
                .apply_material_layers(state, c.trajectory, c.app)?;
            return Ok(Step::Wait(Wait::Reader));
        }
        ["quit"] => c.app.should_quit = true,
        _ => bail!("Invalid arguments; use help {}", w[0]),
    }
    Ok(Step::Done(json!("OK")))
}

fn export_style(value: &str) -> Result<crate::exports::Style> {
    match value {
        "viewport" => Ok(crate::exports::Style::Viewport),
        "pixels" => Ok(crate::exports::Style::Pixels),
        _ => bail!("Use viewport or pixels"),
    }
}
fn quality_value(value: &str) -> Result<crate::render::quality::Quality> {
    match value {
        "low" => Ok(crate::render::quality::Quality::Low),
        "medium" => Ok(crate::render::quality::Quality::Medium),
        "high" => Ok(crate::render::quality::Quality::High),
        _ => bail!("Use low, medium or high"),
    }
}

pub fn read_only(words: &[String]) -> bool {
    let w = words.iter().map(String::as_str).collect::<Vec<_>>();
    matches!(
        w.as_slice(),
        ["property", "values", ..]
            | ["get", ..]
            | ["info", ..]
            | ["entity", "get", ..]
            | ["material", "list"]
            | ["keys", "list"]
            | ["record", "status"]
    )
}
pub fn validate(words: &[String]) -> Result<()> {
    let w = words.iter().map(String::as_str).collect::<Vec<_>>();
    let valid = matches!(w.as_slice(), ["show" | "hide", _, ..])
        || matches!(
            w.as_slice(),
            [
                "pbc" | "fit-selection" | "image-reference" | "load-stride" | "water-cache" | "fps",
                _
            ] | ["contacts", "off"]
                | ["contacts", _, _, _]
                | ["ions", _]
                | ["ions", _, _]
                | ["info"]
                | ["info", _, _]
                | ["property", "values"]
                | ["property", "values", _, _]
                | ["property", "sasa"]
                | ["property", "sasa", _, _]
                | ["property", "rmsf", _, _, _]
                | ["property", "rmsf", _, _, _, _]
                | ["property", "rmsf", _, _, _, _, _]
                | ["get"]
                | ["get", _]
                | ["set", _, _]
                | ["background", _]
                | ["entity", _, _, _]
                | ["residue", "clear"]
                | ["residue", _, _]
                | ["colormap", _]
                | ["palette", _]
                | ["palette", "load", _]
                | ["configure", _]
                | ["analysis", _]
                | ["analysis", _, _]
                | ["center"]
                | ["direction", _]
                | ["loop", _]
                | ["stride", _]
                | ["align", _]
                | ["quit"]
                | ["spin", _, _]
                | ["group-edit" | "group-copy", _, _, _, _, ..]
                | ["group-toggle", _]
                | ["material", "list"]
                | ["material", "create", _]
                | ["material", "copy" | "rename", _, _]
                | ["material", "load" | "save", _]
                | ["material", "set", _, _, _]
                | ["material", "apply" | "assign", _, _]
                | ["layer", "copy", _, _]
                | ["layer", "set", _, _, _]
                | ["layer", "set", _, _, _, _]
                | ["open" | "fetch" | "append", _, ..]
                | ["reopen" | "apply", _]
                | ["save", _, _, ..]
                | ["save-copy", _, _]
                | ["backup", _]
                | ["backup", _, _]
                | ["settings", _]
                | ["settings", _, _]
                | ["keys", "save", _, "overwrite"]
                | ["keys", "list" | "reset"]
                | ["keys", "bind", _, _]
                | ["keys", "load" | "save", _]
                | ["coordinates", _]
                | ["coordinates", _, _]
                | ["coordinates", _, _, _, _, _]
                | ["record", "start" | "stop" | "discard" | "status"]
                | ["record", "start" | "quality", _]
                | ["record", "save", _]
                | ["record", "save", _, _]
                | ["movie", _, _, _, _]
                | ["movie", _, _, _, _, _]
                | ["movie", _, _, _, _, _, _]
                | ["export", _, _, ..]
                | ["cancel", _]
        );
    ensure!(
        valid,
        "Invalid arguments; use help {}",
        words.first().map_or("", String::as_str)
    );
    Ok(())
}
