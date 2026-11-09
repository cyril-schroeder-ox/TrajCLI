# Getting started

[Guide index](README.md) · [Install](LINUX.md) · [Controls](KEYBOARD.md)

## Open a structure

```sh
pv structure.pdb --local
pv structure.cif --local
```

The viewer starts with **NewCartoon** in **Braille**. A valid periodic cell is
shown automatically. Space controls trajectory playback; a static model can
still rotate. Esc closes a menu; Ctrl+C quits from anywhere.

## Download a public model

```sh
pv --fetch P69905 --local          # AlphaFold DB: UniProt accession
pv --fetch AF-P69905-F1 --local    # AlphaFold DB: exact entry / fragment
pv --fetch 1UBQ --local            # RCSB PDB: PDB ID
```

AlphaFold downloads start in pLDDT confidence colours. RCSB downloads start in
chain colours. These commands open a new viewer from the shell; there is no
in-session structure-download dialog. [Download details](DOWNLOADS.md).

## Open a trajectory

```sh
pv topology.tpr trajectory.xtc --local
pv topology.tpr trajectory.xtc --local --align 'protein and name CA'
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
well as shortcuts. Left/Right jumps between guide sections.

| Key | What to change |
| --- | --- |
| v | Base molecular representation |
| m | Text renderer; Braille, FineDots, octants, blocks or ASCII |
| Ctrl+P | Native pixel graphics, when detected in your terminal |
| E | RGB / hex / named colours, 2D colour picker and Matplotlib maps |
| M | Materials, glow, atom / ion radii, bond widths and mesh quality |
| G | Atom groups and selection expressions |
| L | Independent representation layers |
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
minutes initially. Restore it with `pv --backup --local`. The feature starts
off for new installations. [Backup details](SESSION_BACKUP.md).

**H** exports a PNG. **V** records live playback or renders a seamless full
turn; choose Terminal view or Smooth render. GIF needs no extra encoder; MP4
uses optional FFmpeg. [Exports](EXPORTS.md) · [Seamless turns](ROTATIONS.md).
