# ProteinView-light

**Molecular structures and trajectories, directly in your terminal.**
Explore protein, DNA/RNA, ligands and ions over SSH while large simulation files
stay on the machine that holds them.

[Get started](docs/GETTING_STARTED.md) · [Install](docs/LINUX.md) · [AlphaFold / RCSB](docs/DOWNLOADS.md) · [User guide](docs/README.md) · [Keyboard reference](docs/KEYBOARD.md) · [All images and videos](docs/GALLERY.md)

![Haemoglobin in FineDots with NewCartoon ribbons and chain colours](assets/showcase/terminal.png)

- **Structures or trajectories:** local PDB/mmCIF, GROMACS TPR/XTC, or public
  models fetched from AlphaFold DB and RCSB PDB. Open new files or append
  trajectories during a session with **Ctrl+O**.
- **Choose the look:** Tube, Cartoon, NewCartoon, backbone, wireframe and
  Gaussian surfaces, with independent representation layers.
- **Choose the detail:** SSH-safe Braille, denser FineDots, Octant, Quadrant,
  ASCII, or native pixels when your terminal supports them.
- **Style it:** RGB sliders, 2D colour picking, 158 named colours, 182 Matplotlib
  maps, group materials, adjustable atom radii, silhouettes, flat shading and neon glow.
- **Map molecular properties:** hydrophobicity, residue charge and Coulombic potential
  with explicit charge provenance. [Property colours](docs/PROPERTIES.md).
- **Keep your work:** compressed saved views, reusable settings, custom material
  libraries and an optional rolling session backup.
- **Share it:** PNG, GIF and optional MP4, including seamless full-turn rotations
  and automatic export downloads through the local companion.

![High-quality ubiquitin render: Matte and Neon glow](assets/showcase/glow.png)

## Open something

```sh
# Start empty, or open your files
pv --local
pv structure.pdb --local
pv topology.tpr trajectory.xtc --local

# Public models: UniProt accession → AlphaFold DB; PDB ID → RCSB
pv --fetch P69905 --local
pv --fetch 1UBQ --local
```

AlphaFold downloads start in **pLDDT confidence colours**; RCSB downloads start in
chain colours. [Download and confidence details](docs/DOWNLOADS.md).

The viewer starts with **NewCartoon in Braille** and shows a valid periodic cell
automatically. **Ctrl+G** opens the task-based guide from any window;
**Ctrl+F** searches features, commands and your current shortcuts.
Choose a topic with **Up/Down**, then **Enter** for details. **Esc** goes back;
**Left/Right** moves between detailed topics.

## Install

[Download the latest installer bundle](https://github.com/cyril-schroeder-ox/ProteinView-light/releases/latest),
choose **aarch64-apple-darwin** for Apple Silicon macOS or
**x86_64-unknown-linux-gnu** for Linux x86-64, and extract it. In that folder run:

```sh
sh install.sh
```

No preinstalled Rust, Python or Git is needed. The bundle includes the executable;
it works with private repositories too—sign in to GitHub to download it.

It installs a checksum-verified executable, a private Python 3.12 when needed,
trajectory support and the optional MP4 encoder for your account, without sudo.
`--minimal` omits trajectory/video packages; `--terminal-only` sets up a local
terminal for use with a remote viewer. `--source` builds locally and installs
Rust if missing (a C linker is still required for source builds).

Open a new terminal after installation. The installer creates `pv` and preserves
existing commands; use `--no-short-name` if that name is already taken.
[Linux/macOS installation and optional FFmpeg](docs/LINUX.md).

On Slurm, the launcher requests a CPU allocation or reuses your existing one.
`--local` runs directly on the current host; use it where permitted.
`--plan` prints the launch plan without opening a viewer or downloading a model.
Thread counts respect the existing CPU allocation.

## Build your view

Molecular representation and terminal renderer are independent: changing from
NewCartoon to Tube keeps the camera, and changing Braille to pixels keeps the
molecular representation. [Styles and silhouettes](docs/RENDERING_STYLES.md).

![The same haemoglobin in text renderers and pixel output](assets/showcase/renderers.png)

| Window / key | What it does |
| --- | --- |
| **Ctrl+O** — Open | Replace the molecule from local files / archive IDs, or append trajectories after reviewing their order |
| **G** — Groups | Load species; create, edit and duplicate selections; freeze membership or recompute each frame |
| **L** — Layers | Combine representations with independent colours, materials, opacity and sizes |
| **N** — Nucleotides | Eight DNA/RNA styles; atom-level, slab, ellipsoid, ladder and stubs |
| **M** — Materials | Assign materials by group or layer; create presets; adjust shading, glow, atom sizes and geometry |
| **E** — Colours | Property schemes, RGB sliders, hex, live swatches, 2D HSV picker, named colours and Matplotlib maps |
| **S** — Saved views | Save/load the exact view, apply settings to other data, or reopen referenced files |
| **H / V** — Exports | PNG images, live recordings or seamless full-turn GIF/MP4 |
| **D** — Settings | Local export downloads, mouse, keyboard layout, outlines and automatic backup |

**v** cycles representations; **m** cycles text renderers. **Ctrl+P** uses native
pixels when detected. **b** toggles silhouette borders; **U** toggles flat colours.
**Ctrl+Q** changes mesh quality independently of output resolution.

Arrows navigate fields and change choices. Lists wrap. **Tab** completes selection
expressions. **Ctrl+D** duplicates groups, layers, materials or saved views.
**Esc** cancels/closes; **Ctrl+C** offers Save backup / Quit / Cancel; **Ctrl+X** exits immediately. English and Swiss German
keyboard profiles are available; the in-app guide shows your actual bindings.
[Full controls](docs/KEYBOARD.md).

**u/i** roll left/right; **j/k** roll forward/backward around the screen horizontal
axis. **Ctrl+A** toggles labelled red/yellow/blue system axes; **D** changes their
edge/corner placement. [Full controls](docs/KEYBOARD.md).

## Explore trajectories

Space plays/pauses. F/R chooses forward/reverse; Ctrl+L toggles looping. Use t to
seek a **displayed, 1-based frame number**, and Ctrl+T to choose a frame stride.
Continuous PBC reconstruction and optional alignment share one coordinate frame.

```sh
pv topology.tpr trajectory.xtc --local --speed 8 --stride 4
pv topology.tpr trajectory.xtc --local --align 'protein and name CA'

# Review naturally sorted matches before loading; quote patterns for pv to expand
pv topology.tpr 'replicate_*/production*.xtc' --local
pv topology.tpr '**/*.xtc' --local
```

Multiple trajectories appear on one frame timeline. The header shows the active
file and its frame number; **Ctrl+O → Append trajectories** adds more in the
background, with progress and cancellation. [Loading and file order](docs/INPUTS.md).

The full topology must match trajectory atom count/order. Continuous
reconstruction assumes less than half a fractional cell of molecular motion
between saved frames. [Trajectory and PBC guide](TRAJECTORY.md).

## Save, recover and share

**S → Ctrl+N** saves the camera/orientation, frame, representations, groups,
colours, materials and input paths in a compressed view file. Trajectories are
referenced rather than copied. **S → Ctrl+O** loads a view; **a** applies its
settings to the current inputs/frame. [Saved visualizations](docs/VIEWS.md).

```sh
pv --load-state proteinview-views/overview.pvstate.json.gz --local
pv topology.tpr trajectory.xtc --apply-state proteinview-views/overview.pvstate.json.gz --local
pv --backup --local
```

Enable **D → Automatic backup** for one overwritten latest backup, initially
every five minutes. It starts off for new installations.
[Session recovery](docs/SESSION_BACKUP.md).

**H** exports PNG. **V → Capture: One full turn** makes a seamless rotation
without moving the live camera. Choose Terminal view to keep the viewport look,
or Smooth render for molecular pixels. GIF works without an external encoder;
MP4 uses optional FFmpeg. [Exports](docs/EXPORTS.md) · [Rotation movies](docs/ROTATIONS.md).

## Dense dots and native pixels

The optional geometric font removes gaps between character rows and adds
FineDots: **15 independently addressable positions per cell (3 × 5)**. It keeps
ordinary UI text readable and restores the previous terminal font on exit.
On the computer displaying your terminal, run:

```sh
python3 scripts/install.py --terminal-only
```

Then keep using `pv` in your existing SSH session. Native pixel graphics are
automatically detected for Kitty, Sixel and iTerm2-compatible terminals. Ordinary
SSH terminals keep the text path. [Font/helper setup and terminal limits](docs/TERMINAL_FONT.md).

## Find the right page

[Complete guide index](docs/README.md) · [Feature gallery](docs/FEATURES.md)

| Topic | Documentation |
| --- | --- |
| Open/append files and recursive wildcards | [Loading inputs](docs/INPUTS.md) |
| Public structures and pLDDT | [AlphaFold / RCSB downloads](docs/DOWNLOADS.md) |
| RGB, named palettes and Matplotlib | [Colours](docs/COLOURS.md) |
| Soft luminous halos | [Neon glow](docs/GLOW.md) |
| Selection syntax / periodic distances | [Selections](docs/SELECTIONS.md) |
| DNA/RNA styles and atomic ligands | [Nucleotides and atoms](docs/NUCLEOTIDES.md) |
| Multiple representations / copies | [Layers](docs/LAYERS.md) |
| Materials / geometry / quality | [Rendering](docs/RENDERING.md) |
| Runtime cost | [Performance and memory](docs/PERFORMANCE.md) |
| Implementation | [Architecture](docs/ARCHITECTURE.md) · [Upstream comparison](docs/UPSTREAM_COMPARISON.md) |

## Credits and licence

Based on [ProteinView](https://github.com/001TMF/ProteinView) by Tristan Farmer.
Upstream history and the [MIT licence](LICENSE) are preserved. Example images use
public structures; see [gallery provenance](assets/showcase/SOURCES.md).
Matplotlib colour tables retain their [upstream attribution and licence](assets/colours/README.md).
