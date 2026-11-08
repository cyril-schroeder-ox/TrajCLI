# Export appearance and automatic downloads

## Choose the appearance

| Control | Action |
| --- | --- |
| `H` | Open PNG export |
| Ctrl+R | Switch PNG between **viewport** and **pixels** |
| Tab | Choose PNG resolution |
| Ctrl+T | Toggle PNG transparency |
| `W` | Switch recording appearance before starting |
| `V` | Start / stop the recording, then choose a filename |

**Viewport** preserves the current text-cell image: Braille dots, octants,
quadrants or ASCII and their colours. PNG scaling uses nearest neighbours to
retain the pixel look. It reconstructs the molecular viewport with bundled glyphs;
it is not an operating-system screenshot of your terminal font, window or menus.
Native terminal graphics use the rendered pixels.

**Pixels** uses the molecular renderer with the same frame, camera, colours,
periodic box and interactions. PNG uses full export-resolution geometry. Pixel
recording renders the current geometry to a pixel canvas; it costs extra rendering
work when the on-screen view is text. The normal viewport recording stays cheap.
GIF has a 256-colour limit; the existing MP4 path converts that recording via FFmpeg.

```sh
pv structure.pdb --screenshot-style viewport
pv structure.pdb --screenshot-style pixels
pv structure.pdb --record-style viewport
pv structure.pdb --record-style pixels
```

PNG defaults to pixels; recording defaults to viewport. Both choices preserve
framing and scientific coordinates. Transparent PNGs keep real alpha and convert
white/light-grey geometry to black. Headless `--snapshot` always uses pixels;
use the interactive H menu to capture text cells.

![Viewport cells and the smooth pixel renderer](../assets/showcase/export-styles.png)

![Smooth pixel recording of ubiquitin](../assets/showcase/pixel-recording.gif)

## Choose an export folder on the viewer host

```sh
pv topology.tpr trajectory.xtc --export-dir "$HOME/proteinview-exports"
```

The directory is created if necessary. Relative screenshot/recording names go
there; absolute paths still select an explicit destination. Files appear under
their final names only after encoding finishes. Existing files are preserved.
The folder is on the remote host when viewing over SSH.

```sh
pv structure.pdb --export-dir "$HOME/proteinview-exports" --snapshot figure.png
```

## Automatically copy exports to your computer

Install the small client **locally**, from a Git checkout. This needs Python 3
and rsync, with no local viewer, Rust build or trajectory environment:

```sh
python3 scripts/install.py --sync-only
```

The normal installer and `--terminal-only` also install `pv-sync`. Open a new
terminal after installation so the command path is available.

Configure the host, remote export folder and local destination once:

```sh
pv-sync --host USER@HPC --remote-dir '~/proteinview-exports' --local-dir "$HOME/Pictures/ProteinView" --save
```

Then leave this running in a local terminal while working inside your existing
remote SSH session:

```sh
pv-sync --watch
```

It checks every five seconds and downloads newly completed PNG/GIF/MP4 exports.
Ctrl+C stops the watcher. Run `pv-sync` without `--watch` for a single download.
`--interval 10` changes the polling interval; `--dry-run` previews a transfer.
The saved configuration is private to your user account under
`$XDG_CONFIG_HOME/proteinview/sync.json`, normally `~/.config/proteinview/sync.json`.
No download happens until you configure and run the client.

The host can be an existing SSH alias, including one with a jump host or access
proxy. `--ssh-config /path/to/config` selects an existing configuration. SSH
credentials stay in your SSH agent/configuration; no password is stored by the
viewer. Complete any required interactive sign-in first; the watcher uses SSH
BatchMode and retries failed connections rather than prompting inside the viewer.

Only regular media files directly in the chosen export folder are copied.
Subdirectories, symlinks, hidden temporary files and trajectory inputs are excluded.
Neither remote nor local files are deleted, and existing local filenames are
preserved. Use a dedicated export folder. The client supports macOS OpenRSYNC and
rsync on Linux; rsync must also be installed on the remote host.

Transfer happens in a separate local process, keeping network copies out of the
render loop. See the [rsync manual](https://github.com/RsyncProject/rsync/blob/master/rsync.1.md)
for its SSH transport and filtering behaviour.
