# Linux and community installation

The viewer, trajectory reader, colour menu and recorder run on Linux and macOS.
Neither Slurm, a GPU, a graphical desktop nor the custom font is required.
Linux x86-64 is tested; other Linux architectures are source-build
options rather than currently validated binary distributions.

Use a UTF-8 terminal. Braille uses the terminal's font. `--render quadrant` and
`--render ascii` provide alternatives; octants need a font with those symbols.
Graphics protocols are optional. Optional font automation supports macOS Terminal and GNOME Console.

## Install for your account

Use current stable [Rust/Cargo](https://www.rust-lang.org/tools/install)
(Rust 1.88 or newer), Python 3, and a C linker/toolchain. For trajectories,
Python 3.12 with the pinned MDAnalysis requirements is the tested configuration.
On Ubuntu/Debian the system prerequisites are `build-essential`, `python3`,
`python3-venv`; optional `ffmpeg` enables MP4 export. Install GROMACS if you use TPR
input (PDB with XTC is also supported when the topology and PBC settings allow it).

```sh
git clone https://github.com/cyril-schroeder-ox/ProteinView-light.git
cd ProteinView-light
python3 scripts/install.py --with-trajectories --with-video
# Open a new terminal after installation.
pv structure.pdb
pv topology.tpr trajectory.xtc --render braille
```

The installer creates `~/.local/lib/proteinview` and command links under
`~/.local/bin`. `--prefix PATH` changes the destination. Omit
`--with-trajectories` for static structures. GIF recording is built in;
`--with-video` installs an optional pinned FFmpeg package in the dedicated
virtual environment. An existing FFmpeg on PATH works without that option.
The installer creates `pv` by default and adds its directory to your bash/zsh
startup files. Open a new terminal to use it. Existing `pv` commands are preserved;
use `--no-short-name` in that case, then run `proteinview-md`.
`--no-path-update` leaves shell startup files unchanged. No symlink or PATH edit
is needed by hand. Custom prefixes and paths with spaces are supported.

A normal Linux workstation runs locally. On a Slurm cluster the launcher can
request a CPU allocation or reuse an existing allocation. `--local` explicitly
bypasses the scheduler and runs in the current terminal session, including over
SSH. It requires no Slurm installation and creates no job:

```sh
pv topology.tpr trajectory.xtc --local
pv topology.tpr trajectory.xtc --local --cpus 2
pv structure.pdb --local
```

CPU affinity and existing Slurm CPU limits still bound the render thread count.
The default is two render threads (four for large trajectories); `--cpus N`
changes it. The trajectory decoder uses a separate process. Direct mode consumes
the session's available memory; it does not reserve resources. Use it where local
execution is permitted by your HPC, such as a compute node or existing allocation.
The viewer needs neither a GPU nor a graphical desktop.

## Controls and recording

See the [feature gallery and grouped controls](FEATURES.md) for playback,
rotation, camera, colours, selections and export. Each shortcut has its own row.

Press `V` to start recording, then `V` again to stop and choose a `.gif` or `.mp4`
path. A missing extension defaults to GIF. Existing files are preserved. Files
are saved on the machine running the viewer, including over SSH.

Recording reuses rendered cells/pixels, with a two-frame queue and background
encoding. It targets about 30 captures/second; slow encoding skips captures
rather than blocking playback, retaining elapsed-time gaps. The count is shown.
The canvas is fixed at the initial viewport size; resizing can pad/crop it.
Recordings show the molecular viewport without menus/header/footer. Text exports
use the bundled geometric glyph outlines, so no font installation is needed for
GIF/MP4 output. A terminal-native background is exported as dark `#101820` unless
a viewer background was selected. GIF uses an ANSI-256 palette; MP4 is converted
from that recording with FFmpeg, so it retains the same colour quantization.

## Selections and screenshots

Shift+`G` opens the [species/atom selection menu](SELECTIONS.md). Shift+`H` opens
high-resolution current-view PNG export (1920×1080, 2560×1440 or 3840×2160).
Up/Down selects a field; Left/Right changes choices; Space toggles transparency. Output preserves the camera,
colours and PBC overlay; white/light-grey geometry becomes black with transparency.
Existing destination files are preserved.

## Optional local terminal setup

Run once **on the computer displaying the terminal**, from your Git checkout:

```sh
python3 scripts/install.py --terminal-only
```

On Linux this installs the bundled font under the XDG user-font path, refreshes
Fontconfig and enables the GNOME Console companion when its desktop APIs are
available. On other desktops it explains how to select the font manually.
Use `--terminal-app gnome-console` to require automatic setup and report missing
dependencies as an error. Console changes apply to all its tabs and are restored
after the last visible viewer exits. No root access or distro package manager
is used. See [GNOME dependencies and validation limits](TERMINAL_FONT.md#gnome-console-linux).

On a Mac it installs the optional Terminal companion. Allow Terminal automation
when macOS asks. In both cases keep running `pv` directly in the existing HPC
SSH session. No local Rust build or trajectory environment is needed.

`--with-terminal-font` includes the same setup with a full local installation.
The older `pv-terminal -- COMMAND` wrapper remains available for explicit local
commands. See [setup and troubleshooting](TERMINAL_FONT.md).

## Validation

```sh
cargo test --locked
python3 -m unittest discover -s tests/trajectory -p 'test_*.py'
python3 -m unittest discover -s tests/platform -p 'test_*.py'
```

The viewport and controls adapt to terminal resizing, including changes caused
by switching fonts. Resize events trigger a full redraw; a lightweight size check
also handles missed events while paused. Narrow windows use compact controls.
Selection-cache progress stays inside the viewer rather than writing over it.

The Ctrl+G help screen groups controls by task; arrows/PageUp/PageDown scroll it.

`docs/ci.yml.example` provides a Linux/macOS CI template. Enable it with an account
that can write GitHub workflow files. Community tests use synthetic inputs and bundled public examples.
