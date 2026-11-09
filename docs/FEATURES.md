# Feature gallery and controls

All images below come from ProteinView-light and the bundled example structures.
Text captures decode real terminal output using the recorder's geometric
glyphs, with system-font fallback for UI symbols. They are not screenshots of a
specific desktop terminal.
[Structure provenance and image generation](../assets/showcase/SOURCES.md).
[Rebuild the gallery](../scripts/build_showcase.py) with Pillow and pyte.

Uppercase shortcuts mean Shift plus the letter. Press Ctrl+G in the viewer for your
current bindings; the tables below show defaults. Each command has its own row.

## Playback

XTC playback supports forward/reverse, looping, seeking and frame strides.
The reader streams/indexes frames; simulation files stay on the host running `pv`.

| Key | Action |
| --- | --- |
| Space | Play / pause |
| `F` | Play forward |
| `R` | Play backward |
| `Ctrl+L` | Toggle loop / stop at the end |
| comma | Previous frame |
| period | Next frame |
| Page Up | Back ten frames |
| Page Down | Forward ten frames |
| Home | First frame |
| End | Last frame |
| `t` | Go to a frame |

### Speed and alignment

| Key | Action |
| --- | --- |
| `1` | Decrease playback speed |
| `2` | Increase playback speed |
| `0` | Stop playback |
| `Ctrl+T` | Enter a frame stride |
| `3` | Halve the stride |
| `4` | Double the stride |
| `A` | Toggle alignment when available |

Speed is bounded from 0 to 10. Ten is the fastest available. Stride displays every n-th saved frame; intermediate PBC
states are still tracked. Camera motion is independent of trajectory playback.

```sh
pv topology.tpr trajectory.xtc --speed 8
pv topology.tpr trajectory.xtc --stride 4
pv topology.tpr trajectory.xtc --reverse
pv topology.tpr trajectory.xtc --no-loop
pv topology.tpr trajectory.xtc --align 'protein and name CA'
```

## Continuous rotation

![Ubiquitin rotating in Braille, recorded by ProteinView](../assets/showcase/rotation.gif)

| Key | Action |
| --- | --- |
| `X` | Toggle forward X rotation |
| `Y` | Toggle forward Y rotation |
| `Z` | Toggle forward Z rotation |
| `7` | Toggle reverse X rotation |
| `8` | Toggle reverse Y rotation |
| `9` | Toggle reverse Z rotation |
| `5` | Halve rotation speed |
| `6` | Double rotation speed |
| `z` | Stop all rotations, keeping the current view |

Pressing a direction key again stops that axis. Axes can be combined. Rotation
works on static structures and paused trajectories; it transforms the camera
without interpolating atomic coordinates.

## Camera framing and orientation

| Key | Action |
| --- | --- |
| `O` | Centre the geometry of all visible atoms and fit |
| `P` | Follow that geometry centre during playback |
| Left mouse drag | Rotate the molecular view |
| Right / middle mouse drag | Pan |
| Mouse wheel | Zoom |
| `Q` | Toggle mouse capture |
| Ctrl+R | Reset / fit and stop rotations |
| `+` | Zoom in |
| `-` | Zoom out |
| `o` | Switch orthographic / perspective projection |
| Left arrow | Rotate left |
| Right arrow | Rotate right |
| Up arrow | Rotate up |
| Down arrow | Rotate down |
| `u` | Roll left |
| `i` | Roll right |
| `w` | Pan up |
| `s` | Pan down |
| `a` | Pan left |
| `d` | Pan right |

Panning releases geometry-centre tracking. Centring changes the camera target,
not the molecular coordinates. Adding species and toggling the box preserve the
camera until you explicitly fit.

## Representations and renderers

![Cartoon, backbone, wireframe and surface representations of ubiquitin](../assets/showcase/representations.png)

![Braille, octants, blocks, ASCII, the legacy HD alias and pixel output](../assets/showcase/renderers.png)

| Key | Action |
| --- | --- |
| `v` | Cycle cartoon / wireframe / surface / backbone |
| `M` | Materials, cartoon widths and surface settings |
| `L` | Representation layers and selected sidechains |
| `m` | Cycle text renderers |
| `Ctrl+P` | Toggle native pixel graphics |
| `c` | Cycle colour scheme |
| `C` | Cycle chain palette |
| `g` | Show / hide ligands |
| `J` | Show / hide hydrogen atoms |
| `[` | Select previous chain |
| `]` | Select next chain |

```sh
pv structure.pdb --mode cartoon
pv structure.pdb --mode backbone
pv structure.pdb --mode wireframe
pv structure.pdb --mode surface --surface-opacity 0.35
pv structure.pdb --render braille
pv structure.pdb --render octant
pv structure.pdb --render blocks
pv structure.pdb --render ascii
pv structure.pdb --render halfblock
pv structure.pdb --fullhd
```

[Materials, cartoon widths and Gaussian surfaces](RENDERING.md) have live
controls, named material copies and opacity in smooth/text exports.

The legacy `--hd` / `--render halfblock` option currently uses the same shaded
Braille path, so those two gallery panels match. Text modes work over ordinary SSH. Braille/octants benefit from the bundled font;
[automatic terminal setup](TERMINAL_FONT.md) supports macOS Terminal and GNOME
Console. On macOS/Linux, startup automatically queries graphics support and cell size,
including over SSH. Braille stays the default. **Ctrl+P** switches to native
pixels when available; `--fullhd` optionally starts there. A silent/unsupported
terminal keeps its text view, with a notice when pixels are requested.
The query has a one-second deadline, preserves early keyboard input and leaves
no background reader. Kitty, Sixel and iTerm2 replies are recognized directly,
without requiring the client’s environment variables to be forwarded over SSH.
Native pixels need a supported terminal graphics protocol. The sixth
panel above is a FullHD PNG export, which also works headlessly.

Wireframe bonds now use a thinner default stroke. `--bond-scale 0.8` is the
default; use values from 0.1 to 3.0 to adjust it. Atom spheres retain their size.
Hydrogens are hidden initially; `J` toggles them or `--hydrogens` starts with them
shown. This includes D/T isotopes and affects display only. It does not add atoms
missing from your structure or current selection.

### DNA / RNA and confidence colours

![Nucleosome, with DNA and histone chains in distinct colours](../assets/showcase/nucleosome.png)

*1AOI: nucleosome. Protein and nucleic-acid geometry are rendered together.*

![AlphaFold model coloured by pLDDT](../assets/showcase/plddt.png)

*Bundled AlphaFold2 TNFAIP8L3 model (A0A494C051), coloured by pLDDT. These are confidence values, not
experimental validation.*

```sh
pv examples/1AOI.pdb --color chain
pv examples/1RNA.pdb --color element
pv examples/ATab_TNFa.pdb --color plddt
pv structure.pdb --color bfactor
```

## Colour picker

![Live entity and background colour menu](../assets/showcase/colours.png)

| Key | Action |
| --- | --- |
| `E` | Open / close colours |
| Up arrow | Previous entity |
| Down arrow | Next entity |
| Enter | Edit the selected hex code / keep the edit |
| `Shift+R` | Give the selected group / background a random colour |
| `Ctrl+R` | Restore the selected default |
| Escape | Cancel the current edit / close the menu |

Valid `#RRGGBB` values update the swatch and scene live. Background, chains,
ligand types and visible ion species can be edited. `--truecolor` preserves RGB;
the default text palette approximates colours with ANSI-256.

## Species and atom selections

![Topology groups and custom selection entry](../assets/showcase/selections.png)

| Key | Action |
| --- | --- |
| `G` | Open / close selections |
| Up arrow | Previous group |
| Down arrow | Next group |
| Enter | Open New selection or edit a group |
| Space | Show/hide a group |
| Ctrl+N | Open a new custom-selection form |
| Up / Down | Next / previous field |
| Tab | Complete an expression |
| Left / Right | Choose replace / add / remove on the Operation field |
| Escape | Cancel / close |

```text
resname POPC
resname NA CL
chainID A
segid PROA
moltype Protein_A
bynum 1:100
index 0:99
(protein or resname LIG) and not name H*
water and within 5 of (protein)
resname POPC and within 0.5 nm of (protein)
```

Distances default to **ångströms**. Spatial selections use the current periodic
cell, including triclinic boxes, and retain the selected atom set until reapplied.
See [selection syntax, dependencies and PBC behaviour](SELECTIONS.md).

## Periodic box and interface analysis

![Periodic cell overlay around ubiquitin](../assets/showcase/periodic-box.png)

| Key | Action |
| --- | --- |
| `B` | Show / hide the periodic box without fitting |
| `f` | Toggle interface analysis for the selected chain |
| `I` | Request interface interaction lines |

![Interface analysis with interaction overlays](../assets/showcase/interactions.png)

Analyses pause trajectory playback and use the current frame's periodic cell.
Contact, ligand-pocket and closest-pair distances use the same periodic metric;
interaction lines join nearest periodic images. Static CRYST1/mmCIF cell metadata
is honoured even with the box hidden. This implements translational PBC, not
crystallographic space-group neighbours. Interaction labels remain inherited
distance/element heuristics without angular or protonation validation.

## Screenshots and recording

![Transparent high-resolution ubiquitin PNG](../assets/showcase/transparent.png)

| Key | Action |
| --- | --- |
| `H` | Open current-view PNG export |
| Up / Down | Next / previous export field |
| Left / Right | Change resolution, appearance, quality or transparency |
| Ctrl+Q | Cycle mesh quality in every window |
| `W` | Optional shortcut to change the recording default |
| Space | Toggle the focused export choice |
| Enter | Save to the entered path |
| `V` | Open recording options / stop an active recording |

Screenshots offer 1920×1080, 2560×1440 and 3840×2160. Transparent export converts
white/light-grey geometry to black for visibility on a light page. GIF recording
is built in; MP4 needs FFmpeg. Stopping a recording prompts for its path/name.
Existing files prompt **Replace? Yes / No**; No is the default. Recording captures the viewport without menus;
text recordings include the bundled glyphs without needing font installation.

```sh
pv structure.pdb --snapshot figure.png
pv structure.pdb --snapshot figure.png --snapshot-width 3840 --snapshot-height 2160
pv structure.pdb --snapshot figure.png --snapshot-transparent
```

All files are saved on the host running the viewer, including over SSH.
[Export styles, folders and automatic local downloads](EXPORTS.md).

## Help and custom controls

| Key | Action |
| --- | --- |
| Ctrl+G | Open controls grouped by task |
| Up arrow | Scroll help up |
| Down arrow | Scroll help down |
| Page Up | Scroll help up a page |
| Page Down | Scroll help down a page |
| Escape | Close help |
| Ctrl+C | Quit |

```sh
pv structure.pdb --bind zoom_in=y
pv structure.pdb --bind zoom_out=x
```

Persistent bindings live in `~/.config/proteinview/keys.json`, on the machine
running `pv`. See the [example configuration](../config/keys.example.json).

[Per-group representations, sidechains and completion](LAYERS.md) share the
normal viewing and export paths. Playback status is centred above the viewport.
Braille and UI text share the terminal character grid; text-only font scaling is
not available. Terminal zoom changes both, and the viewer adapts its layout.
