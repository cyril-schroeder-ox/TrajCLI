//! Bounded local language worker; model text only reaches the validated dispatcher.
use crate::{commands, commands::ContextData};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

// Session operations only. File access, preferences, source changes and recursion
// remain explicit commands entered by the user, outside model-generated plans.
const ALLOWED: &[&str] = &[
    "show",
    "hide",
    "state",
    "undo",
    "redo",
    "history",
    "select",
    "add",
    "remove",
    "group",
    "group-live",
    "group-edit",
    "group-copy",
    "group-toggle",
    "style",
    "color",
    "render",
    "layer",
    "base",
    "rotate",
    "pan",
    "zoom",
    "fit",
    "reset",
    "projection",
    "spin",
    "box",
    "text",
    "ligands",
    "play",
    "pause",
    "frame",
    "speed",
    "set",
    "get",
    "background",
    "entity",
    "residue",
    "analysis",
    "center",
    "direction",
    "loop",
    "stride",
    "align",
    "property",
    "pbc",
    "fit-selection",
    "image-reference",
    "contacts",
    "ions",
    "load-stride",
    "water-cache",
    "fps",
];

pub fn allowed(words: &[String]) -> bool {
    words.first().is_some_and(|s| ALLOWED.contains(&s.as_str()))
        || matches!(words, [name, _] if name == "material")
        || matches!(words, [name, action, target, _] if name == "material" && action == "apply" && ["protein","ligands","ions","surface"].contains(&target.as_str()))
        || matches!(words, [name, value] if name == "colormap" && value != "save-default")
        || matches!(words, [name, value] if name == "palette" && value.parse::<u8>().is_ok())
}

pub fn request(prompt: &str, c: &ContextData<'_>) -> Value {
    let reader = c.trajectory.as_ref();
    let app = &c.app;
    let mut values = reader
        .map(|r| r.topology.completion_values.clone())
        .unwrap_or_default();
    for entries in values.values_mut() {
        entries.truncate(128);
    }
    json!({
        "prompt": prompt,
        "command_reference": commands::HELP.iter()
            .filter(|(name, _)| ALLOWED.contains(name))
            .map(|(_, syntax)| *syntax)
            .chain(["material PRESET", "material apply protein|ligands|ions|surface PRESET", "colormap NAME|native", "palette INDEX (0..6)"])
            .collect::<Vec<_>>(),
        "setting_keys": crate::command_settings::KEYS,
        "scene": {
            "groups": reader.map(|r| r.topology.catalog.iter().take(128).map(|g| {
                let mut value = json!({"label":g.label,"count":g.count,"loaded":g.selected,"visible":g.visible});
                if g.expression.len() <= 120 { value["expression"] = json!(g.expression); }
                value
            }).collect::<Vec<_>>()),
            "groups_truncated": reader.is_some_and(|r| r.topology.catalog.len() > 128),
            "selection_values": values,
            "chains": app.protein.chains.iter().map(|ch| &ch.id).collect::<Vec<_>>(),
            "layers": app.layers.items.iter().map(|l| &l.name).collect::<Vec<_>>(),
            "materials": c.library.choices().into_iter().map(|(n, _)| n).collect::<Vec<_>>(),
            "atoms": app.protein.atom_count(),
            "loaded_atoms": reader.map(|r| r.topology.loaded_atoms),
            "frame": reader.map(|r| r.frame),
            "frames": reader.map_or(1, |r| r.topology.frames),
            "playback": reader.map(|r| json!({"speed":r.speed,"playing":r.playing,"stride":r.stride})),
            "style": app.viz_mode.name(), "color": app.color_scheme.scheme_type.name(),
            "computed_properties": app.color_scheme.calculated().map(|p| json!({"kind":p.kind,"label":p.label})).collect::<Vec<_>>(),
        }
    })
}

pub struct Job {
    child: Child,
    output: Receiver<Result<Value>>,
    started: Instant,
}
impl Job {
    pub fn start(python: &str, request: Value) -> Result<Self> {
        // Local drawing can use an SSH shim as its trajectory interpreter.
        let python = std::env::var("TRAJCLI_LANGUAGE_PYTHON").unwrap_or_else(|_| python.into());
        let input = serde_json::to_vec(&request)?;
        ensure!(
            input.len() <= 262144,
            "Language context exceeds 256 KiB; use explicit commands"
        );
        let mut child = Command::new(&python)
            .args(["-u", "-c", include_str!("natural_language.py")])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .context("Start language worker with the configured Python interpreter")?;
        let mut stdin = child.stdin.take().context("Language worker input")?;
        std::thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
        let stdout = child.stdout.take().context("Language worker output")?;
        let (tx, output) = mpsc::channel();
        std::thread::spawn(move || {
            let result = (|| {
                let mut data = Vec::new();
                stdout.take(65537).read_to_end(&mut data)?;
                ensure!(data.len() <= 65536, "Oversized language worker response");
                serde_json::from_slice(&data).context("Invalid language worker response")
            })();
            let _ = tx.send(result);
        });
        Ok(Self {
            child,
            output,
            started: Instant::now(),
        })
    }
    pub fn poll(&mut self) -> Option<Result<Value>> {
        if self.started.elapsed() > Duration::from_secs(150) {
            return Some(Err(anyhow::anyhow!(
                "Local model timed out; try a shorter request or a smaller model"
            )));
        }
        match self.output.try_recv() {
            Ok(result) => Some(result.and_then(|v| {
                ensure!(
                    v["ok"] == true,
                    "{}",
                    v["error"].as_str().unwrap_or("Language translation failed")
                );
                Ok(v)
            })),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err(anyhow::anyhow!("Language worker stopped")))
            }
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn lines(plan: &Value) -> Result<Vec<String>> {
    let commands = plan["commands"]
        .as_array()
        .context("Model commands must be an array")?;
    ensure!(
        commands.len() <= 12,
        "At most 12 commands per language request"
    );
    let clarification = plan["clarification"]
        .as_str()
        .context("Missing model clarification field")?;
    ensure!(
        commands.is_empty() != clarification.trim().is_empty(),
        "Expected commands OR clarification"
    );
    if !clarification.is_empty() {
        bail!("{clarification}");
    }
    commands
        .iter()
        .map(|v| Ok(v.as_str().context("Model command must be text")?.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_cannot_access_files_or_reenter_translator() {
        for line in [
            "source a",
            "ask hello",
            "quit",
            "save a",
            "material load a",
            "colormap save-default",
            "palette save",
            "settings save",
            "fetch 1xtg",
            "open a",
            "coordinates a.pdb",
        ] {
            assert!(
                !allowed(
                    &line
                        .split_whitespace()
                        .map(str::to_owned)
                        .collect::<Vec<_>>()
                ),
                "{line}"
            );
        }
        assert!(allowed(&["ions".into(), "5".into(), "chainID B".into()]));
        assert!(lines(&json!({"commands":["pause"],"clarification":"which frame?"})).is_err());
        assert!(lines(&json!({"commands":[],"clarification":""})).is_err());
    }
}
