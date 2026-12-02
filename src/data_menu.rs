//! Resolve and review inputs before replacing a system or appending trajectories.
use crate::{fuzzy::Finder, shortcuts, trajectory::Trajectory};
use anyhow::{Result, ensure};
use crossterm::event::{KeyCode, KeyEvent};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
};

pub struct Plan {
    pub topology: String,
    pub trajectories: Vec<String>,
    pub append: bool,
    pub confidence: bool,
    pub load_stride: u32,
}
pub struct Loaded {
    pub plan: Plan,
    pub reader: Option<Trajectory>,
    pub protein: crate::model::protein::Protein,
    pub cell: Option<crate::periodic::BoxCorners>,
    pub origin: [f64; 3],
}
pub enum Action {
    Replace(Plan),
    Append(Vec<String>, u32),
    SaveThenReplace(Plan),
}
#[derive(Default)]
pub struct Menu {
    pub open: bool,
    append: bool,
    row: usize,
    source: String,
    cursors: [crate::text_input::Cursor; 3],
    load_stride: String,
    save_prompt: bool,
    save_row: usize,
    trajectories: String,
    resolving: Option<Receiver<Result<Plan>>>,
    loaded: Option<Receiver<Result<Loaded>>>,
    progress: Option<Receiver<String>>,
    cancel: Option<Arc<tempfile::TempDir>>,
    pub replacement_progress: String,
    review: Option<Plan>,
    review_row: usize,
    finder: Option<Finder>,
    file_choices: Vec<String>,
    pub loading: bool,
    pub notice: String,
    command_resolving: Option<(Receiver<Result<Plan>>, String, String, bool)>,
    pub command_append: Option<(Vec<String>, u32)>,
    pub command_loading: bool,
    pub command_result: Option<std::result::Result<(), String>>,
}
impl Menu {
    pub fn show(&mut self, topology: &Path) {
        self.open = true;
        self.append = false;
        self.row = 0;
        self.source = topology.to_string_lossy().into_owned();
        self.trajectories.clear();
        self.load_stride = "1".into();
        self.save_prompt = false;
        if !self.replacing() && self.resolving.is_none() {
            self.loading = false;
        }
        self.cursors = Default::default();
        self.review = None;
        self.finder = None;
        self.notice.clear();
    }
    #[allow(clippy::too_many_arguments)]
    pub fn command_open(
        &mut self,
        topology: String,
        patterns: Vec<String>,
        append: bool,
        load_stride: u32,
        python: String,
        pbc: String,
        water_cache: bool,
        existing: Vec<String>,
    ) -> Result<()> {
        ensure!(
            !self.command_loading && !self.replacing(),
            "An input operation is already running"
        );
        ensure!(load_stride > 0, "Load stride must be positive");
        let (tx, rx) = mpsc::channel();
        let worker_python = python.clone();
        std::thread::spawn(move || {
            let _ = tx.send(resolve_plan(
                topology,
                patterns,
                append,
                load_stride,
                &worker_python,
                existing,
            ));
        });
        self.command_resolving = Some((rx, python, pbc, water_cache));
        self.command_loading = true;
        self.command_result = None;
        Ok(())
    }
    pub fn command_finished(&mut self, result: std::result::Result<(), String>) {
        if self.command_loading {
            self.command_loading = false;
            self.command_result = Some(result);
        }
    }
    pub fn cancel_command(&mut self) {
        if let Some(token) = &self.cancel {
            let _ = std::fs::write(token.path().join("cancel"), b"cancel");
        }
        self.command_resolving = None;
        self.loaded = None;
        self.command_append = None;
        self.loading = false;
        self.command_finished(Err("Input operation cancelled; current scene kept".into()));
    }
    pub fn poll(&mut self) -> bool {
        let resolved =
            self.command_resolving
                .as_ref()
                .and_then(|(rx, _, _, _)| match rx.try_recv() {
                    Ok(v) => Some(v),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(_) => Some(Err(anyhow::anyhow!("Input resolver stopped"))),
                });
        if let Some(resolved) = resolved {
            let (_, python, pbc, cache) = self.command_resolving.take().unwrap();
            match resolved {
                Ok(plan) if plan.append => {
                    self.command_append = Some((plan.trajectories, plan.load_stride));
                    self.loading = true;
                }
                Ok(plan) => {
                    if let Err(e) = self.start_replace(plan, python, pbc, cache) {
                        self.command_finished(Err(format!("{e:#}")));
                    }
                }
                Err(e) => self.command_finished(Err(format!("{e:#}"))),
            }
            return true;
        }

        let response = self.resolving.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(r) => Some(r),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Err(anyhow::anyhow!("Input resolution stopped"))),
        });
        if let Some(result) = response {
            self.resolving = None;
            match result {
                Ok(plan) => {
                    self.review = Some(plan);
                    self.review_row = 0;
                    self.notice.clear();
                }
                Err(e) => self.notice = e.to_string(),
            }
            return true;
        }
        false
    }
    pub fn start_replace(
        &mut self,
        plan: Plan,
        python: String,
        pbc: String,
        water_cache: bool,
    ) -> Result<()> {
        let cancel = Arc::new(tempfile::tempdir()?);
        let token = Arc::clone(&cancel);
        let (tx, rx) = mpsc::channel();
        let (progress, progress_rx) = mpsc::channel();
        self.cancel = Some(cancel);
        self.loaded = Some(rx);
        self.progress = Some(progress_rx);
        self.loading = true;
        self.replacement_progress = "Opening and checking inputs…".into();
        std::thread::spawn(move || {
            let result = (|| -> Result<Loaded> {
                let path = Path::new(&plan.topology);
                let trajectory = if !plan.trajectories.is_empty()
                    || path.extension().is_some_and(|e| {
                        e.eq_ignore_ascii_case("tpr") || e.eq_ignore_ascii_case("gro")
                    }) {
                    let mut args = vec![
                        plan.topology.clone(),
                        plan.trajectories
                            .first()
                            .cloned()
                            .unwrap_or_else(|| "-".into()),
                        "--pbc".into(),
                        if plan.trajectories.is_empty() {
                            "none".into()
                        } else {
                            pbc
                        },
                        "--load-stride".into(),
                        plan.load_stride.to_string(),
                        "--validate-all".into(),
                        "--cancel-file".into(),
                        token.path().join("cancel").to_string_lossy().into_owned(),
                    ];
                    for value in plan.trajectories.iter().skip(1) {
                        args.extend(["--append-trajectory".into(), value.clone()]);
                    }
                    if !water_cache {
                        args.push("--no-water-cache".into());
                    }
                    let (reader, protein) = Trajectory::open_reporting(
                        &python,
                        &args,
                        crate::trajectory::DEFAULT_SPEED,
                        0,
                        false,
                        Some(progress),
                    )?;
                    let cell = reader.display_box;
                    Some((reader, protein, cell))
                } else {
                    None
                };
                let (reader, mut protein, mut cell) =
                    if let Some((reader, protein, cell)) = trajectory {
                        (Some(reader), protein, cell)
                    } else if path.extension().is_some_and(|e| e == "xyz") {
                        (None, crate::parser::xyz::load_xyz(&plan.topology)?, None)
                    } else {
                        let (p, c) = crate::parser::pdb::load_structure_with_cell(&plan.topology)?;
                        (None, p, c)
                    };
                if reader.is_none() {
                    protein
                        .ligands
                        .retain(|l| l.ligand_type != crate::model::protein::LigandType::Ion);
                }
                let origin = crate::periodic::geometry_center(&protein, true);
                if reader.is_none()
                    && let Some(corners) = &mut cell
                {
                    for point in corners {
                        for i in 0..3 {
                            point[i] -= origin[i];
                        }
                    }
                }
                ensure!(!token.path().join("cancel").exists(), "Loading cancelled");
                Ok(Loaded {
                    plan,
                    reader,
                    protein,
                    cell,
                    origin,
                })
            })();
            let _ = tx.send(result);
        });
        Ok(())
    }
    pub fn poll_loaded(&mut self) -> Option<Result<Loaded>> {
        if let Some(progress) = &self.progress {
            while let Ok(value) = progress.try_recv() {
                self.replacement_progress = value;
            }
        }
        let result = self.loaded.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(_) => Some(Err(anyhow::anyhow!("Input loader stopped"))),
        });
        if result.is_some() {
            self.loaded = None;
            self.progress = None;
            self.cancel = None;
            self.loading = false;
        }
        result
    }
    pub fn replacing(&self) -> bool {
        self.loaded.is_some()
    }

    pub fn handle(
        &mut self,
        key: KeyEvent,
        python: &str,
        current: &Path,
        reader: Option<&mut Trajectory>,
    ) -> Option<Action> {
        if shortcuts::plain(key) && key.code == KeyCode::Esc {
            if let Some(r) = reader {
                r.cancel_append();
            }
            if let Some(cancel) = self.cancel.take() {
                let _ = std::fs::write(cancel.path().join("cancel"), b"cancel");
            }
            if self.loaded.take().is_some() {
                self.loading = false;
                self.progress = None;
            }
            if self.finder.take().is_some() {
                return None;
            }
            if self.save_prompt {
                self.save_prompt = false;
                return None;
            }
            if self.review.take().is_some() {
                return None;
            }
            self.resolving = None;
            self.loading = false;
            self.open = false;
            return None;
        }
        if self.loading || self.resolving.is_some() {
            return None;
        }
        if let Some(finder) = &mut self.finder {
            if let Some(choice) = finder.handle(key) {
                if let Some(i) = choice
                    && let Some(path) = self.file_choices.get(i)
                {
                    if self.row == 1 {
                        self.source.clone_from(path);
                    } else {
                        self.trajectories.clone_from(path);
                    }
                }
                self.finder = None;
            }
            return None;
        }
        if self.save_prompt {
            if shortcuts::plain(key) {
                match key.code {
                    KeyCode::Up => self.save_row = crate::ui::cycle_selection(self.save_row, 3, -1),
                    KeyCode::Down => {
                        self.save_row = crate::ui::cycle_selection(self.save_row, 3, 1)
                    }
                    KeyCode::Enter => {
                        self.save_prompt = false;
                        if self.save_row == 2 {
                            return None;
                        }
                        let plan = self.review.take().unwrap();
                        return Some(if self.save_row == 0 {
                            Action::SaveThenReplace(plan)
                        } else {
                            Action::Replace(plan)
                        });
                    }
                    _ => {}
                }
            }
            return None;
        }
        if let Some(plan) = &self.review {
            let count = plan.trajectories.len() + 1;
            if shortcuts::plain(key) {
                match key.code {
                    KeyCode::Up => {
                        self.review_row = crate::ui::cycle_selection(self.review_row, count, -1)
                    }
                    KeyCode::Down => {
                        self.review_row = crate::ui::cycle_selection(self.review_row, count, 1)
                    }
                    KeyCode::Enter => {
                        if !plan.append && !current.as_os_str().is_empty() {
                            self.save_prompt = true;
                            self.save_row = 0;
                            return None;
                        }
                        let plan = self.review.take().unwrap();
                        self.loading = plan.append;
                        return Some(if plan.append {
                            Action::Append(plan.trajectories, plan.load_stride)
                        } else {
                            Action::Replace(plan)
                        });
                    }
                    _ => {}
                }
            }
            return None;
        }
        if shortcuts::ctrl(key, 'f') && matches!(self.row, 1 | 2) && !(self.append && self.row == 1)
        {
            self.file_choices = local_files(if self.row == 1 {
                &self.source
            } else {
                &self.trajectories
            });
            self.finder = Some(Finder::new("files", self.file_choices.clone()));
            return None;
        }
        // The operation row keeps arrow navigation stable, but an attempted
        // edit immediately focuses the source instead of swallowing its key.
        if self.row == 0
            && !self.append
            && (matches!(key.code, KeyCode::Backspace | KeyCode::Delete)
                || ['u', 'w', 'h', 'k']
                    .iter()
                    .any(|&c| shortcuts::ctrl(key, c))
                || (shortcuts::plain(key) && matches!(key.code, KeyCode::Char(c) if c != ' ')))
        {
            self.row = 1;
        }
        let text = if self.row == 1 && !self.append {
            Some((&mut self.source, 0))
        } else if self.row == 2 {
            Some((&mut self.trajectories, 1))
        } else if self.row == 3 {
            Some((&mut self.load_stride, 2))
        } else {
            None
        };
        if let Some((text, i)) = text
            && self.cursors[i].handle(text, key, 4096, |_| true).is_some()
        {
            return None;
        }
        if !shortcuts::plain(key) {
            return None;
        }
        match key.code {
            KeyCode::Up => self.row = crate::ui::cycle_selection(self.row, 4, -1),
            KeyCode::Down => self.row = crate::ui::cycle_selection(self.row, 4, 1),
            KeyCode::Left | KeyCode::Right if self.row == 0 => {
                if current.as_os_str().is_empty() {
                    self.notice = "Open a topology before appending trajectories".into();
                    return None;
                }
                self.append = !self.append;
                if self.append {
                    self.source = current.to_string_lossy().into_owned();
                }
            }
            KeyCode::Backspace => {
                if self.row == 1 && !self.append {
                    self.source.pop();
                } else if self.row == 2 {
                    self.trajectories.pop();
                }
            }
            KeyCode::Char(c) if !c.is_control() => {
                let value = if self.row == 1 && !self.append {
                    Some(&mut self.source)
                } else if self.row == 2 {
                    Some(&mut self.trajectories)
                } else {
                    None
                };
                if let Some(value) = value
                    && value.len() < 4096
                {
                    value.push(c);
                }
            }
            KeyCode::Enter => {
                let Ok(load_stride) = self.load_stride.parse::<u32>().map(|n| n.max(1)) else {
                    self.notice = "Load every Nth frame: enter a positive integer".into();
                    return None;
                };
                if self.load_stride == "0" {
                    self.notice = "Load every Nth frame: enter a positive integer".into();
                    return None;
                }
                let (source, patterns, append, python) = (
                    self.source.trim().to_owned(),
                    self.trajectories.trim().to_owned(),
                    self.append,
                    python.to_owned(),
                );
                let existing = reader
                    .map(|r| {
                        r.topology
                            .trajectories
                            .iter()
                            .map(|p| p.path.clone())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let (tx, rx) = mpsc::channel();
                self.resolving = Some(rx);
                self.notice = "Resolving files; no frames loaded yet…".into();
                std::thread::spawn(move || {
                    let result = (|| -> Result<Plan> {
                        ensure!(
                            !source.is_empty(),
                            "Enter a topology path or RCSB/AlphaFold identifier"
                        );
                        let local = Path::new(&source);
                        let (topology, confidence) = if local.is_file() {
                            (local.canonicalize()?.to_string_lossy().into_owned(), false)
                        } else {
                            ensure!(!append, "Current topology does not exist");
                            let model = crate::parser::fetch::fetch_structure(&source, &python)?;
                            (
                                model.path.to_string_lossy().into_owned(),
                                model.provider == "alphafold",
                            )
                        };
                        ensure!(
                            !append || !patterns.is_empty(),
                            "Enter a trajectory path or wildcard pattern to append"
                        );
                        let mut exclude = existing;
                        exclude.push(topology.clone());
                        let trajectories = if patterns.is_empty() {
                            Vec::new()
                        } else {
                            crate::trajectory::resolve_paths(
                                &python,
                                &[patterns],
                                if append { &exclude } else { &[] },
                            )?
                        };
                        ensure!(
                            !append || !trajectories.is_empty(),
                            "All matches are already loaded"
                        );
                        Ok(Plan {
                            topology,
                            trajectories,
                            append,
                            confidence,
                            load_stride,
                        })
                    })();
                    let _ = tx.send(result);
                });
            }
            _ => {}
        }
        None
    }
    pub fn render(&self, frame: &mut Frame, progress: &str) {
        if !self.open {
            return;
        }
        if let Some(finder) = &self.finder {
            finder.render(frame);
            return;
        }
        let whole = frame.area();
        let width = whole
            .width
            .min(if self.review.is_some() { 160 } else { 112 });
        let height = whole
            .height
            .min(if self.review.is_some() { 38 } else { 30 });
        if width < 20 || height < 8 {
            return;
        }
        let area = crate::ui::layout::right_panel(whole, width, height);
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .title(if self.review.is_some() {
                " Review files — loading order "
            } else {
                " Open molecule / append trajectories "
            })
            .style(Style::default().fg(Color::White).bg(Color::Rgb(20, 24, 32)));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let mut lines = if self.save_prompt {
            let mut lines = vec![
                Line::raw("Save the current complete session before replacing it?"),
                Line::raw(""),
            ];
            for (i, label) in [
                "Save latest session backup, then load",
                "Discard current session and load",
                "Cancel — keep current session",
            ]
            .iter()
            .enumerate()
            {
                lines.push(Line::styled(
                    format!("{} {label}", if i == self.save_row { ">" } else { " " }),
                    Style::default().fg(if i == self.save_row {
                        Color::Cyan
                    } else {
                        Color::White
                    }),
                ));
                lines.push(Line::raw(""));
            }
            lines.push(Line::raw(
                "Up/Down: choose · Enter: confirm · Esc: return to file review",
            ));
            lines
        } else if let Some(plan) = &self.review {
            let mut lines = vec![
                Line::raw(if plan.append {
                    "Append to the current topology; keep the current view."
                } else {
                    "Replace the current molecule/trajectory."
                }),
                Line::raw(format!(
                    "Load every {} source frame(s), starting at frame 1 of each file.",
                    plan.load_stride
                )),
                Line::raw(""),
            ];
            let entries = std::iter::once(format!("Topology: {}", plan.topology))
                .chain(
                    plan.trajectories
                        .iter()
                        .enumerate()
                        .map(|(i, p)| format!("{}. {}", i + 1, p)),
                )
                .collect::<Vec<_>>();
            let top = self.review_row.saturating_sub(1);
            for (i, text) in entries
                .iter()
                .enumerate()
                .skip(top)
                .take(usize::from(inner.height.saturating_sub(6)))
            {
                lines.push(Line::styled(
                    format!("{} {text}", if i == self.review_row { ">" } else { " " }),
                    Style::default().fg(if i == self.review_row {
                        Color::Cyan
                    } else {
                        Color::White
                    }),
                ));
            }
            lines
        } else if self.loading {
            vec![
                Line::raw(if self.replacing() {
                    "Loading replacement in the background"
                } else {
                    "Loading appended frames in the background"
                }),
                Line::raw(""),
                Line::raw(
                    if self.replacing() || self.replacement_progress.starts_with("Saving ") {
                        self.replacement_progress.as_str()
                    } else {
                        progress
                    },
                ),
                Line::raw(""),
                Line::raw("Original inputs are preserved. Frames stream from a bounded cache."),
                Line::raw("Esc: cancel loading and keep the current view"),
            ]
        } else {
            vec![
                Line::raw(format!(
                    "{} Operation: {}",
                    if self.row == 0 { ">" } else { " " },
                    if self.append {
                        "Append trajectories"
                    } else {
                        "Replace system"
                    }
                )),
                Line::raw(""),
                Line::raw(format!(
                    "{} Topology / RCSB / AlphaFold / UniProt ID: {}{}",
                    if self.row == 1 { ">" } else { " " },
                    self.source,
                    if self.row == 1 { "_" } else { "" }
                )),
                Line::raw(""),
                Line::raw(format!(
                    "{} Trajectory / pattern (optional): {}{}",
                    if self.row == 2 { ">" } else { " " },
                    self.trajectories,
                    if self.row == 2 { "_" } else { "" }
                )),
                Line::raw(""),
                Line::raw(format!(
                    "{} Load every Nth frame: {}",
                    if self.row == 3 { ">" } else { " " },
                    self.load_stride
                )),
                Line::raw(""),
                Line::raw("Identifiers: 1UBQ (RCSB) · P69905 / AF-P69905-F1 (AlphaFold DB)"),
                Line::raw(
                    "Patterns: traj?.xtc · *.xtc · **/*.xtc; exact paths may contain spaces.",
                ),
                Line::raw(""),
                Line::raw("Up/Down: field · Left/Right: operation · Ctrl+F: find files"),
                Line::raw("Enter: review · Ctrl+W: delete word · Ctrl+U: clear field · Esc: close"),
                Line::raw(""),
                Line::raw(&self.notice),
            ]
        };
        let mut content = inner;
        if self.review.is_some() && !self.save_prompt {
            content.height = content.height.saturating_sub(3);
            frame.render_widget(
                Paragraph::new(
                    "Enter: confirm and load this order · Up/Down: review · Esc: change inputs",
                ),
                Rect::new(inner.x, inner.bottom().saturating_sub(2), inner.width, 2),
            );
        }
        if !self.loading && self.review.is_none() {
            if self.row == 1 && !self.append {
                lines[2] = self.cursors[0].line(
                    "> Topology / RCSB / AlphaFold / UniProt ID: ",
                    &self.source,
                    "",
                    inner.width,
                );
            } else if self.row == 2 {
                lines[4] = self.cursors[1].line(
                    "> Trajectory / pattern (optional): ",
                    &self.trajectories,
                    "",
                    inner.width,
                );
            } else if self.row == 3 {
                lines[6] = self.cursors[2].line(
                    "> Load every Nth frame: ",
                    &self.load_stride,
                    "",
                    inner.width,
                );
            }
        }
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), content);
    }
}
fn local_files(text: &str) -> Vec<String> {
    let p = PathBuf::from(text);
    let directory = if p.is_dir() {
        p
    } else {
        p.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .to_path_buf()
    };
    let mut paths = std::fs::read_dir(directory)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    paths.sort();
    paths
}

/// Resolve explicitly submitted inputs in a worker before replacing any scene.
fn resolve_plan(
    source: String,
    patterns: Vec<String>,
    append: bool,
    load_stride: u32,
    python: &str,
    mut existing: Vec<String>,
) -> Result<Plan> {
    ensure!(
        !source.is_empty(),
        "Supply a topology path or public structure identifier"
    );
    let (topology, confidence) = if Path::new(&source).is_file() {
        (
            Path::new(&source)
                .canonicalize()?
                .to_string_lossy()
                .into_owned(),
            false,
        )
    } else {
        ensure!(!append, "Current topology is unavailable");
        let fetched = crate::parser::fetch::fetch_structure(&source, python)?;
        (
            fetched.path.to_string_lossy().into_owned(),
            fetched.provider == "alphafold",
        )
    };
    existing.push(topology.clone());
    let trajectories = if patterns.is_empty() {
        Vec::new()
    } else {
        crate::trajectory::resolve_paths(python, &patterns, if append { &existing } else { &[] })?
    };
    ensure!(
        !append || !trajectories.is_empty(),
        "No new trajectories matched"
    );
    Ok(Plan {
        topology,
        trajectories,
        append,
        confidence,
        load_stride,
    })
}
