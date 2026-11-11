# Trajectory reference

[User guide](docs/README.md) · [Loading files and frame sampling](docs/INPUTS.md) · [Controls](docs/KEYBOARD.md)

The viewer and trajectory reader run on the machine containing your files.
SSH carries the terminal display and keyboard input; trajectories stay remote.
For a first session, see [Getting started](docs/GETTING_STARTED.md).

## Open a trajectory

```sh
trajcli simulation.tpr simulation.xtc
trajcli simulation.tpr simulation.xtc --local  # workstation or existing compute step
```

Without `--local`, the launcher requests or reuses a Slurm CPU allocation.
Use direct execution only where permitted. Multiple inputs, wildcard review,
appending and `--load-stride` are covered in [Loading inputs](docs/INPUTS.md).

Braille is the startup renderer. **m** cycles Braille, FineDots, Octant,
Quadrant, shaded text and ASCII. **Ctrl+P** selects native pixels when detected.
FineDots needs the [local terminal font](docs/TERMINAL_FONT.md). Text modes
use ANSI-256 colours by default; `--truecolor` requires a 24-bit terminal.

Default rendering selection is `protein or nucleic`; this hides water, ions and
nonpolymer ligands. Use `--select` to include the molecules needed for your system:

```bash
trajcli-md simulation.tpr --trajectory simulation.xtc \
  --select 'protein or nucleic or resname ATP' --color chain
```

Selections use MDAnalysis syntax, including `segid`, `resname`, `resid`, `name`,
`index` (zero-based) and `bynum` (one-based). They always address the **original
full topology**. Hiding solvent never renumbers the trajectory.

Inspect the topology's real segment labels and original atom indices first:

```bash
trajcli-md simulation.tpr --trajectory simulation.xtc --trajectory-info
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
| Space | Play / pause |
| `R` / `F` | Reverse direction and play / play forward |
| `Ctrl+L` | Toggle loop / play once (looping is the default) |
| comma / period | Previous / next frame |
| PageUp / PageDown | Seek backward / forward 10 frames |
| Home / End | First / last frame |
| `t` then number, Enter | Seek to a 1-based frame (matching the header); Esc cancels |
| `1` / `2` | Lower / raise playback speed (0–10) |
| `3` / `4` | Halve / double frame stride |
| `Ctrl+T` | Set exact frame stride |
| `0` | Speed 0: stop playback |
| `A` | Toggle the configured alignment |

Camera, rendering and menu controls have one [keyboard reference](docs/KEYBOARD.md#camera-and-orientation),
including the English and Swiss German layouts. **Ctrl+G** opens the in-app
guide; **Ctrl+C** offers Save backup / Quit / Cancel.

Rotation also works while playback is paused. Enabled axes can be combined;
the status line shows `spin: XYZ` (a dash marks a stopped axis). **Ctrl+R**
resets and fits the camera. Remap with `--bind auto_rotate_x=KEY`,
`auto_rotate_y`, `auto_rotate_z`, or `stop_rotation`.

Playback wraps after displaying the last frame (or the first frame in reverse).
The header says **loop** when enabled and **once** when disabled. To resume looping
from a stopped endpoint in once mode, press **Ctrl+L**, then **Space**. Saved views
restore their saved loop/once setting.
`--no-loop` stops at that endpoint instead. `--reverse` selects the initial
direction; startup remains paused. A large stride still visits the endpoint
before wrapping. Manual step/seek operations pause and clamp at the ends.

Zoom uses `+`/`−` on English or `y`/`x` on Swiss German. **m** changes the text renderer; **v** changes the molecular representation. Both preserve camera rotation, pan and user zoom. `o` toggles orthographic/perspective projection without resetting the camera; `--projection perspective` selects it at startup (also supported for snapshots).

Chain/species colouring starts with the seven chromatic Wong/Okabe–Ito colours: orange `#E69F00`, sky blue `#56B4E9`, bluish green `#009E73`, yellow `#F0E442`, blue `#0072B2`, vermilion `#D55E00`, reddish purple `#CC79A7`. Black is omitted on the dark terminal background. Shift+C rotates these seven assignments and returns to chain colouring. Molecule identifiers remain stable across frames; nearby ions of the same element share a colour. Colours repeat when there are more than seven categories; chain identifiers remain available. Text terminals use ANSI-256 approximations, so exact RGB values and colour-vision differentiation are not guaranteed after quantization, shading or terminal-profile changes.

Palette reference: [Wong, Nature Methods 8, 441 (2011)](https://doi.org/10.1038/nmeth.1618), with the [2023 attribution correction crediting Okabe and Ito](https://doi.org/10.1038/s41592-023-01974-0).

The text viewport uses the terminal's background. In macOS Terminal, choose Terminal > Settings > Profiles > Text > Background (Color & Effects) to change it; SSH does not change this local setting. See [Apple's profile settings](https://support.apple.com/guide/terminal/trmltxt/mac).

For a stable reference frame, supply a fit selection, typically C-alpha atoms
from a single protein or a stable structural domain:

```bash
trajcli-md simulation.tpr --trajectory simulation.xtc \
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
trajcli-md simulation.tpr --trajectory simulation.xtc \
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
trajcli-md simulation.tpr --trajectory simulation.xtc \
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

The installer provides `trajcli` for interactive use on a workstation or Slurm cluster:

```bash
trajcli /path/to/simulation.xtc
trajcli /path/to/simulation_directory/
trajcli /path/to/structure.pdb
trajcli /path/to/simulation.tpr
trajcli /path/to/simulation.tpr /path/to/simulation.xtc
trajcli /path/to/topology.pdb /path/to/simulation.xtc
trajcli /path/to/topology.pdb --trajectory /path/to/simulation.xtc
```

A topology file alone opens a static structure, even when a neighboring XTC exists. Static TPR coordinates are extracted with local GROMACS (`TRAJCLI_GMX` overrides its executable); PDB uses the native reader.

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
trajcli simulation.xtc --plan               # inspect sizing and command, no job
trajcli simulation.xtc --cpus 4 --mem 3G --time 02:00:00
trajcli simulation.xtc --align 'segid YOUR_SEGMENT and name CA'
```

Inside an existing `srun`/batch compute step, the launcher reuses that allocation
and clamps rendering threads to its CPU count. From a bare `salloc` shell it
enters the existing allocation with `srun --jobid`, so work does not run on the
login node. It does not enlarge an existing allocation. `--local` explicitly
bypasses Slurm for local-machine/debug use; do not use it on an HPC login node.

## Text resolution

Renderers share geometric depth testing. A terminal character has one foreground
colour, so neighbouring shapes can share a cell colour even when their occupied
dots remain separate. Pixel graphics provide finer colour separation. For style
comparisons and terminal setup, see the [gallery](docs/GALLERY.md#terminal-and-pixel-output)
and [font guide](docs/TERMINAL_FONT.md).

## Automatic water-free cache

On a compute node, trajectories create/reuse `.trajcli-cache/<fingerprint>.xtc` beside the original XTC. The cache retains selected atoms, full bonded fragments needed for PBC, alignment/measurement/image-reference atoms, and candidate ions when nearby ions are enabled. Hidden waters, lipids and other unrelated solutes are not decoded on subsequent playback. This speeds subsequent decoding rather than merely hiding water. The first launch makes one pass through the original trajectory, with a status message. Original topology and trajectory files are never modified. Cache identity includes source paths, sizes, nanosecond modification/change times, decoder version and retained atom indices; creation is locked and installed atomically. Selections and displayed identities continue to use original indices. Cached coordinates retain raw periodic images; whole-molecule and continuous reconstruction still run during playback.

Explicitly requested waters (including fit/contact groups and required bonded fragments) disable stripping. `--no-water-cache` streams the original file. A non-writable cache directory falls back to original streaming. This is a rebuildable cache and uses extra remote disk space. It does not change the default protein/nucleic rendering selection; include ligands with `--select` when needed.

```bash
trajcli simulation.tpr simulation.xtc --speed 8 --stride 4
```

## Configurable keys

Select English or Swiss German in **D**. The in-app guide shows active bindings.
For per-action overrides, key-file locations and examples, see the
[keyboard reference](docs/KEYBOARD.md#custom-bindings).

## Nearby ions (off by default)

```bash
trajcli topology.tpr trajectory.xtc --ions-cutoff 6
trajcli topology.tpr trajectory.xtc --ions-cutoff 6 --ions-around 'protein and segid YOUR_SEGMENT'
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

## Performance and implementation

See [Performance and memory](docs/PERFORMANCE.md) for costs and profiling, and
[Architecture](docs/ARCHITECTURE.md) for coordinate invariants and validation.
Runtime group selections and periodic interface analysis are covered in
[Selections](docs/SELECTIONS.md).

The reader uses MDAnalysis. Format and reconstruction references:
[MDAnalysis XTC reader](https://docs.mdanalysis.org/2.11.0/documentation_pages/coordinates/XTC.html),
[TPR format support](https://docs.mdanalysis.org/2.11.0/documentation_pages/topology/TPRParser.html),
[whole-molecule reconstruction](https://docs.mdanalysis.org/2.11.0/documentation_pages/lib/mdamath.html#MDAnalysis.lib.mdamath.make_whole).
