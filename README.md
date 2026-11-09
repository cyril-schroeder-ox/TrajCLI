# ProteinView-light

Explore molecular structures and GROMACS trajectories in your terminal.
Run directly on the HPC over SSH, with the data staying where it is.

![Haemoglobin rendered in Braille, coloured by chain](assets/showcase/terminal.png)

## Get started

Requires [Rust/Cargo](https://rust-lang.org/tools/install/) 1.88+ and Python 3.
For trajectories, Python 3.12 is the tested configuration; TPR input also needs GROMACS.

```sh
git clone https://github.com/cyril-schroeder-ox/ProteinView-light.git
cd ProteinView-light
python3 scripts/install.py --with-trajectories
```

The installer creates `pv` and configures your shell's command path. Open a new
terminal after installation. Existing commands are preserved: if `pv` is already
in use, install with `--no-short-name` and use `proteinview-md` instead.

```sh
pv structure.pdb
pv topology.tpr
pv topology.tpr trajectory.xtc
pv topology.tpr trajectory.xtc --speed 8 --stride 4
```

To run directly in the current terminal session, without submitting a Slurm job:

```sh
pv topology.tpr trajectory.xtc --local
pv structure.pdb --local
```

`--cpus N` sets the render thread count; local execution respects CPU affinity
and any existing Slurm CPU limit. Without `--local`, the launcher requests a CPU
allocation on Slurm or reuses your current one. Use direct mode where local
execution is permitted by your HPC. See [installation and optional video support](docs/LINUX.md).

## Playback and periodic boundaries

[Keyboard guide and mnemonic map](docs/KEYBOARD.md). Shared menu actions use the same keys in every window.

The viewer starts in Braille and shows the periodic box when a valid cell is
available. Use `--render ascii` or `--no-box` to override these defaults.

Press **S** for [saved visualization versions](docs/VIEWS.md): save the complete
view, restore it on the loaded system, apply its settings to another input, or
reopen its referenced topology/trajectory. `pv --load-state FILE --local` reopens
a version; `pv TOPOLOGY TRAJECTORY --apply-state FILE --local` applies its settings.

Play forward or backward, loop, seek and skip to every n-th frame. Speed runs
from 0 to 10. Whole-molecule reconstruction,
continuous periodic motion and optional alignment share one coordinate frame.

| Key | Action |
| --- | --- |
| Space | Play / pause |
| `F` | Play forward |
| `R` | Play backward |
| `Ctrl+L` | Toggle looping |
| comma | Previous frame |
| period | Next frame |
| `t` | Go to a frame |
| `1` | Slower playback |
| `2` | Faster playback |
| `Ctrl+T` | Choose frame stride |
| `B` | Show / hide the periodic box, preserving the view |

## Camera and rotation

Rotate independently around all three axes, combine rotations, and vary their
speed—even on a paused frame. Adding the box or changing selections preserves
the camera; fitting is explicit.

| Key | Action |
| --- | --- |
| `X` | Toggle forward X rotation |
| `Y` | Toggle forward Y rotation |
| `Z` | Toggle forward Z rotation |
| `7` | Toggle reverse X rotation |
| `8` | Toggle reverse Y rotation |
| `9` | Toggle reverse Z rotation |
| `5` | Slower rotation |
| `6` | Faster rotation |
| `z` | Stop all rotations |
| `O` | Centre the visible geometry and fit |
| `P` | Follow the geometry centre |
| Left mouse drag | Rotate |
| Right / middle mouse drag | Pan |
| Mouse wheel | Zoom |
| `Q` | Toggle mouse capture |

Mouse controls stay inside the terminal over SSH; no separate window is needed.
Use `--no-mouse` or `Q` for normal text selection. Terminals must support mouse
reporting; keyboard controls remain available.

## Representations, colours and selections

Choose cartoon, backbone, wireframe or a Gaussian surface; render as Braille, octants, blocks,
ASCII or native pixels. Colour by chain, element, secondary structure,
pLDDT, B-factor or sequence position. Custom entity/background colours have live
hex-code previews. Protein, DNA/RNA, ligands and ions are supported.

![The same haemoglobin in five text renderers and a pixel export](assets/showcase/renderers.png)

| Key | Action |
| --- | --- |
| `v` | Cycle molecular representation |
| `J` | Show / hide hydrogen atoms |
| `m` | Cycle text renderer |
| `c` | Cycle colour scheme |
| `E` | Open the colour picker |
| `M` | Materials, ion/atom radii, bond widths and cartoon/surface controls |
| `L` | Mix representations and show selected sidechains |
| `G` | Open species / atom selections |
| `f` | Analyse the selected chain's interface |
| `I` | Show interaction lines |

[Representation layers and selection completion](docs/LAYERS.md) combine cartoons,
translucent surfaces and residue detail, with element or single-colour styling.

[Rendering controls](docs/RENDERING.md) include matte material presets, named
custom materials, Low/Medium/High mesh detail, separate cartoon widths and translucent surfaces.
Use Ctrl+D to duplicate groups, layers and materials. Enter edits groups/layers or a material parameter.
The colour menu supports `c`/`v` to copy/paste a colour between targets.
Entity and layer colours share RGB sliders, a live swatch, a 2D HSV map and a
searchable palette of 158 named colours. E also offers all 182 Matplotlib colour
maps, including reversed versions. See [Choosing colours](docs/COLOURS.md).
Saved views (`S`) support Ctrl+D to duplicate a version without loading it.

[Selections](docs/SELECTIONS.md) include `resname`, atom numbers, chain/segment
IDs, boolean combinations and periodic distance queries. Distances default to
ångströms; explicit `nm` is accepted.

```text
resname POPC
chainID A and not name H*
water and within 5 of (protein)
resname NA CL and within 0.5 nm of (protein)
```

## Screenshots and recordings

Export the current view as a high-resolution PNG, optionally with a transparent
background. Choose the text/pixel look of the viewport or the smooth renderer.
In export forms, Up/Down selects a field and Left/Right changes its value. Record rotations or trajectory playback as GIF; MP4 uses optional
FFmpeg. Files are saved on the machine running the viewer.
[Automatically download exports to a local folder](docs/EXPORTS.md).

| Key | Action |
| --- | --- |
| `H` | Open screenshot export |
| `W` | Choose viewport / pixel recording |
| `V` | Choose Terminal view / Smooth render, then record; press again to stop |
| `D` | Export settings / change the local download folder |
| Ctrl+G | Open controls grouped by task; Ctrl+F searches the guide |
| Ctrl+C | Quit |

[See the feature gallery and complete controls →](docs/FEATURES.md)

## Why the custom font?

Unicode defines which Braille dots are present; the terminal font determines
their spacing. Many fonts leave a visible gap between text rows. Our original
geometric font spaces dots uniformly across cell boundaries, removing those
horizontal gaps. It is optional; blocks and pixel graphics provide alternatives.

The setup packages the font and can switch it temporarily while viewing. From a checkout on
**the computer displaying the terminal**, run once:

```sh
python3 scripts/install.py --terminal-only
```

Then keep using `pv` normally inside your existing HPC SSH session.
The helper keeps the custom font throughout the viewer, including all renderers
and menus. The previous font returns when the viewer exits.
The viewer also adapts to terminal resizing and font-size changes while paused.
macOS Terminal uses per-tab changes; GNOME Console uses its application-wide font
setting. Other terminals can select the bundled font manually.
[Setup, dependencies and limitations](docs/TERMINAL_FONT.md).

For denser dots at the same text size, press **m** once from Braille for
**FineDots** (3×5 positions per character). Update the local terminal font helper
first; it uses the matching font while preserving the original text glyphs.

## Further documentation

- [Feature gallery and grouped controls](docs/FEATURES.md)
- [Export styles, folders and automatic downloads](docs/EXPORTS.md)
- [Selections, distance units and periodic analysis](docs/SELECTIONS.md)
- [Trajectory setup, PBC and topology requirements](TRAJECTORY.md)
- [Linux/macOS installation and recording](docs/LINUX.md)
- [Performance and benchmarks](docs/PERFORMANCE.md)
- [Architecture and coordinate invariants](docs/ARCHITECTURE.md)
- [Comparison with upstream ProteinView](docs/UPSTREAM_COMPARISON.md)

Full topologies must match trajectory atom count/order. Continuous reconstruction
assumes less than half a fractional cell of molecular motion between saved frames.
Interface interaction labels are distance/element heuristics; contacts are not
binding affinities. See the linked documentation for scientific limits.

## Credits and licence

Based on [ProteinView](https://github.com/001TMF/ProteinView) by Tristan Farmer.
Upstream history and the [MIT licence](LICENSE) are preserved. ProteinView-light adds
GROMACS trajectory playback, PBC-aware selections/analysis, recording and terminal
appearance tools. The geometric font is constructed from original project shapes.

Tube, Cartoon (helix cylinders), NewCartoon (ribbons), and optional silhouette outlines are described in [Rendering styles](docs/RENDERING_STYLES.md).

Public archive downloads and full-turn GIF export: [Downloads and rotations](docs/DOWNLOADS_AND_ROTATIONS.md).
Optional rolling session backup and `pv --backup`: [Session backup](docs/SESSION_BACKUP.md).
