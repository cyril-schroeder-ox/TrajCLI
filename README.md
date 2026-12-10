# TrajCLI

<p align="center"><img src="assets/trajcli-wordmark.svg" alt="TrajCLI — molecular structures and trajectories in your terminal" width="620"></p>

**Explore molecular structures and trajectories in your terminal.**
View proteins, DNA/RNA, ligands and ions locally or over SSH, with simulation
files staying on the machine that holds them.

[Install](#install) · [Get started](docs/GETTING_STARTED.md) · [User guide](docs/README.md) · [Gallery](docs/GALLERY.md) · [All shortcuts](docs/KEYBOARD.md) · [All functionalities](docs/FEATURES.md)

![Haemoglobin in the live terminal viewer, with NewCartoon ribbons and chain colours](assets/showcase/terminal.png)

## Install

[Download the latest installer bundle](https://github.com/cyril-schroeder-ox/TrajCLI/releases/latest),
choose **aarch64-apple-darwin** for Apple Silicon macOS or
**x86_64-unknown-linux-gnu** for Linux x86-64, and extract it. In that folder run:

```sh
sh install.sh
```

No preinstalled Rust, Python or Git is needed. The installer sets up the
executable and a private Python environment for your account, without sudo.
Open a new terminal to use `trajcli`. Release bundles are public downloads;
no GitHub account is needed.

For HPC installation, minimal installs, source builds and the optional local
font/download helper, see [installation options](docs/LINUX.md).

## Open and explore

On macOS, open `~/Applications/TrajCLI.command` or run `trajcli` without arguments
to choose local files or files over SSH. The Mac draws both, with automatic
Terminal font switching and optional local Ollama. [Mac launcher](docs/MAC.md).

```sh
trajcli --local                              # start empty, then Ctrl+O to open
trajcli structure.pdb --local                 # a static structure
trajcli topology.tpr trajectory.xtc --local   # a trajectory
trajcli --fetch 1UBQ --local                  # RCSB PDB
trajcli --fetch P69905 --local                # AlphaFold DB / UniProt accession
```

On Slurm, omit `--local` to request a CPU allocation or reuse your current one.
Use `--local` only where direct execution is permitted. `--plan` previews the
launch without opening a viewer or downloading a structure.

The viewer starts in **Braille** with **NewCartoon** ribbons. Arrows rotate;
**w/s/a/d** pan; **O** centres and fits. Zoom with **+/−** on the English layout
or **y/x** on Swiss German. **Space** plays/pauses a trajectory; **t** seeks a
1-based frame. **Ctrl+G** opens the guide; **Ctrl+F** searches it.
**h** hides the interface text and labels for a full-terminal molecular view;
press **h** again to restore them. Camera and playback controls keep working.

**Right Arrow** opens submenus such as Materials and Colours; **Esc** returns
one level. Sliders, choices and text fields keep their arrow controls.
**Ctrl+C** offers Save backup / Quit / Cancel.
[First-session walkthrough](docs/GETTING_STARTED.md) · [All controls](docs/KEYBOARD.md).

## Build a view

- **G — Groups:** select atoms, edit or duplicate groups, and choose whether
  membership stays fixed or updates each frame.
- **L — Layers:** combine representations with independent colours, materials,
  opacity, atom radii and bond widths. **N** chooses DNA/RNA styles.
- **E — Colours:** choose named colours, RGB/hex values, Matplotlib maps,
  hydrophobicity, charge, potential or pLDDT confidence.
- **M — Materials:** General controls whole-view brightness and base bond width;
  molecule defaults and group/layer assignments follow. Assign or create materials,
  adjust sizes, and add glow.
  **b** toggles silhouettes; **U** toggles flat colours.

**v** changes molecular representation; **m** changes the text renderer.
**Ctrl+P** switches to native pixels when supported. FineDots adds denser dots
with the [optional terminal font](docs/TERMINAL_FONT.md). Molecular style and
terminal renderer are independent.

[Compare the appearances](docs/GALLERY.md) · [Selections](docs/SELECTIONS.md) · [Layers](docs/LAYERS.md) · [Property colours](docs/PROPERTIES.md).

## Commands and Python

Press **/** to enter commands such as `color nucleotide`, `rotate y 30` or
`select 'chainID B'`. Use `--script view.traj` to replay a command file, or
`--control-socket PATH` to control the running viewer from Python.
See [commands and scripting](docs/SCRIPTING.md) for setup and the command reference.
Optional [local Ollama support](docs/NATURAL_LANGUAGE.md) accepts requests such as
`ask highlight all ions within 5 Å of chain B`. Model weights download separately.

## Save and share

**S → Ctrl+N** saves the camera, frame, groups, representations, colours and
materials in a compressed view file. **S → Ctrl+O** loads it, or **a** applies
its settings to other inputs. Trajectories are referenced rather than copied.
Optional **D → Automatic backup** keeps one rolling session backup; restore it
with `trajcli --backup --local`.

**H** exports PNG; **V** records GIF/MP4 or makes a seamless full-turn rotation.
Choose **Terminal view** to preserve dots/blocks or **Smooth render** for pixels.

[Saved views](docs/VIEWS.md) · [Session recovery](docs/SESSION_BACKUP.md) · [Exports and downloads](docs/EXPORTS.md) · [Rotation movies](docs/ROTATIONS.md).

For multiple trajectories, wildcard loading, frame sampling and replacing a
molecule during a session, see [Loading inputs](docs/INPUTS.md).
The [guide index](docs/README.md) links to the full reference.

## Credits and licence

TrajCLI adds trajectory playback, molecular analysis and terminal workflows to the
original static viewer. Based on [ProteinView](https://github.com/001TMF/ProteinView) by Tristan Farmer.
Developed by Cyril Schroeder with substantial AI-assisted implementation, testing
and documentation support from OpenAI Codex.

Upstream history and the [MIT licence](LICENSE) are preserved. Examples use
public structures; see [image provenance](assets/showcase/SOURCES.md).
Matplotlib colour tables retain their [attribution and licence](assets/colours/README.md).
