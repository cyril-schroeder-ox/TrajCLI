# Getting started

[Guide index](README.md) · [Install](LINUX.md) · [Controls](KEYBOARD.md)

## Open a structure

```sh
trajcli --local                     # start empty; Ctrl+O opens a molecule
trajcli structure.pdb --local        # topology only
trajcli structure.cif --local
```

The viewer starts with **NewCartoon** in **Braille**. A valid periodic cell is
shown automatically. Space controls trajectory playback; a static model can
still rotate. Esc returns one menu level at a time, then closes the root menu;
Ctrl+C offers Save backup / Quit / Cancel; Ctrl+X exits immediately.

## Move around

Arrows pitch/yaw; **Shift+Left/Right** roll. **Ctrl+B** switches all rotation
controls between fixed screen axes (the default) and moving molecule axes.
The status bar shows the chosen frame; switching it keeps the current pose.
Ctrl+A shows the
red/yellow/blue XYZ triad; D places it at any edge or corner.
w/s/a/d pan; O centres and fits. Zoom with +/− on the English
layout or y/x on Swiss German. **Ctrl+G** opens a short topic list: choose with
Up/Down, Enter for details, Esc to go back. **Ctrl+F** finds features and controls.
Each Escape returns to the immediate parent: for example, a material value
returns to its editor, then to Materials by group, then to the viewer. The parent
keeps its selected row. Coordinate export returns to the PNG menu that opened it.

## Download a public model

```sh
trajcli --fetch P69905 --local          # AlphaFold DB: UniProt accession
trajcli --fetch AF-P69905-F1 --local    # AlphaFold DB: exact entry / fragment
trajcli --fetch 1UBQ --local            # RCSB PDB: PDB ID
```

AlphaFold downloads start in pLDDT confidence colours. RCSB downloads start in
chain colours. Inside the viewer, **Ctrl+O** accepts these same identifiers in the topology
field. Review the resolved source, then press Enter to replace the current system. [Download details](DOWNLOADS.md).

## Open a trajectory

```sh
trajcli topology.tpr trajectory.xtc --local
trajcli topology.tpr trajectory.xtc --local --align 'protein and name CA'
trajcli topology.tpr trajectory.xtc --local --load-stride 5
```

The full topology must match the trajectory's atom count and order. For TPR,
use the installed MDAnalysis environment and GROMACS described in the
[trajectory guide](../TRAJECTORY.md). The reader runs beside the trajectory;
large simulation files stay on that machine.

On an HPC, omit `--local` to let the launcher request a Slurm CPU allocation or
reuse your existing allocation. `--local` runs on the current host; use it where
interactive execution is permitted. `--plan` shows the launch command without
opening the viewer or downloading a structure.

## Find and change things

Press **Ctrl+G**, then **Ctrl+F** and type `alphafold`, `glow`, `radius`,
`backup` or another feature. The guide includes commands and explanations as
well as shortcuts. Enter opens the matching topic; Esc goes back.

| Key | What to change |
| --- | --- |
| v | Base molecular representation |
| m | Text renderer; Braille, FineDots, Octant, Quadrant, shaded or ASCII |
| Ctrl+P | Native pixel graphics, when detected in your terminal |
| E | RGB / hex / named colours, 2D colour picker and Matplotlib maps |
| M | Materials, glow, atom / ion radii, bond widths and mesh quality |
| G | Atom groups and selection expressions |
| L | Independent representation layers and colour properties |
| N | Eight DNA/RNA nucleotide styles |
| b / U | Silhouettes / flat colours |
| O | Centre and fit the visible scene |

Arrows navigate fields and change values; lists wrap. Tab completes selection
expressions. Ctrl+D duplicates groups, layers or materials. English and Swiss
German keyboard profiles are available in D; the guide shows your current keys.

## Keep and export your work

**S → Ctrl+N** saves a compressed view with the exact camera, frame, groups,
representations, colours and materials. **S → Ctrl+O** loads it. **a** applies
its settings to the current inputs/frame. Trajectory data are referenced rather
than copied into the view file. [Saved views](VIEWS.md).

Enable **D → Automatic backup** to overwrite one latest backup every five
minutes initially. Restore it with `trajcli --backup --local`. The feature starts
off for new installations. [Backup details](SESSION_BACKUP.md).

**H** exports a PNG. **V** records live playback or renders a seamless full
turn; choose Terminal view or Smooth render. GIF needs no extra encoder; MP4
uses optional FFmpeg. [Exports](EXPORTS.md) · [Seamless turns](ROTATIONS.md).

## Add more frames or replace the system

Use **Ctrl+O**. Choose Append trajectories to retain the topology and view, or
Replace system to open another molecule. Enter a path or wildcard pattern, then
review the numbered file order before confirming. Loading runs in the background;
Esc cancels. [Multiple trajectories and wildcard details](INPUTS.md).

## Upgrading from ProteinView-light

Use `trajcli` for new launches. Existing `.pvstate.json` and `.pvstate.json.gz`
views remain compatible. TrajCLI reuses existing `proteinview` preference, state,
view and export directories when the corresponding new directory is absent;
new installations use `trajcli` directories. Files are not moved or rewritten.
`TRAJCLI_*` environment variables take precedence over their `PROTEINVIEW_*`
predecessors. Existing reduced-coordinate caches retain their versioned namespace.
Original ProteinView credits and historical benchmark records are preserved.
