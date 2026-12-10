# Linux and community installation

The viewer, trajectory reader, colour menu and recorder run on Linux and macOS.
Neither Slurm, a GPU, a graphical desktop nor the custom font is required.
Linux x86-64 is tested; other Linux architectures are source-build
options rather than currently validated binary distributions.

Use a UTF-8 terminal. Braille uses the terminal's font. `--render quadrant` and
`--render ascii` provide alternatives; octants need a font with those symbols.
Graphics protocols are optional. Optional font automation supports macOS Terminal and GNOME Console.

## Install for your account

The standard installation needs **curl or wget**, a POSIX shell and tar. It does
not need Python, Rust, Git, administrator access, Homebrew or a distro package
manager. Prebuilt executables are provided for **Apple Silicon macOS** and
**Linux x86-64**; Linux builds target glibc (not Alpine/musl).

1. Open [the latest release](https://github.com/cyril-schroeder-ox/TrajCLI/releases/latest).
2. Download `TrajCLI-VERSION-aarch64-apple-darwin.tar.gz` on Apple
   Silicon macOS, or `TrajCLI-VERSION-x86_64-unknown-linux-gnu.tar.gz`
   on Linux x86-64. Extract the archive and open its folder in a terminal.
3. Run:

```sh
sh install.sh
# Open a new terminal after installation.
trajcli structure.pdb
trajcli topology.tpr trajectory.xtc --render braille
```

The executable and source are bundled, so setup does not require GitHub credentials,
Git or GitHub CLI. Release bundles can be downloaded without signing in.
Dependency downloads require internet.

The bootstrap verifies the bundled executable's SHA-256 before installing it.
From an unbundled public checkout it downloads the versioned release instead. It reuses a working Python 3.12, or installs
[uv](https://docs.astral.sh/uv/reference/installer/) and a
[managed Python 3.12](https://docs.astral.sh/uv/guides/install-python/) under
`~/.local/lib/trajcli-runtime`. System Python and global packages are left
alone. Installed launchers remember the interpreter, even when `python3` is
absent from PATH. Network access to Astral, GitHub (uv/Python distributions) and PyPI is required.

Trajectories (pinned MDAnalysis) and MP4 support are included by default.
`--minimal` omits those packages; GIF works without an encoder.
`--prefix PATH`, `--no-path-update` and `--no-short-name` are supported.
For a local terminal used with a remote HPC installation, use
`sh install.sh --terminal-only` instead.

## Build from source or install an existing binary

```sh
sh install.sh --source
# Advanced / offline installation from an existing checkout and Python:
python3 scripts/install.py --binary /path/to/trajcli --with-trajectories --with-video
```

The source route installs a private stable Rust toolchain using rustup if Cargo
is missing. It needs a C linker/toolchain (`cc`) already available; macOS Intel
and Linux ARM currently use this route and are not runtime-validated release
binary targets. Source builds need Rust 1.88 or newer. A managed HPC
may restrict downloads or compilation; install on a permitted node or use the
prebuilt route. GROMACS is needed for topology-only TPR conversion; ordinary
TPR trajectories use MDAnalysis.

The installer creates `~/.local/lib/trajcli` and command links under
`~/.local/bin`. `--prefix PATH` changes the destination. With the advanced Python installer, omit
`--with-trajectories` for static structures. GIF recording is built in;
`--with-video` installs an optional pinned FFmpeg package in the dedicated
virtual environment. An existing FFmpeg on PATH works without that option.
The installer creates `trajcli` by default and adds its directory to your bash/zsh
startup files. Open a new terminal to use it. Existing `trajcli` commands are preserved;
choose another installation prefix in that case. No short alias is installed.
`--no-path-update` leaves shell startup files unchanged. No symlink or PATH edit
is needed by hand. Custom prefixes and paths with spaces are supported.

A normal Linux workstation runs locally. On a Slurm cluster the launcher can
request a CPU allocation or reuse an existing allocation. `--local` explicitly
bypasses the scheduler and runs in the current terminal session, including over
SSH. It requires no Slurm installation and creates no job:

```sh
trajcli topology.tpr trajectory.xtc --local
trajcli topology.tpr trajectory.xtc --local --cpus 2
trajcli structure.pdb --local
```

CPU affinity and existing Slurm CPU limits still bound the render thread count.
The default is two render threads (four for large trajectories); `--cpus N`
changes it. The trajectory decoder uses a separate process. Direct mode consumes
the session's available memory; it does not reserve resources. Use it where local
execution is permitted by your HPC, such as a compute node or existing allocation.
The viewer needs neither a GPU nor a graphical desktop.

## Controls and recording

Start with the [first-session walkthrough](GETTING_STARTED.md), then use the
[keyboard reference](KEYBOARD.md) for individual controls. The [gallery](GALLERY.md)
compares visual styles.

Press `V` to start recording, then `V` again to stop and choose a `.gif` or `.mp4`
path. A missing extension defaults to GIF. Existing files are preserved. Files
are saved on the machine running the viewer, including over SSH.

Recording reuses rendered cells/pixels, with a two-frame queue and background
encoding. It targets about 30 captures/second; slow encoding skips captures
rather than blocking playback, retaining elapsed-time gaps. The count is shown.
The canvas is fixed at the initial viewport size; resizing can pad/crop it.
Recordings show the molecular viewport without menus/header/footer. Text exports
use the bundled geometric glyph outlines, so no font installation is needed for
GIF/MP4 output. The viewer and opaque exports default to dark grey (`#121212`);
**E → Background** selects a different colour. GIF uses an ANSI-256 palette;
MP4 is converted from that recording with FFmpeg, so it retains the same colour quantization.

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
when macOS asks. In both cases keep running `trajcli` directly in the existing HPC
SSH session. No local Rust build or trajectory environment is needed.

A full Mac installation switches its Terminal tab font per session and installs
`~/Applications/TrajCLI.command`; it does not start a login companion. See the
[Mac launcher](MAC.md) for local and SSH inputs. On Linux, `--with-terminal-font`
includes the companion setup with the full installation.
`trajcli-terminal -- COMMAND` wraps a local command with terminal font setup.
See [setup and troubleshooting](TERMINAL_FONT.md).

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

`docs/ci.yml.example` provides a Linux/macOS CI template. The tests use synthetic
inputs and bundled public examples.
