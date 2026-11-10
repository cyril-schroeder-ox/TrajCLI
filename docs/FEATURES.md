# Feature gallery

[Guide index](README.md) · [Getting started](GETTING_STARTED.md) · [All controls](KEYBOARD.md) · [All images and videos](GALLERY.md)

ProteinView combines a trajectory reader with a software molecular renderer.
Representation, colour, material and terminal display are independent choices.
Images use bundled public structures; [provenance and generation](../assets/showcase/SOURCES.md).

## Dots, blocks or native pixels

![Haemoglobin across terminal renderers and pixel output](../assets/showcase/renderers.png)

Braille works over ordinary SSH. FineDots adds 3 × 5 independently addressable
positions per cell with the optional project font. Octant, Quadrant and ASCII
provide alternatives. Native Kitty/Sixel/iTerm2 graphics are detected at startup;
Ctrl+P switches to pixels where supported. [Terminal setup](TERMINAL_FONT.md).

The captures below use **ProteinView 0.8.16**, with the current geometric font
and controls. Click an image to inspect it at full size.

## Molecular property colours

![Hydrophobicity, residue charge and approximate potential](../assets/showcase/properties.png)

Colour by Kyte–Doolittle hydrophobicity, formal residue charge, or a calculated
Coulombic field. Potential labels distinguish topology partial charges from a
formal-charge approximation. [Methods and assumptions](PROPERTIES.md).

## Molecular representations

![NewCartoon, Cartoon, Tube, backbone, wireframe and surface at High quality](../assets/showcase/representations.png)

The base view offers NewCartoon ribbons, Cartoon helix cylinders, Tube,
backbone, wireframe and a Gaussian surface. Layers add independent styles,
including atom spheres, ball-and-stick and selected sidechains.
[Representation geometry](RENDERING_STYLES.md) · [Layers](LAYERS.md).

![A translucent Gaussian envelope around ubiquitin](../assets/showcase/surface-pixels.png)

Materials and geometry controls include Low/Medium/High mesh quality, opacity,
cartoon widths, atom/ion radii and bond widths. Silhouettes follow boundaries
and depth discontinuities; flat colours remove lighting and depth tint.
[Materials and sizes](RENDERING.md).

## Orientation and system axes

![System axes in the live viewer](../assets/showcase/axes-terminal.png)

**u/i** roll left/right; the adjacent **j/k** roll forward/backward relative to
the screen. **Ctrl+A** shows the red/yellow/blue XYZ triad; **D** places it at any
edge or corner. Labels distinguish axes independently of colour. **Ctrl+C**
offers Save backup / Quit / Cancel; **Ctrl+X** exits immediately.

## DNA, RNA and atomic detail

![Eight nucleotide depictions](../assets/showcase/nucleotides.png)

**N** offers Plain, Filled, Slab, Tube/Slab, Tube/Ellipsoid, Tube/Muffler,
Ladder and Stubs. **E → Nucleotide** colours A red, T/U blue, G green and C
yellow. Each layer can choose its own nucleotide style. Ball-and-stick and
spheres also resolve small ligands. [DNA/RNA and atoms](NUCLEOTIDES.md).

## Colours and glow

Use RGB sliders, a live swatch, exact hex, a 2D HSV map or 158 searchable named
colours. Apply 182 Matplotlib maps to chain IDs, sequence position, B-factor or
pLDDT. Per-entity, residue and layer overrides remain available. [Colours](COLOURS.md).

![RGB sliders, live swatch and two-dimensional HSV map](../assets/showcase/colour-picker.png)

The Neon material adds a luminous core and a soft coloured halo. Glow strength
can be adjusted on any material, independently per target or layer. Pixel
exports retain smooth halos and transparent alpha; text views approximate the
effect with coloured samples. [Neon glow](GLOW.md).

![Cyan ubiquitin with Matte and Neon materials](../assets/showcase/glow.png)

![Independent property colouring in one scene](../assets/showcase/independent-properties.png)

Layers choose colour properties independently: chain A can show hydrophobicity
while chain B shows electrostatic potential. Explicit hex overrides and inherited
materials remain available. Saved views preserve these settings.

## Structures, trajectories and selections

**Ctrl+O** opens local files or archive IDs, or appends trajectories to the
current topology. Start empty, load topology alone, or sample every Nth source
frame. Replacing a system offers Save backup / Discard / Cancel. Batches and recursive wildcards are reviewed in order before
loading, with background progress and cancellation. [Loading inputs](INPUTS.md).

```sh
pv --fetch 1UBQ --local             # RCSB PDB
pv --fetch P69905 --local           # AlphaFold DB; pLDDT colours
pv topology.tpr trajectory.xtc --local
```

The reader supports forward/reverse playback, looping, displayed 1-based seek,
frame stride, PBC reconstruction and optional alignment. Full trajectories stay
on the viewer host. [Trajectory guide](../TRAJECTORY.md) · [Public structures](DOWNLOADS.md).

Groups expose original topology identities and periodic distance expressions.
Custom memberships are frozen by default; the Recompute checkbox enables
per-frame evaluation. Groups and representation layers can be copied, renamed
and edited. [Selections](SELECTIONS.md) · [Layers](LAYERS.md).

![Selection groups with a separate Recompute checkbox column](../assets/showcase/selections.png)

![Periodic cell overlay](../assets/showcase/periodic-box.png)

The cell follows the trajectory. Contacts and interaction lines use the current
cell where available; interaction labels are geometric heuristics, not affinity
measurements. [Coordinate invariants](ARCHITECTURE.md).

![DNA and histone chains in the nucleosome core particle, rendered as tubes](../assets/showcase/nucleosome.png)

![AlphaFold TNFAIP8L3 model coloured by pLDDT confidence](../assets/showcase/plddt.png)

## Saved views and exports

Saved views retain camera orientation, exact frame, groups, colours, materials,
representations and file references. Apply settings to another loaded system or
reopen the original inputs. An optional five-minute rolling backup overwrites
one latest recovery file. [Saved views](VIEWS.md) · [Backup](SESSION_BACKUP.md).

![A full-turn ubiquitin recording](../assets/showcase/rotation.gif)

Export PNG or record GIF/MP4. One-full-turn capture freezes the scene, samples
the complete rotation without a duplicate endpoint and leaves the live camera
unchanged. The local companion can download completed exports automatically.
[Exports](EXPORTS.md) · [Seamless rotations](ROTATIONS.md).

## Discoverable controls

Ctrl+G opens a task-based guide with AlphaFold/RCSB examples, selection help,
materials, saved views and exports. Ctrl+F searches all content and active
bindings; Left/Right jumps sections. Menus separate related fields with blank
lines and use shared navigation. English and Swiss German profiles are built in.
[Keyboard reference](KEYBOARD.md).

![The searchable in-app guide finding AlphaFold download commands](../assets/showcase/guide-search.png)
