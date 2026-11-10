//! Source-coordinate exports run independently of playback, with fixed membership.
use crate::{app::App, trajectory::Trajectory, visualization_state::Source};
use anyhow::{Context, Result, ensure};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    widgets::{Block, Borders, Clear, Paragraph},
};
use serde_json::{Value, json};
use std::{
    io::Read,
    path::PathBuf,
    process::{Child, Command, Stdio},
};

pub struct Job {
    child: Child,
    workspace: tempfile::TempDir,
    input: Option<std::thread::JoinHandle<()>>,
    diagnostics: crate::worker_diagnostics::Diagnostics,
    revision: u64,
    pub progress: String,
}
impl Job {
    pub fn start(python: &str, mut request: Value) -> Result<Self> {
        let destination = PathBuf::from(request["path"].as_str().context("Export path")?);
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(std::path::Path::new("."));
        std::fs::create_dir_all(parent)?;
        let workspace = tempfile::Builder::new()
            .prefix(".proteinview-export-")
            .tempdir_in(parent)?;
        request["temporary_directory"] = json!(workspace.path());
        request["cancel"] = json!(workspace.path().join("cancel"));
        // Staged data stays beside the destination, for atomic publication.
        let inputs = serde_json::to_string(include_str!("../scripts/proteinview_inputs.py"))?;
        let code = format!(
            "import sys,types\nm=types.ModuleType('proteinview_inputs')\nexec({inputs},m.__dict__)\nsys.modules['proteinview_inputs']=m\n{}",
            include_str!("coordinate_export.py")
        );
        let mut child = Command::new(python)
            .args(["-u", "-c", &code])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Start coordinate exporter")?;
        let mut input = child.stdin.take().context("Export input")?;
        let input = std::thread::spawn(move || {
            let _ = serde_json::to_writer(&mut input, &request);
        });
        let diagnostics = crate::worker_diagnostics::Diagnostics::capture(
            child.stderr.take().context("Export progress")?,
        );
        Ok(Self {
            child,
            workspace,
            input: Some(input),
            diagnostics,
            revision: 0,
            progress: "Opening source coordinates…".into(),
        })
    }
    pub fn cancel(&self) {
        let _ = std::fs::write(self.workspace.path().join("cancel"), b"cancel");
    }
    pub fn poll(&mut self) -> Option<Result<Value>> {
        if let Some(progress) = self.diagnostics.message_since(&mut self.revision) {
            self.progress = progress;
        }
        match self.child.try_wait() {
            Ok(None) => None,
            Err(error) => Some(Err(error.into())),
            Ok(Some(status)) => Some((|| {
                let mut output = String::new();
                self.child
                    .stdout
                    .take()
                    .context("Export response")?
                    .take(16385)
                    .read_to_string(&mut output)?;
                ensure!(output.len() <= 16384, "Oversized export response");
                let result: Value =
                    serde_json::from_str(&output).context("Invalid export response")?;
                ensure!(
                    status.success() && result["ok"] == true,
                    "{}",
                    result["error"]
                        .as_str()
                        .unwrap_or("Coordinate export failed")
                );
                Ok(result["result"].clone())
            })()),
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel();
        for _ in 0..20 {
            if self.child.try_wait().ok().flatten().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(input) = self.input.take() {
            let _ = input.join();
        }
    }
}

pub fn request(source: &Source, reader: Option<&Trajectory>, frame: usize) -> Value {
    json!({"topology":source.topology, "trajectories":source.trajectory.iter().chain(&source.additional_trajectories).collect::<Vec<_>>(),
           "frame":frame, "trajectory_steps":reader.map(|r| r.topology.trajectories.iter().map(|p| p.load_stride).collect::<Vec<_>>())})
}

/// Group membership, not screen/frustum/occlusion or representation sampling.
fn displayed_indices(app: &App, reader: &Trajectory) -> Result<Vec<usize>> {
    reader.validate_export_model(&app.protein)?;
    let mut visible = vec![false; reader.mapping.len()];
    let polymer_atoms: usize = app
        .protein
        .chains
        .iter()
        .flat_map(|c| &c.residues)
        .map(|r| r.atoms.len())
        .sum();
    if app.layers.base_visible {
        visible[..polymer_atoms].fill(true);
        if app.show_ligands {
            visible[polymer_atoms..].fill(true);
        }
    }
    for layer in &app.layers.items {
        if layer.visible
            && !layer.material_only
            && layer
                .representations()
                .any(|r| r.inherit_material || r.material.opacity > 0.0)
            && let Some(mask) = app.layers.masks.iter().find(|m| m.id == layer.id)
        {
            for &i in &mask.indices {
                if let Some(v) = visible.get_mut(i) {
                    *v = true;
                }
            }
        }
    }
    let mut indices: Vec<_> = visible
        .iter()
        .zip(&reader.mapping)
        .filter_map(|(&v, &wire)| v.then_some(reader.topology.atoms[wire].index))
        .collect();
    if app.layers.base_visible && app.show_ligands {
        indices.extend(&reader.nearby_indices);
    }
    indices.sort_unstable();
    indices.dedup();
    Ok(indices)
}

pub struct Menu {
    pub open: bool,
    fields: [String; 5],
    cursors: [crate::text_input::Cursor; 5],
    row: usize,
    displayed: bool,
    pub notice: String,
    pub job: Option<Job>,
    directory: Option<PathBuf>,
}
impl Menu {
    pub fn new(directory: Option<PathBuf>) -> Self {
        Self {
            open: false,
            fields: Default::default(),
            cursors: Default::default(),
            row: 0,
            displayed: true,
            notice: String::new(),
            job: None,
            directory,
        }
    }
    pub fn show(&mut self, frame: usize) {
        self.open = true;
        self.row = 0;
        self.fields[2] = (frame + 1).to_string();
        self.fields[3] = (frame + 1).to_string();
        self.fields[4] = "1".into();
        self.cursors = Default::default();
        if self.job.is_none() {
            self.notice.clear();
        }
    }
    pub fn poll(&mut self) -> bool {
        let Some(job) = &mut self.job else {
            return false;
        };
        if let Some(result) = job.poll() {
            self.notice = match result {
                Ok(v) => format!(
                    "Saved {} atoms / {} frames: {}",
                    v["atoms"],
                    v["frames"],
                    v["path"].as_str().unwrap_or("")
                ),
                Err(e) => format!("{e:#}"),
            };
            self.job = None;
            return true;
        }
        let changed = self.notice != job.progress;
        self.notice.clone_from(&job.progress);
        changed
    }
    pub fn handle(
        &mut self,
        key: KeyEvent,
        python: &str,
        source: &Source,
        app: &App,
        reader: Option<&Trajectory>,
    ) -> bool {
        if !self.open {
            return false;
        }
        match key.code {
            KeyCode::Esc => {
                if let Some(job) = &self.job {
                    job.cancel();
                    self.notice = "Cancelling export…".into();
                } else {
                    self.open = false;
                }
            }
            KeyCode::Up => self.row = crate::ui::cycle_selection(self.row, 7, -1),
            KeyCode::Tab if self.row == 2 => {
                if let Some(reader) = reader {
                    self.cursors[1]
                        .complete(&mut self.fields[1], &reader.topology.completion_values);
                }
            }
            KeyCode::Down | KeyCode::Tab => self.row = crate::ui::cycle_selection(self.row, 7, 1),
            KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if self.row == 1 => {
                self.displayed = !self.displayed
            }
            KeyCode::Enter if self.row == 6 && self.job.is_none() => {
                let result = (|| -> Result<Job> {
                    let reader =
                        reader.context("Selection engine is loading; try again shortly")?;
                    ensure!(!reader.is_busy(), "Wait for the current frame/selection");
                    let first: usize = self.fields[2]
                        .parse()
                        .context("Enter a first frame number")?;
                    let last: usize = self.fields[3]
                        .parse()
                        .context("Enter a last frame number")?;
                    let stride: usize =
                        self.fields[4].parse().context("Enter a positive stride")?;
                    ensure!(
                        first > 0 && first <= last && last <= reader.topology.frames && stride > 0,
                        "Invalid frame range/stride"
                    );
                    let path = crate::exports::path(&self.fields[0], self.directory.as_deref())?;
                    let mut r = request(source, Some(reader), reader.frame);
                    r["path"] = json!(path);
                    r["first"] = json!(first - 1);
                    r["last"] = json!(last - 1);
                    r["stride"] = json!(stride);
                    if self.displayed {
                        r["indices"] = json!(displayed_indices(app, reader)?);
                    } else {
                        r["selection"] = json!(self.fields[1]);
                    }
                    Job::start(python, r)
                })();
                match result {
                    Ok(job) => self.job = Some(job),
                    Err(e) => self.notice = format!("{e:#}"),
                }
            }
            KeyCode::Enter => self.row = (self.row + 1) % 7,
            _ => {
                let i = match self.row {
                    0 => Some(0),
                    2 => Some(1),
                    3 => Some(2),
                    4 => Some(3),
                    5 => Some(4),
                    _ => None,
                };
                if let Some(i) = i {
                    self.cursors[i].handle(&mut self.fields[i], key, 65536, |c| {
                        !c.is_control() && (i < 2 || c.is_ascii_digit())
                    });
                }
            }
        }
        true
    }
    pub fn render(&self, frame: &mut Frame) {
        if !self.open {
            return;
        }
        let whole = frame.area();
        let width = whole.width.min(88);
        let height = whole.height.min(22);
        let area = Rect::new(
            (whole.width - width) / 2,
            (whole.height - height) / 2,
            width,
            height,
        );
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Export molecular coordinates ");
        let inner = block.inner(area);
        frame.render_widget(Clear, area);
        frame.render_widget(block, area);
        let values = [
            format!("File (.pdb/.gro/.xtc/.trr/.dcd): {}", self.fields[0]),
            format!(
                "Atoms: {}",
                if self.displayed {
                    "Displayed groups (all member atoms)"
                } else {
                    "Selection expression"
                }
            ),
            format!("Expression: {}", self.fields[1]),
            format!("First frame (1-based): {}", self.fields[2]),
            format!("Last frame (inclusive): {}", self.fields[3]),
            format!("Stride: {}", self.fields[4]),
            "Export (Enter)".into(),
        ];
        use ratatui::text::Line;
        let mut lines = vec![
            Line::raw("Source coordinates, cell and timestamps; no camera/alignment edits."),
            Line::raw("Membership freezes at the current frame. Source atom order is retained."),
            Line::raw(""),
        ];
        for (i, v) in values.iter().enumerate() {
            let field = match i {
                0 => Some((0, "File (.pdb/.gro/.xtc/.trr/.dcd): ")),
                2 => Some((1, "Expression: ")),
                3 => Some((2, "First frame (1-based): ")),
                4 => Some((3, "Last frame (inclusive): ")),
                5 => Some((4, "Stride: ")),
                _ => None,
            };
            if i == self.row
                && let Some((f, label)) = field
            {
                lines.push(self.cursors[f].line(
                    &format!("> {label}"),
                    &self.fields[f],
                    "",
                    inner.width,
                ));
            } else {
                lines.push(Line::raw(format!(
                    "{} {v}",
                    if i == self.row { ">" } else { " " }
                )));
            }
        }
        lines.extend([
            Line::raw(""),
            Line::raw(&self.notice),
            Line::raw(""),
            Line::raw("Up/Down: field  Left/Right: atom choice  Tab: complete expression"),
            Line::raw("Enter: next/export  Esc: cancel/close. Existing files are preserved."),
        ]);
        let selected = 3 + self.row;
        let scroll = selected.saturating_sub(usize::from(inner.height).saturating_sub(3));
        frame.render_widget(Paragraph::new(lines).scroll((scroll as u16, 0)), inner);
    }
}
