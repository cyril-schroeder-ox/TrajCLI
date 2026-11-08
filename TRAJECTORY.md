# ProteinView-light — general terminal trajectory viewer

Adapted from ProteinView 0.3.0, reviewed commit `9b9a0790bc78f1d2a7c0923905049d27c67c05e2`.
This is a general molecular trajectory viewer, not a two-protein-specific application.
A Rust TUI renders locally on the machine containing the data; an embedded Python
worker reads trajectories on that same machine. SSH carries terminal characters,
colors and keyboard input. No trajectory/coordinate transfer to the Mac is needed.

## Standard macOS Terminal

The `pv` launcher defaults to ASCII for both static structures and trajectories; Braille remains available with `--render braille`. `--render halfblock` uses shaded, colored **text** and
also works without Kitty/Sixel/iTerm graphics. `--render blocks` replaces spaced dots
with solid Unicode quadrants. `m` cycles ASCII, Braille, Blocks and shaded text.
No graphics capability query is sent in text modes. Full pixel graphics
are optional (`--fullhd` / `M`). Text modes default to ANSI-256 colors (use `--truecolor` only on terminals that support 24-bit RGB). Use a UTF-8 terminal and a font with Braille glyphs.

```bash
proteinview-md simulation.tpr --trajectory simulation.xtc
proteinview-md simulation.tpr --trajectory simulation.xtc --render halfblock
proteinview-md simulation.tpr --trajectory simulation.xtc --render blocks
```

Default rendering selection is `protein or nucleic`; this hides water, ions and
nonpolymer ligands. Use `--select` to include the molecules needed for your system:

```bash
proteinview-md simulation.tpr --trajectory simulation.xtc \
  --select 'protein or nucleic or resname ATP' --color chain
```

Selections use MDAnalysis syntax, including `segid`, `resname`, `resid`, `name`,
`index` (zero-based) and `bynum` (one-based). They always address the **original
full topology**. Hiding solvent never renumbers the trajectory.

Inspect the topology's real segment labels and original atom indices first:

```bash
proteinview-md simulation.tpr --trajectory simulation.xtc --trajectory-info
```

TPR is preferred: it supplies names, molecule identities, masses and bonds in
simulation atom order. PDB or other supported topologies can work, but whole/
continuous modes require explicit bonded connectivity; bonds are not guessed.
The topology and XTC atom counts must match. XTC contains no atom identities, so
no program can prove a same-sized reordered topology is correct from XTC alone.
Use the full topology that generated the trajectory and check selection identities.

## Playback and camera

Starts paused at frame 1 in the header. Interactive seek uses 1-based frame numbers.
The scripting option `--frame N` retains its zero-based index.
The header shows the current (one-based) frame, simulation time in ns, speed
0–10 and achieved FPS. `--speed 5` is the default. Speed 0 holds the frame;
speed 10 removes deliberate pacing and uses the fastest available throughput.
`1`/`2` lower/raise speed by one step; Space resumes from zero at speed 5.
Intermediate levels provide progressively shorter delays; their FPS is not a
performance promise. `--stride N` displays every Nth saved frame for faster
traversal; continuous PBC still processes all intermediate states.
The legacy `--fps` argument is accepted and mapped to the nearest speed level.


| Key | Action |
|---|---|
| `p` or Space | Play / pause |
| `R` / `F` | Reverse direction and play / play forward |
| `L` | Toggle loop / play once (looping is the default) |
| `b` / `n` (or `,` / `.`) | Previous / next frame |
| PageUp / PageDown | Seek backward / forward 10 frames |
| Home / End | First / last frame |
| `t` then number, Enter (or `:`) | Seek to a 1-based frame (matching the header); Esc cancels |
| `1` / `2` (or `<` / `>`) | Lower / raise playback speed (0–10) |
| `3` / `4` | Halve / double frame stride |
| `S` | Set exact frame stride |
| `0` | Speed 0: stop playback |
| `A` | Toggle the configured alignment |
| `o` | Toggle orthographic / perspective projection |
| Arrows or `h/j/k/l`, `u/i` | Rotate |
| Shift+`X` / `Y` / `Z` | Toggle continuous rotation independently around X / Y / Z; press again to stop |
| `7` / `8` / `9` | Reverse X / Y / Z rotation; press again to stop that axis |
| `5` / `6` | Halve / double rotation speed |
| `z` | Stop all rotation, preserving the current camera view |
| `B` | Show/hide periodic cell without moving the camera |
| `O` | Centre visible geometry and fit the current scene |
| Shift+`P` | Keep the geometry centre pinned during playback |
| Shift+`E` | Colour picker with live hex preview |
| Shift+`V` | Start/stop recording; then enter GIF/MP4 output path |
| `y` / `x` (or `+/-`), `w/a/s/d` | Zoom in/out, pan |
| `r` | Reset and fit camera to the current frame |
| `c`, Shift+`c`, `v`, `m`, `g` | Colour scheme, chain palette, representation, text renderer, ligand visibility |
| `?`, `q` | Help, quit |

Rotation also works while playback is paused. Enabled axes can be combined;
the status line shows `spin: XYZ` (a dash marks a stopped axis). `r` stops all
rotation when resetting the camera. Remap with `--bind auto_rotate_x=KEY`,
`auto_rotate_y`, `auto_rotate_z`, or `stop_rotation`.

Playback wraps after displaying the last frame (or the first frame in reverse).
`--no-loop` stops at that endpoint instead. `--reverse` selects the initial
direction; startup remains paused. A large stride still visits the endpoint
before wrapping. Manual step/seek operations pause and clamp at the ends.

Default zoom keys are adjacent `y`/`x` on Swiss German keyboards. `m` changes the text renderer; `v` changes cartoon/backbone/wireframe. Both preserve camera rotation, pan and user zoom. `o` toggles orthographic/perspective projection without resetting the camera; `--projection perspective` selects it at startup (also supported for snapshots).

Chain/species colouring starts with the seven chromatic Wong/Okabe–Ito colours: orange `#E69F00`, sky blue `#56B4E9`, bluish green `#009E73`, yellow `#F0E442`, blue `#0072B2`, vermilion `#D55E00`, reddish purple `#CC79A7`. Black is omitted on the dark terminal background. Shift+C rotates these seven assignments and returns to chain colouring. Molecule identifiers remain stable across frames; nearby ions of the same element share a colour. Colours repeat when there are more than seven categories; chain identifiers remain available. Text terminals use ANSI-256 approximations, so exact RGB values and colour-vision differentiation are not guaranteed after quantization, shading or terminal-profile changes.

Palette reference: [Wong, Nature Methods 8, 441 (2011)](https://doi.org/10.1038/nmeth.1618), with the [2023 attribution correction crediting Okabe and Ito](https://doi.org/10.1038/s41592-023-01974-0).

The text viewport uses the terminal's background. In macOS Terminal, choose Terminal > Settings > Profiles > Text > Background (Color & Effects) to change it; SSH does not change this local setting. See [Apple's profile settings](https://support.apple.com/guide/terminal/trmltxt/mac).

For a stable reference frame, supply a fit selection, typically C-alpha atoms
from a single protein or a stable structural domain:

```bash
proteinview-md simulation.tpr --trajectory simulation.xtc \
  --align 'segid YOUR_SEGMENT and name CA'
```

Alignment uses a proper Kabsch rotation to frame zero. At least three
non-collinear atoms are required. **One rigid transform is applied to all visible
molecules.** The camera orientation/zoom/pan remain fixed as frames change, unless
you change them. Without alignment, the scene uses a fixed frame-zero origin.
No chain is independently centered. Cartoon secondary structure is inferred from
current geometry when required for cartoon/structure colouring, not DSSP; all text modes render the depth-tested cartoon mesh in cartoon mode.
Nonpolymer-only selections default to wireframe.

## Periodic boundaries

* `--pbc continuous` (default): reconstruct full bonded fragments using cached bond trees (checked against MDAnalysis at startup), then unwrap
  each fragment's fractional center continuously. All intervening saved frames
  are processed even during large seeks. Compact checkpoints store only
  per-fragment centers every 100 frames; only one coordinate frame is retained.
* `--pbc whole`: reconstruct bonded fragments in each stored frame, preserving
  their stored molecule images. Whole molecules may jump between images.
* `--pbc none`: use stored coordinates, with no reconstruction. Useful for
  preprocessed trajectories or topologies without bonds; not safe for interpreting
  associations from split molecules.

Triclinic and variable cells are supported. Continuous unwrapping assumes a
molecule moves by less than half a fractional cell per saved interval. Sparse
trajectories can violate this condition; image history then cannot be recovered
uniquely. A short XTC with complete saved frames is supported; malformed frames
or reader errors are reported rather than fabricated.

The initial molecule images come from frame zero. If a complex is already split
between periodic images at frame zero, explicitly request initial image placement:

```bash
proteinview-md simulation.tpr --trajectory simulation.xtc \
  --image-reference 'segid YOUR_REFERENCE'
```

This places other selected fragments near the reference **once at frame zero**,
using the nearest periodic atom pair. It is not repeated during playback, and
never forces dissociated molecules together. It chooses an initial periodic image,
not a biological complex assignment. For multiple unrelated assemblies, retain
the stored images or view a specific assembly with `--select`.

## Optional pair-contact measurements

Any two disjoint selections can be monitored, independently of what is rendered:

```bash
proteinview-md simulation.tpr --trajectory simulation.xtc \
  --contact-a 'segid FIRST and not name H*' \
  --contact-b 'segid SECOND and not name H*' --contact-cutoff 4.5
```

The header reports periodic atom-pair contacts within the cutoff and the minimum
periodic distance, in angstroms. The default cutoff is 4.5 A (0.45 nm).
These are atom pairs, not residue contacts. Hydrogen exclusion is explicit in the
selection; contacts do not inherently mean heavy-atom contacts. The PBC-aware
metrics are evaluated on the raw reconstructed coordinates before display fitting.

`f` / `I` pause on the current frame and request cell-aware interface analysis
or interaction lines in the background. Changing frames/selections clears these
results. The box overlay need not be visible. Classifications remain distance/
element heuristics, not angular hydrogen-bond validation.

## Automatic Slurm launcher

The installer provides `pv` for interactive use on a workstation or Slurm cluster:

```bash
pv /path/to/simulation.xtc
pv /path/to/simulation_directory/
pv /path/to/structure.pdb
pv /path/to/simulation.tpr
pv /path/to/simulation.tpr /path/to/simulation.xtc
pv /path/to/topology.pdb /path/to/simulation.xtc
pv /path/to/topology.pdb --trajectory /path/to/simulation.xtc
```

A topology file alone opens a static structure, even when a neighboring XTC exists. Static TPR coordinates are extracted with local GROMACS (`PROTEINVIEW_GMX` overrides its executable); PDB uses the native reader.

For directories, a matching `production.xtc` / `production.tpr` pair takes precedence over equilibration files. Otherwise, the launcher accepts a single XTC, or a unique XTC/TPR pair with matching basenames when processed trajectory copies are also present. Multiple matching pairs require an explicit filename. For an XTC filename it first looks for a TPR with the same basename, then accepts a unique TPR in the same directory.
Ambiguity stops before any allocation; no campaign/chain identities are hardcoded.
The installer configures the command path for future shells. Open a new terminal
after installation.

The launcher reads only the 12-byte XTC header and file metadata on the login
node. Indexing, topology parsing, decoding, rendering and measurements occur
inside a CPU allocation. It queries the live CPU partition before requesting
resources, keeps the interactive terminal connected, and releases the allocation
on exit. No GPU is requested. Trajectory size on disk is not loaded into RAM.

The default CPU request is two cores. Above 500,000 atoms
it chooses 4 CPUs. Initial memory sizing uses 512 MiB plus 2 KiB per full-system
atom, 30% headroom, rounded up to a GiB; these are conservative estimates, not
per-system benchmarks. Auto-sizing above 64 GiB requires an explicit override.
Selections, contact measurements and rendering settings can change actual cost.
Interactive sessions default to **one hour**; simulation length does not predict
how long a person will use the viewer.

```bash
pv simulation.xtc --plan               # inspect sizing and command, no job
pv simulation.xtc --cpus 4 --mem 3G --time 02:00:00
pv simulation.xtc --align 'segid YOUR_SEGMENT and name CA'
```

Inside an existing `srun`/batch compute step, the launcher reuses that allocation
and clamps rendering threads to its CPU count. From a bare `salloc` shell it
enters the existing allocation with `srun --jobid`, so work does not run on the
login node. It does not enlarge an existing allocation. `--local` explicitly
bypasses Slurm for local-machine/debug use; do not use it on an HPC login node.

## Occlusion and text resolution

All three text renderers use the shared z-buffer, including Braille; cartoon
mode is no longer silently replaced by a trace without depth testing. Within
each terminal cell, only the nearest surface band contributes glyphs/colour,
preventing distant surfaces from being blended into a falsely transparent
character. The depth band scales with zoom (two subpixel widths in world units).
Occlusion is tested with opaque overlapping surfaces in both draw orders and
with the camera rotated through 180 degrees.

Cartoons are ribbons/tubes, not opaque molecular envelopes: genuine gaps can
still reveal parts of another chain. Finite terminal-cell resolution also limits
silhouette precision. Zoom in to inspect a small overlap more clearly.

## Rebuild and tests

Rust uses the upstream lockfile and no additional Rust dependencies. The reader
requires Python >=3.11 and MDAnalysis 2.11.0; the worker source is embedded at build
time. Rebuild the binary after changing `src/trajectory_reader.py`.

```bash
python3 -m venv .venv
.venv/bin/pip install -r requirements.txt
cargo build --release --locked
cargo test --locked
.venv/bin/python tests/trajectory/test_reader.py
# Run without the launcher on any host:
target/release/proteinview simulation.tpr --trajectory simulation.xtc \
  --python "$PWD/.venv/bin/python"
```

The generic reference checker compares NDX indices against actual topology selections. It handles hydrogen mass repartitioning without using mass as atom identity. It takes a topology, XTC, reference CSV and NDX:
`tests/trajectory/validate_reference.py --help`. Supply your own reference data;
community regression tests use synthetic fixtures.

## Reader provenance and scope

This adaptation uses MDAnalysis instead of adding the Rust `xdrfile` crate.
Inspected the installed 2.11.0 XTC reader, XDR indexing/caching, TPR parser and
make-whole interfaces. The worker invokes no shell or networking APIs. It writes
no coordinates; MDAnalysis can create its normal small XTC index/lock sidecars
beside the input. Python is launched with an argument array, not shell expansion.
The worker is killed/reaped on viewer exit, and the terminal is restored on errors.
This is a focused implementation review, not a full audit of MDAnalysis's compiled
XDR decoder or the upstream Rust/Python dependency trees. Existing optional RCSB
fetching remains feature-gated and is incompatible with trajectory input.
MDAnalysis and its bundled components retain their upstream licenses; see the
installed package notices before redistribution.

Primary documentation:
[MDAnalysis XTC reader](https://docs.mdanalysis.org/2.11.0/documentation_pages/coordinates/XTC.html),
[TPR format support, including GROMACS 2026](https://docs.mdanalysis.org/2.11.0/documentation_pages/topology/TPRParser.html),
[whole-molecule reconstruction](https://docs.mdanalysis.org/2.11.0/documentation_pages/lib/mdamath.html#MDAnalysis.lib.mdamath.make_whole),
[periodic distance functions](https://docs.mdanalysis.org/2.11.0/documentation_pages/lib/distances.html).

## Automatic water-free cache

On a compute node, trajectories create/reuse `.proteinview-cache/<fingerprint>.xtc` beside the original XTC. The cache retains selected atoms, full bonded fragments needed for PBC, alignment/measurement/image-reference atoms, and candidate ions when nearby ions are enabled. Hidden waters, lipids and other unrelated solutes are not decoded on subsequent playback. This speeds subsequent decoding rather than merely hiding water. The first launch makes one pass through the original trajectory, with a status message. Original topology and trajectory files are never modified. Cache identity includes source paths, sizes, nanosecond modification/change times, decoder version and retained atom indices; creation is locked and installed atomically. Selections and displayed identities continue to use original indices. Cached coordinates retain raw periodic images; whole-molecule and continuous reconstruction still run during playback.

Explicitly requested waters (including fit/contact groups and required bonded fragments) disable stripping. `--no-water-cache` streams the original file. A non-writable cache directory falls back to original streaming. This is a rebuildable cache and uses extra remote disk space. It does not change the default protein/nucleic rendering selection; include ligands with `--select` when needed.

```bash
pv simulation.tpr simulation.xtc --speed 8 --stride 4
```

## Configurable keys

The viewer reads `$XDG_CONFIG_HOME/proteinview/keys.json`, or
`~/.config/proteinview/keys.json` when XDG_CONFIG_HOME is unset. This file belongs
on the machine running the viewer (the remote host for an SSH session). Unlisted actions
keep their defaults. Use `--keys /path/keys.json` for another file, or repeated
`--bind action=keys` for per-launch overrides. No config file is written automatically.

```json
{
  "zoom_in": "y,+,=",
  "zoom_out": "x,-",
  "projection": "o",
  "render": "m",
  "representation": "v",
  "palette": "C"
}
```

`config/keys.example.json` is a starter file. Keys can be individual characters
(case sensitive: `C` means Shift+C), or `space`, `comma`, `left`, `right`, `up`,
`down`, `pageup`, `pagedown`, `home`, `end`, `escape`. Comma-separated values are
aliases; an empty string unbinds an action. Conflicts and unknown actions are
reported before opening the viewer. Ctrl+C is always retained. The `?` help view
and footer display the actual bindings; typing a seek frame uses literal digits.

```bash
pv topology.tpr trajectory.xtc --bind zoom_in=e --bind zoom_out=x
pv topology.tpr trajectory.xtc --bind render=v --bind representation=m
```

## Nearby ions (off by default)

```bash
pv topology.tpr trajectory.xtc --ions-cutoff 6
pv topology.tpr trajectory.xtc --ions-cutoff 6 --ions-around 'protein and segid YOUR_SEGMENT'
```

The cutoff is in **angstroms** (6 A = 0.6 nm). The reference defaults to `--select`;
`--ions-around` can select any proteins/domain/atoms of interest. Monatomic,
non-water, nonpolymer solutes are treated as ion candidates; no ionic charge is
inferred from PDB names. Water and polyatomic ligands are not included by this
option. Species already explicitly included by `--select` remain regular selected
atoms and are not duplicated or dynamically filtered.

Distance tests use periodic boundaries when a box is available. Visible ion
images are placed beside their nearest reference atom and receive the same global
alignment transform as the protein. Membership is recalculated for every displayed
frame, including after seeking; ions are removed outside the cutoff. This display
image choice is independent of the continuous molecular tracking for the selected
proteins. No ions are tracked across time just to decide their display images.
`g` hides/shows ligand and ion overlays. Static PDB/TPR inputs also support the flag;
static monatomic ions are hidden by default.

Perspective is a pinhole camera with a fixed scene-derived eye distance and a near
plane; primitives touching/behind the near plane are conservatively culled. The
initial focal plane keeps the same scale as orthographic projection. Perspective
changes only the display; coordinates and PBC measurements are unaffected.

## Performance architecture

- Coordinates cross the local worker pipe as little-endian float32 triples, not
  per-coordinate JSON numbers. Two coordinate buffers plus reusable byte storage
  bound in-flight data. Metadata/control messages remain JSON; there is no socket.
  Float32 is a display transport precision; scientific metrics are calculated in
  the reader before this conversion.
- Bonded fragments are reconstructed in a single batched forest. No-jump COMs are
  accumulated in float64 and every intermediate frame is processed in continuous
  mode. Recent per-fragment image states have a 48 MiB budget; checkpoints have a
  16 MiB budget, including an allowance for per-entry bookkeeping. Recorded frames
  need one reconstruction on reverse/repeat access. Evicted history is replayed
  deterministically from an available checkpoint.
- Secondary structure uses a spatial donor grid and sparse bridge relationships,
  replacing dense quadratic matrices and scans. A test-only dense oracle verifies
  assignments and supplies the scaling benchmark. It is refreshed only when the
  current representation/colour scheme needs it.
- Ribbon triangle capacity, coordinate buffers and cached camera trigonometry are
  reused. Text pixel/depth arrays and terminal-cell buffers retain their capacity.
  Header/status/help updates reuse cached viewport cells. Paused/unchanged trajectory
  views skip rasterization and terminal output.
  The reader remains asynchronous with at most one outstanding frame request.
- Pair calculations bound temporary block sizes. Contact distances are reused for
  the minimum distance whenever contacts exist; sparse local searches precede the
  exact bounded-memory fallback for distant selections.

Reproduce general component benchmarks (no simulation data required):

```bash
cargo test --release --locked benchmark_sparse_secondary_structure -- --ignored --nocapture
.venv/bin/python scripts/benchmark_core.py
```

These measure individual components, not end-to-end terminal fps. Mesh generation,
XTC decompression, shared storage, and terminal bandwidth can still dominate for
particular representations/selections. The Rust renderer retains the original
nested topology; a full native XTC/TPR and flat-topology rewrite would require
additional format/mapping review and validation. No scientific frame tracking is
silently skipped for speed.

An optional PTY regression check exercises paused resizing and runtime selection
cache expansion using synthetic periodic inputs. It requires MDAnalysis and pyte
in the developer Python environment:

```sh
python3 scripts/check_tui.py --binary target/debug/proteinview
```

See [Linux installation, colours, recording and optional macOS font helper](docs/LINUX.md).

Runtime species selections, distance units and periodic interface analysis are documented in [SELECTIONS.md](docs/SELECTIONS.md).
