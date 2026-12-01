# Export appearance and automatic downloads

## Choose the appearance

| Control | Action |
| --- | --- |
| `H` | Open PNG export |
| Up / Down | Next / previous field in PNG and recording options |
| Left / Right | Change the focused resolution, appearance, quality or transparency |
| Space | Toggle the focused checkbox |
| Ctrl+Q | Cycle mesh quality in every window |
| Ctrl+R | Reset the focused field |
| Ctrl+U | Clear a filename |
| `V` | Open recording options / stop an active recording |
| Left / Right on Appearance | Choose Terminal view or Smooth render |
| Enter | Capture PNG, start recording or save the finished clip |
| `W` | Optional shortcut to change the default recording appearance |

**Terminal view** (CLI: `viewport`) preserves the current text-cell image: Braille dots, octants,
quadrants or ASCII and their colours. PNG scaling uses nearest neighbours to
retain the pixel look. It reconstructs the molecular viewport with bundled glyphs;
it is not an operating-system screenshot of your terminal font, window or menus.
Native terminal graphics use the rendered pixels.

**Smooth render** (CLI: `pixels`) uses the molecular renderer with the same frame, camera, colours,
periodic box and interactions. PNG uses full export-resolution geometry. Pixel
recording renders the current geometry to a pixel canvas; it costs extra rendering
work when the on-screen view is text. The normal viewport recording stays cheap.
GIF has a 256-colour limit; the existing MP4 path converts that recording via FFmpeg.

```sh
trajcli structure.pdb --screenshot-style viewport
trajcli structure.pdb --screenshot-style pixels
trajcli structure.pdb --record-style viewport
trajcli structure.pdb --record-style pixels
```

PNG defaults to Smooth render; recording defaults to Terminal view. Both choices preserve
framing and scientific coordinates. Transparent PNGs keep real alpha and convert
white/light-grey geometry to black. Headless `--snapshot` always uses pixels;
use the interactive H menu to capture text cells. Opaque exports use the same
`#121212` canvas as the viewer. Pass `--snapshot-transparent` for a transparent
headless PNG.

See the [terminal/pixel comparison](GALLERY.md#terminal-and-pixel-output) and
[full-turn movie](GALLERY.md#seamless-rotation). The recording appearance is
chosen in V before capture.

## Choose an export folder on the viewer host

Interactive exports default to `~/trajcli-exports` on the viewer host.
Just enter a filename in the H or V menu. Relative names go into that folder;
absolute paths select an explicit destination. Files appear under their final
names only after encoding finishes. Existing paths open a **Replace? Yes / No**
prompt; No is selected initially. Use Left/Right then Enter to confirm a choice, or Escape to cancel. The same confirmation is used for PNG,
GIF and MP4. Encoding happens in a temporary file; the old file is replaced only
when the new export finishes successfully. Headless snapshots still refuse to
overwrite existing files.

Override the viewer-host folder when needed:

```sh
trajcli topology.tpr trajectory.xtc --export-dir "$HOME/my-exports"
```

For headless screenshots, specify a destination explicitly:

```sh
trajcli structure.pdb --snapshot figure.png
```

## Automatically copy exports to your computer

Install the local companion once on the **computer displaying the terminal**:

```sh
python3 scripts/install.py --terminal-only
```

On the first remote viewer session, a local dialog asks where to save images and
videos (suggested folder: `~/Pictures/TrajCLI`). It remembers your choice and
uses the SSH connection already associated with that terminal when it can be
identified unambiguously. If it cannot, press D then Enter to open setup and
enter an existing SSH host alias.
Keep working directly in your HPC session as usual.

To change the local destination later:

| Key | Action |
| --- | --- |
| `D` | Open export settings |
| Enter | Open the local folder setup dialog |
| Escape | Close settings |

**Transfers start only after an image or video finishes saving.** A separate,
one-shot local process copies completed exports and then exits. There is no
remote directory polling during playback, rotation or recording. Consecutive
saves are grouped if a copy is already running. The copy may finish after closing
the viewer. A failed copy is logged locally; the next save tries again, or run
`trajcli-sync` locally to retry immediately.

The companion reads fixed counters from the viewer title. No local path, SSH
command or executable text is accepted from the remote viewer. Transfers require
local setup and SSH access; they do not tunnel media through the renderer.
Only files in the configured remote export folder are downloaded. If you change
`--export-dir`, set the matching `--remote-dir` in the advanced setup below.

### Text-only and advanced setup

A local client without desktop integration needs only Python 3 and rsync:

```sh
python3 scripts/install.py --sync-only
trajcli-sync --configure
```

A one-shot download uses the remembered settings:

```sh
trajcli-sync
```

Explicit configuration remains available:

```sh
trajcli-sync --host USER@HPC --remote-dir '~/trajcli-exports' --local-dir "$HOME/Pictures/TrajCLI" --save
```

`--dry-run` previews a transfer. The optional `trajcli-sync --watch` command explicitly
opts into polling; the companion never uses it. Preferences are private to your
user account under `$XDG_CONFIG_HOME/trajcli/sync.json`, normally
`~/.config/trajcli/sync.json`.

The host can be an existing SSH alias, including one with a jump host or access
proxy. `--ssh-config /path/to/config` selects an existing configuration. SSH
credentials stay in your SSH agent/configuration; no password is stored by the
viewer. Complete any required interactive sign-in first; transfers use SSH
BatchMode rather than prompting inside the viewer.

Only regular media files directly in the chosen export folder are copied.
Subdirectories, symlinks, hidden temporary files and trajectory inputs are excluded.
No files are deleted. Confirmed replacements update older downloaded copies;
newer local files are preserved. The client uses rsync's size/mtime comparison,
so keep distinct names if you want to retain multiple versions. Use a dedicated export folder. The client supports macOS OpenRSYNC and
rsync on Linux; rsync must also be installed on the remote host.

Transfer happens in a separate local process, keeping network copies out of the
render loop. See the [rsync manual](https://github.com/RsyncProject/rsync/blob/master/rsync.1.md)
for its SSH transport and filtering behaviour.

## Molecular coordinates

Open **H**, then **Ctrl+Y**. Choose displayed groups (all member atoms, including
hydrogens; independent of cartoon sampling, camera cropping and occlusion), or an
MDAnalysis selection expression. Set the inclusive **one-based** first/last frame
and stride. Membership freezes at the current frame and output follows original
topology order. Invisible representation layers and hidden base ligands are
excluded from displayed-group export. Tab completes selection expressions.

Exports contain **source coordinates**, cells and times, before viewer centring,
PBC reconstruction or alignment. They run beside the source files in a separate
worker. Escape cancels; an existing destination or companion requires a new name.
Molecular data are kept on the viewer host; automatic image/video downloading
does not transfer coordinate exports.

```sh
trajcli topology.gro run.xtc --export-coordinates frame.pdb --frame 49 --export-select 'protein'
trajcli topology.pdb run.dcd --export-coordinates subset.xtc --export-select 'segid A or resname ATP' --export-range 10:100 --export-stride 5
trajcli topology.gro run.trr --export-coordinates subset.trr --export-select 'protein' --export-range 1:100
```

`--frame` remains zero-based. `--export-range FIRST:LAST` is one-based and
inclusive, addressing the loaded frames after any `--load-stride`. Without a
range, export writes the current/requested frame. PDB and GRO write one frame;
XTC, TRR and DCD write trajectories. PDB field overflow is rejected. GRO atom and
residue fields wrap at 100000 as defined by that format; original identities and
indices remain in the mapping sidecar. XTC uses precision 6 (0.00001 Å units);
TRR also retains source velocities and forces when available. DCD requires
uniform, increasing timestamps; use XTC/TRR for concatenations with time resets.
DCD unit-cell conventions follow MDAnalysis's NAMD/VMD writer.

Each output has a `.mapping.json` sidecar with source fingerprints, original
zero-based atom indices, frame mapping and timestamps. XTC/TRR/DCD also have an
`.atoms.gro` companion to load the subset. GRO carries no bonds or charges;
use `--pbc none` when opening that companion unless you supply a corresponding
bonded topology. The original full topology plus the mapping retains provenance.
PDB/GRO cannot represent full trajectory timing/precision; use the sidecar times
and TRR to avoid decimal coordinate rounding. Writers use MDAnalysis units and
format precision; float32 unit conversions can introduce rounding even for TRR.
Source files are never modified.
