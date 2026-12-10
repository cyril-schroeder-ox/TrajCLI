//! Local, bounded command completion; never executes a query or reads directories.
use crate::{app::App, materials::Library, trajectory::Trajectory};

const STYLES: &[&str] = &[
    "backbone",
    "tube",
    "cartoon",
    "newcartoon",
    "wireframe",
    "surface",
];
const LAYER_STYLES: &[&str] = &[
    "backbone",
    "tube",
    "cartoon",
    "newcartoon",
    "wireframe",
    "sticks",
    "surface",
    "spheres",
    "sidechains",
    "plain",
    "filled",
    "slab",
    "tube-slab",
    "tube-ellipsoid",
    "tube-muffler",
    "ladder",
    "stubs",
    "glycan-symbols",
    "sugar-rings",
    "lipid-cartoon",
];

fn token(input: &str) -> (Vec<String>, usize, String) {
    let mut words = Vec::new();
    let mut value = String::new();
    let mut quote = None;
    let mut escaped = false;
    let mut start = 0;
    for (i, c) in input.char_indices() {
        if escaped {
            value.push(c);
            escaped = false;
            continue;
        }
        if c == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                value.push(c);
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        } else if c.is_whitespace() {
            if i > start {
                words.push(std::mem::take(&mut value));
            }
            start = i + c.len_utf8();
        } else {
            value.push(c);
        }
    }
    (words, start, value)
}
pub fn suffix(input: &str, caret: usize) -> String {
    let (_, start, _) = token(&input[..caret]);
    let mut quote = None;
    let mut escaped = false;
    for (i, c) in input[start..].char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        } else if c.is_whitespace() {
            return input[start + i..].to_owned();
        }
    }
    String::new()
}
fn encoded(value: &str, raw: &str) -> String {
    if raw.starts_with('\'') && !value.contains('\'') {
        return format!("'{value}'");
    }
    if raw.starts_with('"') {
        return format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""));
    }
    let mut text = String::new();
    for c in value.chars() {
        if c.is_whitespace() || matches!(c, '\\' | '\'' | '"') {
            text.push('\\');
        }
        text.push(c);
    }
    text
}
pub fn candidates(
    input: &str,
    app: &App,
    library: &Library,
    reader: Option<&Trajectory>,
) -> Vec<String> {
    let (words, start, prefix) = token(input);
    let w = words.iter().map(String::as_str).collect::<Vec<_>>();
    let dynamic = match w.as_slice() {
        ["keys", "bind"] => Some(
            crate::keybindings::KeyBindings::action_names()
                .into_iter()
                .map(str::to_owned)
                .collect(),
        ),
        ["entity", "chain"] => Some(
            app.protein
                .chains
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>(),
        ),
        ["entity", "ligand"] => Some(app.protein.ligands.iter().map(|l| l.name.clone()).collect()),
        ["show" | "hide" | "group-edit" | "group-copy" | "group-toggle"]
        | ["material", "assign"] => Some(
            reader
                .map(|r| {
                    r.topology
                        .catalog
                        .iter()
                        .map(|g| {
                            g.label
                                .strip_prefix("Custom: ")
                                .unwrap_or(&g.label)
                                .to_owned()
                        })
                        .collect()
                })
                .unwrap_or_default(),
        ),
        ["background"] => Some(
            crate::colours::NAMED
                .iter()
                .map(|n| n.name.to_owned())
                .chain(["default".into()])
                .collect(),
        ),
        _ => None,
    };
    if let Some(mut options) = dynamic {
        if matches!(w.as_slice(), ["show" | "hide"]) {
            options.push("all".into());
            options.extend(crate::completion::candidates(
                &prefix,
                &reader
                    .map(|r| r.topology.completion_values.clone())
                    .unwrap_or_default(),
            ));
        }
        let mut result = options
            .into_iter()
            .filter(|v| v.starts_with(&prefix))
            .map(|v| format!("{}{}", &input[..start], encoded(&v, &input[start..])))
            .collect::<Vec<_>>();
        result.sort();
        result.dedup();
        return result;
    }
    let presets = library
        .choices()
        .into_iter()
        .map(|(n, _)| n)
        .collect::<Vec<_>>();
    let layers = app
        .layers
        .items
        .iter()
        .map(|l| l.name.clone())
        .collect::<Vec<_>>();
    choices(
        input,
        &presets,
        &layers,
        reader.map(|r| &r.topology.completion_values),
    )
}
fn choices(
    input: &str,
    presets: &[String],
    layers: &[String],
    values: Option<&crate::completion::Values>,
) -> Vec<String> {
    if input.trim().is_empty() {
        return Vec::new();
    }
    let (words, start, prefix) = token(input);
    let w = words.iter().map(String::as_str).collect::<Vec<_>>();
    let expression = match w.as_slice() {
        ["show" | "hide" | "select" | "add" | "remove", ..] => Some(1),
        ["group" | "group-live", _, ..] => Some(2),
        ["layer", "add", _, _, ..] => Some(4),
        _ => None,
    };
    if let Some(skip) = expression {
        // Recover the raw expression prefix, including unfinished outer quotes.
        let mut at = 0;
        let mut quote = None;
        let mut escaped = false;
        let mut count = 0;
        let mut in_word = false;
        for (i, c) in input.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if c == '\\' && quote != Some('\'') {
                escaped = true;
                in_word = true;
                continue;
            }
            if let Some(q) = quote {
                if c == q {
                    quote = None;
                }
                continue;
            }
            if c == '\'' || c == '"' {
                quote = Some(c);
                in_word = true;
            } else if c.is_whitespace() {
                if in_word {
                    count += 1;
                    in_word = false;
                }
                if count == skip {
                    at = i + c.len_utf8();
                    break;
                }
            } else {
                in_word = true;
            }
        }
        let expr = &input[at..];
        let expr = expr.strip_prefix(['\'', '"']).unwrap_or(expr);
        let empty = crate::completion::Values::new();
        let candidates = crate::completion::candidates(expr, values.unwrap_or(&empty));
        let tail = expr
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_whitespace() || "()".contains(*c))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let base = &input[..input.len() - (expr.len() - tail)];
        return candidates
            .into_iter()
            .map(|v| format!("{base}{v}"))
            .collect();
    }
    let fixed: &[&str] = match w.as_slice() {
        [] => &[],
        ["help"] => &[],
        ["ask"] => &["confirm", "apply", "cancel", "retry", "mode"],
        ["ask", "mode"] => &["on", "off"],
        ["ask", "confirm"] => &["on", "off"],
        ["get" | "set"] => crate::command_settings::KEYS,
        ["set", key] => crate::command_settings::values(key),
        ["pbc"] => &["none", "whole", "continuous"],
        ["water-cache"] => &["on", "off"],
        ["property"] => &["sasa", "rmsf", "values"],
        ["entity"] => &["chain", "ligand", "ion", "element"],
        ["direction"] => &["forward", "reverse"],
        ["loop" | "align"] => &["on", "off"],
        ["analysis"] => &["interface", "interactions", "off"],
        ["settings"] => &["save", "mouse", "wildcards", "keyboard", "downloads"],
        ["settings", "mouse" | "wildcards"] => &["on", "off"],
        ["settings", "keyboard"] => &["english", "swiss"],
        ["backup"] => &["now", "load", "reopen", "auto", "interval"],
        ["backup", "auto"] => &["on", "off"],
        ["cancel"] => &["coordinates", "input", "recording", "all"],
        ["keys"] => &["list", "bind", "load", "save", "reset"],
        ["record"] => &["start", "stop", "save", "discard", "status", "quality"],
        ["record", "start"] => &["viewport", "pixels"],
        ["record", "quality"] => &["low", "medium", "high"],
        ["movie", _] => &["x", "y", "z"],
        ["movie", _, _, _, _] => &["viewport", "pixels"],
        ["group-edit" | "group-copy", _, _] => &["fixed", "live"],
        ["material", "apply"] | ["material", "set"] => &["protein", "ligands", "ions", "surface"],
        ["material", "set", _] => &[
            "ambient",
            "diffuse",
            "specular",
            "shininess",
            "opacity",
            "glow",
        ],
        ["layer", "set", _] => &[
            "name",
            "expression",
            "style",
            "add-style",
            "remove-style",
            "color",
            "scheme",
            "elements",
            "material",
            "opacity",
            "radius",
            "bond",
            "material.ambient",
            "material.diffuse",
            "material.specular",
            "material.shininess",
            "material.glow",
        ],
        ["layer", "set", _, "style" | "add-style" | "remove-style"] => LAYER_STYLES,
        ["layer", "set", _, "elements"] => &["on", "off"],
        ["spin", _] => &["on", "off", "forward", "reverse"],
        ["projection"] => &["orthographic", "perspective"],
        ["style"] => STYLES,
        ["render"] => &[
            "ascii",
            "braille",
            "fine-dots",
            "octant",
            "quadrant",
            "halfblock",
            "pixels",
        ],
        ["color" | "colour"] => &[
            "structure",
            "element",
            "chain",
            "bfactor",
            "rainbow",
            "plddt",
            "hydrophobicity",
            "restype",
            "charge",
            "potential",
            "nucleotide",
            "sasa",
            "rmsf",
        ],
        ["base" | "spin" | "box" | "text" | "ligands"] => &["on", "off"],
        ["rotate"] => &["x", "y", "z"],
        ["layer"] => &[
            "add", "color", "material", "show", "hide", "delete", "copy", "set",
        ],
        ["layer", "add", _] => LAYER_STYLES,
        _ => &[],
    };
    let names;
    let options: Vec<&str> = match w.as_slice() {
        [] => crate::commands::HELP.iter().map(|(n, _)| *n).collect(),
        ["help"] => {
            let mut v = crate::commands::HELP
                .iter()
                .map(|(n, _)| *n)
                .collect::<Vec<_>>();
            v.push("all");
            v
        }
        ["material"] => {
            let mut choices = presets.iter().map(String::as_str).collect::<Vec<_>>();
            choices.extend([
                "list", "save", "load", "create", "copy", "rename", "set", "apply", "assign",
            ]);
            choices
        }
        ["layer", "material", _]
        | ["layer", "set", _, "material"]
        | ["material", "apply" | "assign", _]
        | ["material", "copy"] => presets.iter().map(String::as_str).collect(),
        [
            "layer",
            "color" | "material" | "show" | "hide" | "delete" | "set" | "copy",
        ] => layers.iter().map(String::as_str).collect(),
        _ => {
            names = fixed.to_vec();
            names
        }
    };
    let mut result = options
        .into_iter()
        .filter(|n| n.starts_with(&prefix))
        .map(|n| format!("{}{}", &input[..start], encoded(n, &input[start..])))
        .collect::<Vec<_>>();
    result.sort();
    result.dedup();
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_arguments_and_dynamic_names() {
        let p = vec!["Matte".into(), "Translucent matte".into()];
        let l = vec!["active site".into()];
        for (input, expected) in [
            ("proje", "projection"),
            ("projection o", "projection orthographic"),
            ("projection p", "projection perspective"),
            ("color nuc", "color nucleotide"),
            ("layer add site tube-e", "layer add site tube-ellipsoid"),
            ("material Tr", "material Translucent\\ matte"),
            ("material 'Tr", "material 'Translucent matte'"),
            ("layer hide act", "layer hide active\\ site"),
            ("help proje", "help projection"),
        ] {
            assert_eq!(choices(input, &p, &l, None), [expected], "{input}");
        }
        assert_eq!(choices("projection ", &p, &l, None).len(), 2);
        assert!(choices("rotate y 3", &p, &l, None).is_empty());
        let mut values = crate::completion::Values::new();
        values.insert("chainID".into(), vec!["B".into()]);
        assert_eq!(
            choices("select chainID B", &p, &l, Some(&values)),
            ["select chainID B"]
        );
        assert!(choices("select pro", &p, &l, None).contains(&"select protein".into()));
        assert!(
            choices("select 'chainID B", &p, &l, Some(&values))
                .contains(&"select 'chainID B".into())
        );
    }
}
