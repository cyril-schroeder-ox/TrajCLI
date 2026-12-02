//! Indexed trajectory access in a local Python worker; nothing uses a socket.
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use crate::model::protein::{
    Atom, Chain, Ligand, LigandType, MoleculeType, Protein, Residue, SecondaryStructure,
};

#[derive(Debug, Deserialize)]
pub struct TopAtom {
    pub index: usize,
    name: String,
    element: String,
    pub(crate) chain: String,
    pub(crate) residue: usize,
    resid: i32,
    resname: String,
    kind: String,
    #[serde(default)]
    b_factor: f64,
    #[serde(default)]
    charge: Option<f64>,
    #[serde(default)]
    insertion_code: Option<String>,
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct SelectionGroup {
    pub label: String,
    pub expression: String,
    pub count: usize,
    pub selected: usize,
    #[serde(default)]
    pub visible: usize,
    #[serde(default)]
    pub custom: bool,
    #[serde(default)]
    pub recompute: bool,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct Part {
    pub path: String,
    pub start: usize,
    pub frames: usize,
    #[serde(default = "one_stride")]
    pub load_stride: u32,
}

fn one_stride() -> u32 {
    1
}

#[derive(Debug, Deserialize)]
pub struct Topology {
    protocol: u32,
    units: String,
    pub name: String,
    pub atom_count: usize,
    #[serde(default)]
    pub decoded_atoms: usize,
    #[serde(default)]
    pub loaded_atoms: usize,
    #[serde(default)]
    pub hidden_atoms: usize,
    #[serde(default)]
    pub pbc_kernel: String,
    #[serde(default)]
    pub water_cache: Option<String>,
    pub frames: usize,
    #[serde(default)]
    pub trajectories: Vec<Part>,
    pub atoms: Vec<TopAtom>,
    pub segments: serde_json::Value,
    #[serde(default)]
    pub catalog: Vec<SelectionGroup>,
    #[serde(default)]
    pub config: serde_json::Value,
    #[serde(default)]
    pub selection: String,
    #[serde(default)]
    pub completion_values: crate::completion::Values,
    #[serde(default)]
    pub bonds: Vec<[usize; 2]>,
}

#[derive(Debug, Deserialize)]
pub struct NearbyIon {
    index: usize,
    name: String,
    element: String,
    resname: String,
    resid: i32,
    position: [f64; 3],
}

#[derive(Debug, Deserialize)]
pub struct CacheUpdate {
    decoded_atoms: usize,
    water_cache: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Frame {
    #[serde(default)]
    pub reader_state: Option<serde_json::Value>,
    #[serde(default)]
    pub history_before: Option<std::sync::Arc<serde_json::Value>>,
    #[serde(default)]
    pub history_after: Option<std::sync::Arc<serde_json::Value>>,
    #[serde(default)]
    pub history_error: Option<String>,
    #[serde(default)]
    pub property: Option<crate::render::scalar::Scalar>,
    #[serde(default, rename = "aligned")]
    pub alignment: Option<bool>,
    #[serde(default)]
    pub cache_update: Option<CacheUpdate>,
    #[serde(default)]
    pub restored_state: bool,
    #[serde(default)]
    pub membership_update: bool,
    #[serde(skip)]
    pub topology: Option<Topology>,
    pub frame: usize,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub source_frame: usize,
    pub time_ps: f64,
    #[serde(default)]
    pub display_box: Option<crate::periodic::BoxCorners>,
    #[serde(default)]
    pub positions: Vec<[f32; 3]>,
    #[serde(default)]
    pub ions: Vec<NearbyIon>,
    pub metrics: Option<serde_json::Value>,
    #[serde(default)]
    pub layer_masks: Vec<crate::layers::Mask>,
    #[serde(default = "default_true")]
    pub layer_masks_changed: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum WorkerMessage {
    #[serde(rename = "topology")]
    Topology(Topology),
    #[serde(rename = "frame")]
    Frame(Frame),
    #[serde(rename = "frame_binary")]
    Binary {
        count: usize,
        #[serde(flatten)]
        frame: Frame,
    },
    #[serde(rename = "error")]
    Error { error: String },
}
fn read_message(reader: &mut impl BufRead) -> Result<WorkerMessage> {
    let mut line = String::new();
    // Bound headers before allocation can grow without limit (large states are allowed).
    let read = std::io::Read::take(reader, 128 * 1024 * 1024 + 1).read_line(&mut line)?;
    ensure!(
        read > 0,
        "Trajectory worker exited; check --python and MDAnalysis==2.11.0"
    );
    ensure!(
        read <= 128 * 1024 * 1024,
        "Trajectory response exceeds 128 MiB"
    );
    #[derive(Deserialize)]
    struct HeaderKind {
        #[serde(rename = "type")]
        kind: String,
        count: Option<usize>,
        error: Option<String>,
    }
    let header: HeaderKind =
        serde_json::from_str(&line).context("Invalid trajectory worker header")?;
    // Deserialize frames directly: serde's tagged/flattened intermediate loses
    // numeric JSON map keys in saved residue settings and calculated properties.
    let message = match header.kind.as_str() {
        "topology" => WorkerMessage::Topology(
            serde_json::from_str(&line).context("Invalid trajectory topology")?,
        ),
        "frame" => {
            WorkerMessage::Frame(serde_json::from_str(&line).context("Invalid trajectory frame")?)
        }
        "frame_binary" => WorkerMessage::Binary {
            count: header.count.context("Missing binary atom count")?,
            frame: serde_json::from_str(&line).context("Invalid binary frame header")?,
        },
        "error" => WorkerMessage::Error {
            error: header.error.context("Missing trajectory error")?,
        },
        _ => bail!("Unknown trajectory worker response"),
    };
    if let WorkerMessage::Error { error } = message {
        bail!("Trajectory: {error}");
    }
    Ok(message)
}

#[cfg(test)]
fn read_frame(reader: &mut impl BufRead, atoms: usize) -> Result<Frame> {
    read_frame_into(reader, atoms, &mut Vec::new(), Vec::new())
}

fn read_frame_into(
    reader: &mut impl BufRead,
    atoms: usize,
    data: &mut Vec<u8>,
    mut positions: Vec<[f32; 3]>,
) -> Result<Frame> {
    let mut message = read_message(reader)?;
    let topology = if let WorkerMessage::Topology(top) = message {
        message = read_message(reader)?;
        Some(top)
    } else {
        None
    };
    let atoms = topology.as_ref().map(|t| t.atoms.len()).unwrap_or(atoms);
    let mut frame = match message {
        WorkerMessage::Frame(mut frame) => {
            frame.topology = topology;
            return Ok(frame);
        }
        WorkerMessage::Binary { count, frame } => {
            ensure!(count == atoms, "Binary frame atom count changed");
            frame
        }
        _ => bail!("Expected a trajectory frame"),
    };
    let bytes = atoms.checked_mul(12).context("Frame size overflow")?;
    data.resize(bytes, 0);
    std::io::Read::read_exact(reader, data).context("Truncated binary frame")?;
    positions.clear();
    positions.extend(data.as_chunks::<12>().0.iter().map(|p| {
        std::array::from_fn(|i| f32::from_le_bytes(p[i * 4..i * 4 + 4].try_into().unwrap()))
    }));
    frame.positions = positions;
    frame.topology = topology;
    Ok(frame)
}

impl Topology {
    /// Original indices of an amino-acid side chain in the loaded membership.
    /// Explicit bonds determine hydrogen ownership; naming is the fallback when
    /// connectivity is absent. The alpha carbon and its hydrogens are backbone.
    pub(crate) fn sidechain_indices(&self, wire: usize) -> Result<Vec<usize>> {
        let target = self
            .atoms
            .get(wire)
            .context("Atom is outside the loaded topology")?;
        ensure!(
            target.kind == "protein",
            "Side-chain picking requires an amino-acid residue; use Residue for other molecules"
        );
        let members: Vec<_> = self
            .atoms
            .iter()
            .filter(|a| a.residue == target.residue)
            .collect();
        let backbone =
            |name: &str| matches!(name, "N" | "CA" | "C" | "O" | "OXT" | "OT1" | "OT2" | "BB");
        let hydrogen = |a: &TopAtom| matches!(a.element.as_str(), "H" | "D" | "T");
        let by_index: HashMap<_, _> = members
            .iter()
            .enumerate()
            .map(|(i, a)| (a.index, i))
            .collect();
        let mut attached = vec![None; members.len()];
        for &[a, b] in &self.bonds {
            if let (Some(&i), Some(&j)) = (by_index.get(&a), by_index.get(&b)) {
                for (h, heavy) in [(i, j), (j, i)] {
                    if hydrogen(members[h]) && !hydrogen(members[heavy]) {
                        attached[h] = Some(!backbone(&members[heavy].name));
                    }
                }
            }
        }
        let result: Vec<_> = members
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let sidechain = if hydrogen(a) {
                    attached[i].unwrap_or_else(|| {
                        let name = a.name.trim_start_matches(|c: char| c.is_ascii_digit());
                        !matches!(
                            name,
                            "H" | "HN"
                                | "H1"
                                | "H2"
                                | "H3"
                                | "HT1"
                                | "HT2"
                                | "HT3"
                                | "HA"
                                | "HA1"
                                | "HA2"
                                | "HA3"
                        )
                    })
                } else {
                    !backbone(&a.name)
                };
                sidechain.then_some(a.index)
            })
            .collect();
        ensure!(
            !result.is_empty(),
            "This loaded residue has no side-chain atoms (for example glycine)"
        );
        Ok(result)
    }
    pub fn protein(&self) -> Result<(Protein, Vec<usize>)> {
        ensure!(
            self.protocol == 1 && self.units == "angstrom",
            "Unsupported trajectory protocol/units"
        );
        ensure!(self.frames > 0, "Empty trajectory/selection");
        let mut seen = HashSet::new();
        for atom in &self.atoms {
            ensure!(
                atom.index < self.atom_count && seen.insert(atom.index),
                "Invalid/duplicate topology atom index"
            );
        }
        let mut protein = Protein {
            name: self.name.clone(),
            chains: vec![],
            ligands: vec![],
        };
        let mut chains = HashMap::new();
        let mut residues = HashMap::new();
        let mut ligands = HashMap::new();
        let mut chain_mapping: Vec<Vec<Vec<usize>>> = vec![];
        let mut ligand_mapping: Vec<Vec<usize>> = vec![];
        for (position, a) in self.atoms.iter().enumerate() {
            let atom = Atom {
                name: a.name.clone(),
                element: a.element.clone(),
                x: 0.0,
                y: 0.0,
                z: 0.0,
                b_factor: a.b_factor,
                charge: a.charge,
                is_backbone: a.name == "CA" || a.name == "C4'",
                is_hetero: a.kind == "ligand",
            };
            if a.kind == "ligand" {
                let l = *ligands.entry(a.residue).or_insert_with(|| {
                    let i = protein.ligands.len();
                    protein.ligands.push(Ligand {
                        name: a.resname.clone(),
                        chain_id: a.chain.clone(),
                        seq_num: a.resid,
                        atoms: vec![],
                        ligand_type: LigandType::Ligand,
                        bonds: None,
                    });
                    ligand_mapping.push(vec![]);
                    i
                });
                protein.ligands[l].atoms.push(atom);
                ligand_mapping[l].push(position);
            } else {
                let c = *chains.entry(a.chain.clone()).or_insert_with(|| {
                    let i = protein.chains.len();
                    protein.chains.push(Chain {
                        id: a.chain.clone(),
                        residues: vec![],
                        molecule_type: if a.kind == "nucleic" {
                            if crate::model::protein::DNA_RESIDUES.contains(&a.resname.as_str()) {
                                MoleculeType::DNA
                            } else {
                                MoleculeType::RNA
                            }
                        } else {
                            MoleculeType::Protein
                        },
                    });
                    chain_mapping.push(vec![]);
                    i
                });
                let r = *residues.entry((c, a.residue)).or_insert_with(|| {
                    let i = protein.chains[c].residues.len();
                    protein.chains[c].residues.push(Residue {
                        name: a.resname.clone(),
                        seq_num: a.resid,
                        insertion_code: a.insertion_code.clone(),
                        atoms: vec![],
                        secondary_structure: SecondaryStructure::Coil,
                    });
                    chain_mapping[c].push(vec![]);
                    i
                });
                protein.chains[c].residues[r].atoms.push(atom);
                chain_mapping[c][r].push(position);
            }
        }
        if !self.bonds.is_empty() {
            let mut lookup = vec![None; self.atoms.len()];
            for (l, indices) in ligand_mapping.iter().enumerate() {
                protein.ligands[l].bonds = Some(Vec::new());
                for (i, &wire) in indices.iter().enumerate() {
                    lookup[wire] = Some((l, i));
                }
            }
            for &[a, b] in &self.bonds {
                ensure!(
                    a < lookup.len() && b < lookup.len() && a != b,
                    "Invalid topology bond"
                );
                if let (Some((l, i)), Some((other, j))) = (lookup[a], lookup[b])
                    && l == other
                {
                    protein.ligands[l].bonds.as_mut().unwrap().push([i, j]);
                }
            }
        }
        for ligand in &mut protein.ligands {
            if ligand.atoms.len() == 1 {
                ligand.ligand_type = LigandType::Ion;
            }
        }
        let mapping = chain_mapping
            .into_iter()
            .flatten()
            .flatten()
            .chain(ligand_mapping.into_iter().flatten())
            .collect();
        Ok((protein, mapping))
    }
}

/// Applies all atoms under ONE scene transform. Never center individual chains.
pub fn resolve_paths(python: &str, patterns: &[String], exclude: &[String]) -> Result<Vec<String>> {
    let code = format!(
        "{}\nimport json,sys\nprint(json.dumps(resolve_trajectories(json.loads(sys.argv[1]),json.loads(sys.argv[2]))))",
        include_str!("../scripts/trajcli_inputs.py")
    );
    let output = Command::new(python)
        .args([
            "-c",
            &code,
            &serde_json::to_string(patterns)?,
            &serde_json::to_string(exclude)?,
        ])
        .output()
        .context("Resolve trajectory file patterns")?;
    let error = String::from_utf8_lossy(&output.stderr);
    ensure!(
        output.status.success(),
        "{}",
        error
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("Cannot resolve trajectory inputs")
            .trim_start_matches("ValueError: ")
    );
    Ok(serde_json::from_slice(&output.stdout)?)
}
fn worker_script() -> String {
    let inputs = serde_json::to_string(include_str!("../scripts/trajcli_inputs.py"))
        .expect("static Python source");
    let molecules = serde_json::to_string(include_str!("../assets/molecule-names.json"))
        .expect("static molecule catalogue");
    let cif = serde_json::to_string(include_str!("../scripts/trajcli_cif.py"))
        .expect("static mmCIF reader");
    let properties = serde_json::to_string(include_str!("trajectory_properties.py"))
        .expect("static property calculator");
    let native = std::env::current_exe().ok().and_then(|p| {
        let name = if cfg!(target_os = "macos") {
            "libtrajcli_native.dylib"
        } else {
            "libtrajcli_native.so"
        };
        p.parent()
            .map(|parent| parent.join(name))
            .filter(|p| p.is_file())
    });
    let native = native.map_or_else(String::new, |p| {
        format!(
            "import os\nos.environ.setdefault('TRAJCLI_NATIVE_PBC',os.environ.get('PROTEINVIEW_NATIVE_PBC',{}))\n",
            serde_json::to_string(&p.to_string_lossy()).expect("native path")
        )
    });
    let script = format!(
        "import types,sys,json\n{native}PROPERTY_CODE={properties}\nMOLECULE_NAMES=json.loads({molecules})\n_inputs=types.ModuleType('trajcli_inputs')\nexec({inputs},_inputs.__dict__)\nsys.modules['trajcli_inputs']=_inputs\n_cif=types.ModuleType('trajcli_cif')\nexec({cif},_cif.__dict__)\nsys.modules['trajcli_cif']=_cif\n{}",
        include_str!("trajectory_reader.py")
    );
    // Keep Linux's per-argument limit and SSH startup traffic independent of source size.
    use base64::Engine as _;
    let mut compressed = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    compressed
        .write_all(script.as_bytes())
        .expect("compress embedded reader");
    let encoded = base64::engine::general_purpose::STANDARD
        .encode(compressed.finish().expect("finish embedded reader"));
    format!("import base64,zlib;exec(zlib.decompress(base64.b64decode('{encoded}')))")
}

#[cfg(test)]
pub fn apply_frame(protein: &mut Protein, mapping: &[usize], frame: &Frame) -> Result<()> {
    apply_coordinates(protein, mapping, frame)?;
    update_secondary(protein);
    Ok(())
}

pub fn update_secondary(protein: &mut Protein) {
    for chain in &mut protein.chains {
        for residue in &mut chain.residues {
            residue.secondary_structure = SecondaryStructure::Coil;
        }
    }
    crate::model::secondary::infer_secondary_structure(&mut protein.chains);
}

pub fn apply_coordinates(protein: &mut Protein, mapping: &[usize], frame: &Frame) -> Result<()> {
    ensure!(
        mapping.len()
            == protein.atom_count()
                - protein
                    .ligands
                    .iter()
                    .filter(|l| l.ligand_type == LigandType::NearbyIon)
                    .map(|l| l.atoms.len())
                    .sum::<usize>()
            && frame.positions.len() == mapping.len(),
        "Frame atom mapping/count changed"
    );
    ensure!(
        frame.time_ps.is_finite()
            && frame.positions.iter().flatten().all(|v| v.is_finite())
            && frame
                .ions
                .iter()
                .flat_map(|i| &i.position)
                .all(|v| v.is_finite()),
        "Non-finite frame"
    );
    ensure!(
        mapping.iter().all(|&i| i < frame.positions.len()),
        "Frame index out of range"
    );
    let atoms = protein
        .chains
        .iter_mut()
        .flat_map(|c| &mut c.residues)
        .flat_map(|r| &mut r.atoms)
        .chain(
            protein
                .ligands
                .iter_mut()
                .filter(|l| l.ligand_type != LigandType::NearbyIon)
                .flat_map(|l| &mut l.atoms),
        );
    for (atom, &i) in atoms.zip(mapping) {
        [atom.x, atom.y, atom.z] = frame.positions[i].map(f64::from);
    }
    protein
        .ligands
        .retain(|l| l.ligand_type != LigandType::NearbyIon);
    protein.ligands.extend(frame.ions.iter().map(|ion| Ligand {
        name: ion.resname.clone(),
        chain_id: format!("ion#{}", ion.index + 1),
        seq_num: ion.resid,
        ligand_type: LigandType::NearbyIon,
        bonds: None,
        atoms: vec![Atom {
            name: ion.name.clone(),
            element: ion.element.clone(),
            x: ion.position[0],
            y: ion.position[1],
            z: ion.position[2],
            b_factor: 0.0,
            charge: None,
            is_backbone: false,
            is_hetero: true,
        }],
    }));
    Ok(())
}

fn next_frame(
    frame: usize,
    frames: usize,
    stride: usize,
    reverse: bool,
    looping: bool,
) -> Option<usize> {
    if frames <= 1 {
        return None;
    }
    if reverse {
        if frame == 0 {
            looping.then_some(frames - 1)
        } else {
            Some(frame.saturating_sub(stride.max(1)))
        }
    } else if frame + 1 == frames {
        looping.then_some(0)
    } else {
        Some(frame.saturating_add(stride.max(1)).min(frames - 1))
    }
}

/// User-facing speed is bounded; 0 holds, 10 removes deliberate pacing.
pub const DEFAULT_SPEED: u8 = 5;
pub fn playback_interval(speed: u8) -> Option<Duration> {
    match speed {
        0 => None,
        10 => Some(Duration::ZERO),
        1..=9 => Some(Duration::from_secs_f64(
            1.0 / [1.0, 2.0, 4.0, 8.0, 16.0, 30.0, 60.0, 120.0, 240.0][usize::from(speed - 1)],
        )),
        _ => None,
    }
}
/// Compatibility for existing --fps invocations; new controls use --speed.
pub fn speed_from_legacy_fps(fps: f64) -> Result<u8> {
    ensure!(
        fps.is_finite() && fps >= 0.0,
        "--fps must be finite and nonnegative"
    );
    if fps == 0.0 || fps >= 480.0 {
        return Ok(10);
    }
    Ok((1..=9)
        .min_by(|&a, &b| {
            let rate = |speed| 1.0 / playback_interval(speed).unwrap().as_secs_f64();
            (rate(a) - fps).abs().total_cmp(&(rate(b) - fps).abs())
        })
        .unwrap())
}

enum FrameRequest {
    Shutdown,
    Configure(serde_json::Value, usize, bool),
    Visibility(String, bool, usize, bool),
    Property(serde_json::Value, usize, bool),
    Append(Vec<String>, String, usize, bool, u32),
    Capture(usize, bool),
    Restore(std::sync::Arc<serde_json::Value>, bool, usize, bool),
    Frame(usize, bool, Vec<[f32; 3]>),
    Select(
        String,
        String,
        Option<String>,
        Option<bool>,
        Option<String>,
        usize,
        bool,
    ),
    Layers(Vec<crate::layers::Spec>, usize, bool),
}

pub struct Trajectory {
    child: Child,
    cache_workspace: tempfile::TempDir,
    diagnostics: crate::worker_diagnostics::Diagnostics,
    diagnostic_revision: u64,
    pub progress: String,
    requests: Sender<FrameRequest>,
    responses: Receiver<Result<Frame>>,
    pending_response: Option<Result<Frame>>,
    ready_wake: std::sync::Arc<crate::event::Wake>,
    spare_positions: Vec<[f32; 3]>,
    pub topology: Topology,
    pub mapping: Vec<usize>,
    pub frame: usize,
    pub target: usize,
    pub manual_seek_revision: u64,
    pub playing: bool,
    pub selecting: bool,
    pub appending: bool,
    append_cancel: Option<tempfile::TempDir>,
    pub source: String,
    pub source_frame: usize,
    pub reverse: bool,
    pub looping: bool,
    pub speed: u8,
    pub stride: usize,
    pub aligned: bool,
    pub has_alignment: bool,
    pub time_ps: f64,
    pub display_box: Option<crate::periodic::BoxCorners>,
    pub metrics: Option<serde_json::Value>,
    pub nearby_indices: Vec<usize>,
    pub error: Option<String>,
    busy: bool,
    dirty: bool,
    last_advance: Instant,
}

impl Trajectory {
    #[cfg(test)]
    pub fn read_at_for_profile(&mut self, target: usize) -> Result<Frame> {
        self.requests.send(FrameRequest::Frame(
            target,
            self.aligned,
            std::mem::take(&mut self.spare_positions),
        ))?;
        let frame = self.responses.recv()??;
        self.frame = frame.frame;
        self.target = frame.frame;
        Ok(frame)
    }

    pub fn open(
        python: &str,
        args: &[String],
        speed: u8,
        initial: usize,
        has_alignment: bool,
    ) -> Result<(Self, Protein)> {
        Self::open_reporting(python, args, speed, initial, has_alignment, None)
    }
    pub fn open_reporting(
        python: &str,
        args: &[String],
        speed: u8,
        initial: usize,
        has_alignment: bool,
        progress: Option<std::sync::mpsc::Sender<String>>,
    ) -> Result<(Self, Protein)> {
        ensure!(speed <= 10, "--speed must be between 0 and 10");
        let cache_workspace = tempfile::Builder::new()
            .prefix("trajcli-cache-")
            .tempdir()?;
        let mut child = Command::new(python)
            .args(["-u", "-c"])
            .arg(worker_script())
            .args(args)
            .args([
                "--binary",
                "--initial-frame",
                &initial.to_string(),
                "--cache-workspace",
                &cache_workspace.path().to_string_lossy(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("Cannot start --python trajectory reader")?;
        let diagnostics = crate::worker_diagnostics::Diagnostics::capture(
            child.stderr.take().context("Worker stderr")?,
        );
        let _relay = progress.map(|tx| diagnostics.relay(tx));
        let ready_wake = std::sync::Arc::new(crate::event::Wake::default());
        let result = (|| -> Result<_> {
            let mut input = child.stdin.take().context("Worker stdin")?;
            let mut output = BufReader::new(child.stdout.take().context("Worker stdout")?);
            let WorkerMessage::Topology(topology) = read_message(&mut output)? else {
                bail!("Expected trajectory topology");
            };
            ensure!(initial < topology.frames, "Initial --frame out of range");
            let (mut protein, mapping) = topology.protein()?;
            let mut scratch = Vec::new();
            let first =
                read_frame_into(&mut output, topology.atoms.len(), &mut scratch, Vec::new())?;
            let mut atoms = topology.atoms.len();
            apply_coordinates(&mut protein, &mapping, &first)?;
            let (tx, rx) = mpsc::channel();
            let (out_tx, out_rx) = mpsc::channel();
            let worker_wake = ready_wake.clone();
            std::thread::spawn(move || {
                while let Ok(request) = rx.recv() {
                    if matches!(request, FrameRequest::Shutdown) {
                        break;
                    }
                    let selection = matches!(
                        request,
                        FrameRequest::Append(..)
                            | FrameRequest::Select(..)
                            | FrameRequest::Layers(..)
                            | FrameRequest::Restore(..)
                            | FrameRequest::Capture(..)
                            | FrameRequest::Visibility(..)
                            | FrameRequest::Configure(..)
                            | FrameRequest::Property(..)
                    );
                    let response = (|| -> Result<Frame> {
                        let (message, positions) = match request {
                            FrameRequest::Shutdown => unreachable!(),
                            FrameRequest::Visibility(expression, visible, frame, aligned) => (
                                serde_json::json!({"visibility":expression,"visible":visible,"frame":frame,"aligned":aligned}),
                                Vec::new(),
                            ),
                            FrameRequest::Property(options, frame, aligned) => (
                                serde_json::json!({"property":options,"frame":frame,"aligned":aligned}),
                                Vec::new(),
                            ),
                            FrameRequest::Configure(updates, frame, aligned) => (
                                serde_json::json!({"configure":updates,"frame":frame,"aligned":aligned}),
                                Vec::new(),
                            ),
                            FrameRequest::Append(paths, cancel, frame, aligned, load_stride) => (
                                serde_json::json!({"append_trajectories": paths, "load_stride":load_stride, "cancel":cancel,"frame":frame,"aligned":aligned}),
                                Vec::new(),
                            ),
                            FrameRequest::Capture(frame, aligned) => (
                                serde_json::json!({"capture_state":true,"frame":frame,"aligned":aligned}),
                                Vec::new(),
                            ),
                            FrameRequest::Restore(state, settings, frame, aligned) => (
                                serde_json::json!({"restore_state":state,"settings":settings,"frame":frame,"aligned":aligned}),
                                Vec::new(),
                            ),
                            FrameRequest::Frame(frame, aligned, positions) => (
                                serde_json::json!({"frame":frame,"aligned":aligned}),
                                positions,
                            ),
                            FrameRequest::Layers(layers, frame, aligned) => (
                                serde_json::json!({"layers":layers,"frame":frame,"aligned":aligned}),
                                Vec::new(),
                            ),
                            FrameRequest::Select(
                                expression,
                                mode,
                                name,
                                recompute,
                                source,
                                frame,
                                aligned,
                            ) => (
                                serde_json::json!({"selection":expression,"mode":mode,"name":name,"recompute":recompute,"source":source,"frame":frame,"aligned":aligned}),
                                Vec::new(),
                            ),
                        };
                        writeln!(input, "{message}")?;
                        input.flush()?;
                        let frame = read_frame_into(&mut output, atoms, &mut scratch, positions)?;
                        if let Some(top) = &frame.topology {
                            atoms = top.atoms.len();
                        }
                        Ok(frame)
                    })();
                    let failed = response.is_err() && !selection;
                    let disconnected = out_tx.send(response).is_err();
                    worker_wake.notify();
                    if disconnected || failed {
                        break;
                    }
                }
            });
            Ok((topology, mapping, first, protein, tx, out_rx))
        })();
        let (topology, mapping, first, protein, requests, responses) = match result {
            Ok(value) => value,
            Err(error) => {
                stop_cache_worker(&mut child, cache_workspace.path());
                let detail = diagnostics.final_message();
                return Err(if detail.is_empty() {
                    error
                } else {
                    error.context(detail)
                });
            }
        };
        Ok((
            Self {
                child,
                cache_workspace,
                diagnostics,
                diagnostic_revision: 0,
                progress: String::new(),
                requests,
                responses,
                pending_response: None,
                ready_wake,
                nearby_indices: first.ions.iter().map(|i| i.index).collect(),
                spare_positions: first.positions,
                topology,
                mapping,
                frame: initial,
                target: initial,
                manual_seek_revision: 0,
                playing: false,
                selecting: false,
                appending: false,
                append_cancel: None,
                source: first.source.clone(),
                source_frame: first.source_frame,
                reverse: false,
                looping: true,
                speed,
                stride: 1,
                aligned: has_alignment,
                has_alignment,
                time_ps: first.time_ps,
                display_box: first.display_box,
                metrics: first.metrics,
                error: None,
                busy: false,
                dirty: false,
                last_advance: Instant::now(),
            },
            protein,
        ))
    }

    pub fn poll_diagnostics(&mut self) -> bool {
        if let Some(message) = self
            .diagnostics
            .message_since(&mut self.diagnostic_revision)
        {
            self.progress = message;
            true
        } else {
            false
        }
    }

    pub fn is_busy(&self) -> bool {
        self.busy || self.selecting
    }

    pub fn append(&mut self, paths: Vec<String>, load_stride: u32) -> Result<()> {
        ensure!(
            !self.is_busy(),
            "Wait for the current frame/selection to finish"
        );
        let directory = tempfile::tempdir()?;
        let cancel = directory
            .path()
            .join("cancel")
            .to_string_lossy()
            .into_owned();
        self.requests.send(FrameRequest::Append(
            paths,
            cancel,
            self.frame,
            self.aligned,
            load_stride,
        ))?;
        self.append_cancel = Some(directory);
        self.appending = true;
        self.selecting = true;
        self.busy = true;
        self.playing = false;
        self.dirty = false;
        self.error = None;
        self.progress = "Preparing appended trajectories…".into();
        Ok(())
    }
    pub fn cancel_append(&mut self) {
        if let Some(directory) = &self.append_cancel {
            let _ = std::fs::write(directory.path().join("cancel"), b"cancel");
        }
    }

    pub fn capture_state(&mut self) -> Result<()> {
        ensure!(
            !self.is_busy(),
            "Wait for the current frame/selection to finish"
        );
        self.requests
            .send(FrameRequest::Capture(self.frame, self.aligned))?;
        self.busy = true;
        self.error = None;
        Ok(())
    }

    pub fn restore_state(
        &mut self,
        state: std::sync::Arc<serde_json::Value>,
        settings: bool,
        frame: usize,
        aligned: bool,
    ) -> Result<()> {
        ensure!(
            !self.is_busy(),
            "Wait for the current frame/selection to finish"
        );
        self.playing = false;
        self.dirty = false;
        self.error = None;
        self.requests
            .send(FrameRequest::Restore(state, settings, frame, aligned))?;
        self.busy = true;
        self.selecting = true;
        Ok(())
    }

    /// Startup restore happens before the input loop exists.
    pub fn restore_state_now(
        &mut self,
        state: std::sync::Arc<serde_json::Value>,
        settings: bool,
        frame: usize,
        aligned: bool,
    ) -> Result<Frame> {
        self.restore_state(state, settings, frame, aligned)?;
        let response = self.responses.recv().context("State reader stopped")?;
        self.busy = false;
        self.selecting = false;
        let frame = response?;
        self.frame = frame.frame;
        self.target = frame.frame;
        self.time_ps = frame.time_ps;
        self.display_box = frame.display_box;
        self.metrics = frame.metrics.clone();
        Ok(frame)
    }

    pub fn property(&mut self, options: serde_json::Value) -> Result<()> {
        ensure!(!self.is_busy(), "Wait for the current operation");
        self.requests
            .send(FrameRequest::Property(options, self.frame, self.aligned))?;
        self.busy = true;
        self.selecting = false;
        self.playing = false;
        self.error = None;
        Ok(())
    }
    pub fn configure(&mut self, updates: serde_json::Value) -> Result<()> {
        ensure!(!self.is_busy(), "Wait for the current operation");
        let aligned = updates
            .get("fit")
            .map_or(self.aligned, |fit| !fit.is_null());
        self.requests
            .send(FrameRequest::Configure(updates, self.frame, aligned))?;
        self.playing = false;
        self.dirty = false;
        self.error = None;
        self.busy = true;
        self.selecting = true;
        Ok(())
    }

    pub fn select(
        &mut self,
        expression: String,
        mode: String,
        name: Option<String>,
        recompute: Option<bool>,
    ) -> Result<()> {
        self.select_group(expression, mode, name, recompute, None)
    }
    pub fn select_group(
        &mut self,
        expression: String,
        mode: String,
        name: Option<String>,
        recompute: Option<bool>,
        source: Option<String>,
    ) -> Result<()> {
        ensure!(!self.selecting, "A selection is already loading");
        self.playing = false;
        self.dirty = false;
        self.error = None;
        self.requests.send(FrameRequest::Select(
            expression,
            mode,
            name,
            recompute,
            source,
            self.frame,
            self.aligned,
        ))?;
        self.progress.clear();
        self.selecting = true;
        self.busy = true;
        Ok(())
    }

    pub fn visibility(&mut self, expression: String, visible: bool) -> Result<()> {
        ensure!(!self.selecting, "A selection is already loading");
        self.playing = false;
        self.dirty = false;
        self.error = None;
        self.requests.send(FrameRequest::Visibility(
            expression,
            visible,
            self.frame,
            self.aligned,
        ))?;
        self.selecting = true;
        self.busy = true;
        Ok(())
    }
    pub fn set_layers(&mut self, specs: Vec<crate::layers::Spec>) -> Result<()> {
        ensure!(!self.selecting, "A selection is already loading");
        self.playing = false;
        self.dirty = false;
        self.error = None;
        self.requests
            .send(FrameRequest::Layers(specs, self.frame, self.aligned))?;
        self.selecting = true;
        self.busy = true;
        Ok(())
    }
    pub fn validate_export_model(&self, protein: &Protein) -> Result<()> {
        // Stream exact identity checks; a million-atom export/pick must not
        // allocate a second vector of borrowed identity tuples.
        let mut atoms = protein
            .chains
            .iter()
            .flat_map(|c| {
                c.residues.iter().flat_map(move |r| {
                    r.atoms.iter().map(move |a| {
                        (
                            &a.name,
                            &r.name,
                            r.seq_num,
                            &c.id,
                            r.insertion_code.as_deref(),
                        )
                    })
                })
            })
            .chain(
                protein
                    .ligands
                    .iter()
                    .filter(|l| l.ligand_type != LigandType::NearbyIon)
                    .flat_map(|l| {
                        l.atoms
                            .iter()
                            .map(move |a| (&a.name, &l.name, l.seq_num, &l.chain_id, None))
                    }),
            );
        for &wire in &self.mapping {
            let (name, resname, resid, chain, insertion) = atoms
                .next()
                .context("Displayed topology differs from the selection backend")?;
            let a = self
                .topology
                .atoms
                .get(wire)
                .context("Invalid displayed atom mapping")?;
            ensure!(
                name == &a.name
                    && resname == &a.resname
                    && resid == a.resid
                    && chain == &a.chain
                    && (insertion.is_none() || insertion == a.insertion_code.as_deref()),
                "Displayed atom order differs from the selection backend; export an explicit selection"
            );
        }
        ensure!(
            atoms.next().is_none(),
            "Displayed topology differs from the selection backend; export an explicit selection"
        );
        Ok(())
    }

    pub fn set_speed(&mut self, speed: u8) {
        let was_zero = self.speed == 0;
        self.speed = speed.min(10);
        if self.speed == 0 {
            self.playing = false;
        } else if was_zero {
            self.playing = true;
        }
    }

    pub fn play(&mut self) {
        if self.speed == 0 {
            self.speed = DEFAULT_SPEED;
        }
        self.playing = true;
    }

    pub fn seek(&mut self, target: usize) {
        self.manual_seek_revision = self.manual_seek_revision.wrapping_add(1);
        self.playing = false;
        self.target = target.min(self.topology.frames - 1);
        self.dirty = true;
        self.error = None;
    }

    pub fn step(&mut self, delta: isize) {
        self.seek(self.target.saturating_add_signed(delta));
    }

    pub fn toggle_alignment(&mut self) {
        if self.has_alignment {
            self.aligned = !self.aligned;
            self.dirty = true;
        }
    }

    pub fn poll(&mut self, advance: bool) -> Option<Frame> {
        let mut ready = None;
        if let Some(response) = self
            .pending_response
            .take()
            .or_else(|| self.responses.try_recv().ok())
        {
            self.busy = false;
            match response {
                Ok(frame) => {
                    if let Some(cache) = &frame.cache_update {
                        self.topology.decoded_atoms = cache.decoded_atoms;
                        self.topology.water_cache.clone_from(&cache.water_cache);
                    }
                    if frame.topology.is_some() {
                        self.selecting = false;
                    }
                    self.busy = self.selecting;
                    self.appending = false;
                    self.append_cancel = None;
                    self.source.clone_from(&frame.source);
                    self.source_frame = frame.source_frame;
                    self.frame = frame.frame;
                    self.time_ps = frame.time_ps;
                    self.display_box = frame.display_box;
                    self.metrics = frame.metrics.clone();
                    self.nearby_indices = frame.ions.iter().map(|i| i.index).collect();
                    ready = Some(frame);
                }
                Err(error) => {
                    self.selecting = false;
                    self.appending = false;
                    self.append_cancel = None;
                    self.error = Some(format!("{error:#}"));
                    self.playing = false;
                    self.dirty = false;
                }
            }
        }
        if advance
            && !self.busy
            && !self.dirty
            && self.playing
            && playback_interval(self.speed)
                .is_some_and(|interval| self.last_advance.elapsed() >= interval)
        {
            if let Some(next) = next_frame(
                self.frame,
                self.topology.frames,
                self.stride,
                self.reverse,
                self.looping,
            ) {
                self.target = next;
                self.dirty = true;
            } else {
                self.playing = false;
            }
        }

        if !self.busy && !self.selecting && self.dirty {
            if self
                .requests
                .send(FrameRequest::Frame(
                    self.target,
                    self.aligned,
                    std::mem::take(&mut self.spare_positions),
                ))
                .is_ok()
            {
                self.busy = true;
                self.dirty = false;
                self.last_advance = Instant::now();
            } else {
                self.error = Some("Trajectory worker stopped".into());
                self.playing = false;
                self.dirty = false;
            }
        }
        ready
    }

    pub fn recycle_positions(&mut self, positions: Vec<[f32; 3]>) {
        self.spare_positions = positions;
    }

    /// Wake on either terminal input or a ready frame. The unpark token also
    /// covers completion between the queue check and parking (no lost wakeup).
    pub fn wait_ready(&mut self, timeout: Duration) {
        if timeout.is_zero() {
            return;
        }
        self.ready_wake.register();
        if self.busy {
            if self.pending_response.is_none() {
                match self.responses.try_recv() {
                    Ok(response) => self.pending_response = Some(response),
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.pending_response =
                            Some(Err(anyhow::anyhow!("Trajectory worker stopped")));
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
            if self.pending_response.is_some() {
                return;
            }
        }
        std::thread::park_timeout(timeout);
    }

    pub fn status(&self) -> String {
        if let Some(error) = &self.error {
            return format!("Trajectory error: {error}");
        }
        let metric = self
            .metrics
            .as_ref()
            .map(|m| {
                format!(
                    " | {} pairs <= {:.2} A | min {:.2} A",
                    m["pairs"],
                    m["cutoff_angstrom"].as_f64().unwrap_or(0.0),
                    m["minimum_angstrom"].as_f64().unwrap_or(0.0)
                )
            })
            .unwrap_or_default();
        let width = self.topology.frames.to_string().len();
        format!(
            "{:<5} {:>width$}/{} | {:>10.3} ns | {} {} | {} | stride {}{}{}{}{}",
            if self.playing { "PLAY" } else { "PAUSE" },
            self.frame + 1,
            self.topology.frames,
            self.time_ps / 1000.0,
            if self.reverse { "reverse" } else { "forward" },
            if self.looping { "loop" } else { "once" },
            format_args!("speed {}/10", self.speed),
            self.stride,
            if self.source.is_empty() {
                String::new()
            } else {
                let p = std::path::Path::new(&self.source);
                format!(
                    " | {}:{:}",
                    p.parent()
                        .and_then(|d| d.file_name())
                        .map(|d| std::path::Path::new(d).join(p.file_name().unwrap_or_default()))
                        .unwrap_or_else(|| p.to_path_buf())
                        .display(),
                    self.source_frame + 1
                )
            },
            if self.aligned { " | fit" } else { "" },
            metric,
            if self.busy && self.last_advance.elapsed() > Duration::from_millis(250) {
                " | loading"
            } else {
                ""
            },
        )
    }
}

impl Drop for Trajectory {
    fn drop(&mut self) {
        let _ = std::fs::write(self.cache_workspace.path().join("cancel"), b"cancel");
        let _ = self.requests.send(FrameRequest::Shutdown);
        stop_cache_worker(&mut self.child, self.cache_workspace.path());
    }
}

fn stop_cache_worker(child: &mut Child, workspace: &std::path::Path) {
    let _ = std::fs::write(workspace.join("cancel"), b"cancel");
    for _ in 0..20 {
        if child.try_wait().ok().flatten().is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let _ = child.kill();
    let _ = child.wait();
    remove_partial_caches(workspace);
}

fn remove_partial_caches(workspace: &std::path::Path) {
    // Entries are bounded and registered before encoding starts. Only this
    // worker's uniquely prefixed files in a cache directory can be removed.
    let prefix = format!("{}-", workspace.file_name().unwrap().to_string_lossy());
    if let Ok(file) = std::fs::File::open(workspace.join("partials.jsonl")) {
        let mut contents = String::new();
        let _ = std::io::Read::take(file, 1024 * 1024).read_to_string(&mut contents);
        for line in contents.lines() {
            if let Ok(path) = serde_json::from_str::<std::path::PathBuf>(line)
                && path
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with(&prefix))
                && path
                    .parent()
                    .and_then(std::path::Path::file_name)
                    .is_some_and(|n| n == ".proteinview-cache")
            {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_cache_cleanup_removes_only_this_workers_cache_files() {
        let root = tempfile::tempdir().unwrap();
        let workspace = tempfile::Builder::new()
            .prefix("trajcli-cache-")
            .tempdir_in(root.path())
            .unwrap();
        let cache = root.path().join(".proteinview-cache");
        std::fs::create_dir(&cache).unwrap();
        let name = format!(
            "{}-fixture.partial.xtc",
            workspace.path().file_name().unwrap().to_string_lossy()
        );
        let own = cache.join(&name);
        let other = cache.join("trajcli-cache-other-fixture.partial.xtc");
        let outside = root.path().join(&name);
        for path in [&own, &other, &outside] {
            std::fs::write(path, b"partial").unwrap();
        }
        std::fs::write(
            workspace.path().join("partials.jsonl"),
            [&own, &other, &outside]
                .map(|p| serde_json::to_string(p).unwrap() + "\n")
                .concat(),
        )
        .unwrap();
        remove_partial_caches(workspace.path());
        assert!(!own.exists());
        assert!(other.exists() && outside.exists());
    }

    #[test]
    fn compact_topology_rows_preserve_every_field_and_reject_truncation() {
        let atom: TopAtom = serde_json::from_value(serde_json::json!([
            42, "CA", "C", "A:2", 7, 19, "ALA", "protein", 12.5, -0.125, "B"
        ]))
        .unwrap();
        assert_eq!((atom.index, atom.residue, atom.resid), (42, 7, 19));
        assert_eq!(
            (
                &*atom.name,
                &*atom.element,
                &*atom.chain,
                &*atom.resname,
                &*atom.kind
            ),
            ("CA", "C", "A:2", "ALA", "protein")
        );
        assert_eq!(
            (atom.b_factor, atom.charge, atom.insertion_code.as_deref()),
            (12.5, Some(-0.125), Some("B"))
        );
        assert!(serde_json::from_value::<TopAtom>(serde_json::json!([42, "CA"])).is_err());
    }

    fn topology() -> Topology {
        serde_json::from_value(serde_json::json!({
            "protocol":1,"units":"angstrom","name":"test","atom_count":6,"frames":2,"segments":[],
            "atoms":[
                {"index":4,"name":"C1","element":"C","chain":"L","residue":4,"resid":5,"resname":"LIG","kind":"ligand"},
                {"index":0,"name":"CA","element":"C","chain":"A","residue":0,"resid":1,"resname":"ALA","kind":"protein"},
                {"index":3,"name":"CA","element":"C","chain":"B","residue":3,"resid":4,"resname":"ALA","kind":"protein"}
            ]
        })).unwrap()
    }

    #[test]
    fn binary_topology_change_updates_the_payload_length_before_reading_positions() {
        let top = serde_json::json!({"type":"topology","protocol":1,"units":"angstrom","name":"test","atom_count":4,"frames":2,"segments":[],"atoms":[{"index":2,"name":"CA","element":"C","chain":"A","residue":0,"resid":1,"resname":"ALA","kind":"protein"},{"index":3,"name":"CA","element":"C","chain":"B","residue":1,"resid":2,"resname":"ALA","kind":"protein"}]});
        let mut bytes=format!("{}\n{}\n",top,serde_json::json!({"type":"frame_binary","count":2,"frame":1,"time_ps":10.0,"ions":[],"metrics":null})).into_bytes();
        for value in [1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(b"next packet");
        let mut cursor = std::io::Cursor::new(bytes);
        let frame = read_frame(&mut cursor, 1).unwrap();
        assert_eq!(frame.positions, vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]]);
        assert_eq!(frame.topology.as_ref().unwrap().atoms[0].index, 2);
        let mut rest = String::new();
        std::io::Read::read_to_string(&mut cursor, &mut rest).unwrap();
        assert_eq!(rest, "next packet");
    }

    #[test]
    fn mapping_survives_hidden_solvent_and_nested_reordering() {
        let top = topology();
        let (mut protein, mapping) = top.protein().unwrap();
        assert_eq!(mapping, vec![1, 2, 0]);
        let frame = Frame {
            reader_state: None,
            history_before: None,
            history_after: None,
            history_error: None,
            property: None,
            alignment: None,
            cache_update: None,
            restored_state: false,
            membership_update: false,
            layer_masks: Vec::new(),
            layer_masks_changed: true,
            topology: None,
            frame: 0,
            source: String::new(),
            source_frame: 0,
            time_ps: 100.0,
            positions: vec![[41.0, 0.0, 0.0], [1.0, 0.0, 0.0], [9.0, 0.0, 0.0]],
            metrics: None,
            ions: vec![],
            display_box: None,
        };
        apply_frame(&mut protein, &mapping, &frame).unwrap();
        assert_eq!(protein.chains[0].residues[0].atoms[0].x, 1.0);
        assert_eq!(protein.chains[1].residues[0].atoms[0].x, 9.0);
        assert_eq!(protein.ligands[0].atoms[0].x, 41.0);
        // Both chains retain one common coordinate frame (no independent centering).
        assert_eq!(
            protein.chains[1].residues[0].atoms[0].x - protein.chains[0].residues[0].atoms[0].x,
            8.0
        );
    }

    #[test]
    fn bad_frames_do_not_partially_update_scene() {
        let (mut protein, mapping) = topology().protein().unwrap();
        let mut frame = Frame {
            reader_state: None,
            history_before: None,
            history_after: None,
            history_error: None,
            property: None,
            alignment: None,
            cache_update: None,
            restored_state: false,
            membership_update: false,
            layer_masks: Vec::new(),
            layer_masks_changed: true,
            topology: None,
            frame: 0,
            source: String::new(),
            source_frame: 0,
            time_ps: 0.0,
            positions: vec![[1.0, 0.0, 0.0]; 2],
            metrics: None,
            ions: vec![],
            display_box: None,
        };
        assert!(apply_frame(&mut protein, &mapping, &frame).is_err());
        frame.positions.push([f32::NAN, 0.0, 0.0]);
        assert!(apply_frame(&mut protein, &mapping, &frame).is_err());
        assert_eq!(protein.chains[0].residues[0].atoms[0].x, 0.0);
    }

    #[test]
    fn invalid_original_indices_are_rejected() {
        let mut top = topology();
        top.atoms[0].index = top.atoms[1].index;
        assert!(top.protein().is_err());
        top.atoms[0].index = top.atom_count;
        assert!(top.protein().is_err());
    }
}

#[cfg(test)]
mod binary_tests {
    use super::*;
    #[test]
    fn numeric_property_keys_survive_the_frame_protocol() {
        let header=br#"{"type":"frame_binary","frame":0,"time_ps":0,"count":0,"property":{"kind":"Sasa","label":"snapshot","units":"fraction","low":0,"high":1,"values":{"A":{"42":{"":0.5}}},"details":{}}}
"#;
        let frame = read_frame(&mut std::io::Cursor::new(header), 0).unwrap();
        assert_eq!(frame.property.unwrap().value("A", 42, None), Some(0.5));
    }
    #[test]
    fn packed_frames_preserve_values_and_reject_short_or_wrong_frames() {
        let header = b"{\"type\":\"frame_binary\",\"frame\":0,\"time_ps\":100,\"count\":1}\n";
        let mut bytes = header.to_vec();
        for value in [1.25f32, -2.5, 3.75] {
            bytes.extend(value.to_le_bytes());
        }
        let frame = read_frame(&mut std::io::Cursor::new(&bytes), 1).unwrap();
        assert_eq!(frame.positions, vec![[1.25, -2.5, 3.75]]);
        assert!(read_frame(&mut std::io::Cursor::new(&bytes), 2).is_err());
        bytes.pop();
        assert!(read_frame(&mut std::io::Cursor::new(&bytes), 1).is_err());
    }
    #[test]
    fn dynamic_ions_never_change_the_base_atom_mapping() {
        let top:Topology=serde_json::from_value(serde_json::json!({
            "protocol":1,"units":"angstrom","name":"test","atom_count":2,"frames":2,"segments":[],
            "atoms":[{"index":0,"name":"CA","element":"C","chain":"P","residue":0,"resid":1,"resname":"ALA","kind":"protein"}]
        })).unwrap();
        let (mut protein, mapping) = top.protein().unwrap();
        let mut frame: Frame = serde_json::from_value(
            serde_json::json!({"frame":0,"time_ps":0,"positions":[[0,0,0]],"ions":[
            {"index":1,"name":"NA","element":"Na","resname":"NA","resid":2,"position":[1,0,0]}]}),
        )
        .unwrap();
        apply_frame(&mut protein, &mapping, &frame).unwrap();
        assert_eq!(protein.ligands.len(), 1);
        apply_frame(&mut protein, &mapping, &frame).unwrap();
        assert_eq!(protein.ligands.len(), 1);
        frame.ions.clear();
        apply_frame(&mut protein, &mapping, &frame).unwrap();
        assert!(protein.ligands.is_empty());
    }
}

#[cfg(test)]
mod playback_tests {
    use super::*;
    #[test]
    fn speed_scale_is_bounded_and_monotonic() {
        assert_eq!(playback_interval(0), None);
        assert_eq!(playback_interval(10), Some(Duration::ZERO));
        assert_eq!(playback_interval(11), None);
        let intervals: Vec<_> = (1..=10).map(|s| playback_interval(s).unwrap()).collect();
        assert!(intervals.windows(2).all(|w| w[0] > w[1]));
        assert_eq!(speed_from_legacy_fps(0.0).unwrap(), 10);
        assert_eq!(speed_from_legacy_fps(240.0).unwrap(), 9);
        for fps in [-1.0, f64::NAN, f64::INFINITY] {
            assert!(speed_from_legacy_fps(fps).is_err());
        }
    }
    #[test]
    fn loops_in_both_directions_and_visits_endpoints_with_stride() {
        let mut frame = 0;
        let mut forward = vec![];
        for _ in 0..7 {
            forward.push(frame);
            frame = next_frame(frame, 5, 2, false, true).unwrap();
        }
        assert_eq!(forward, vec![0, 2, 4, 0, 2, 4, 0]);
        let mut backward = vec![];
        frame = 4;
        for _ in 0..7 {
            backward.push(frame);
            frame = next_frame(frame, 5, 3, true, true).unwrap();
        }
        assert_eq!(backward, vec![4, 1, 0, 4, 1, 0, 4]);
        assert_eq!(next_frame(4, 5, 1, false, false), None);
        assert_eq!(next_frame(0, 5, 1, true, false), None);
        assert_eq!(next_frame(0, 1, 1, false, true), None);
    }
}
