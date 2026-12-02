# Commands and scripting

Press **/** in the viewer to open the command bar. Enter runs a command; Esc
closes the bar. Up/Down recalls this session's commands, Tab completes command
names. While typing, letters and arrows edit the command instead of operating
the molecule.

- `help` shows every command name, grouped by purpose.
- `help zoom`, `help layer`, etc. show the syntax for one command.
- `help all` shows the complete syntax reference.

Long results show their output position and scrolling controls. Use PgUp/PgDn
(**Fn+↑/Fn+↓ on a Mac**) or scroll the mouse wheel over the command bar.
Up/Down recalls command history; it does not scroll results. Help is read-only
and responds immediately, including while viewer work is queued.

The bar, command files and Python client use the same command dispatcher.
Selections and exports finish before the next command starts. A batch stops on
its first error; earlier successful changes remain applied. Commands submitted
while a menu is open wait until it closes.

## Coverage

The [full versioned audit](COMMAND_AUDIT.md) inventories every launch option,
shortcut, documented capability and nested menu field, with exact equivalents
and gaps. Projection is supported; background-color assignment is not.

The command reference below lists the complete command-bar API. Commands shown
by `trajcli --help` are launch options; keyboard and menu controls are documented
in the [keyboard reference](KEYBOARD.md). The command bar currently exposes a
subset of those capabilities.

| Viewer capability | Command-bar support |
| --- | --- |
| Select atoms; create fixed/live groups | `select`, `add`, `remove`, `group`, `group-live` |
| Base representation, renderer, color scheme and material preset | `style`, `render`, `color`, `material` |
| Add, color, assign a preset, show, hide or delete a layer | `layer` |
| Rotate, pan, zoom, fit, reset, projection and Y-axis spin | `rotate`, `pan`, `zoom`, `fit`, `reset`, `projection`, `spin` |
| Base geometry, simulation cell, text and ligand visibility | `base`, `box`, `text`, `ligands` |
| Play, pause, seek a frame and set playback speed | `play`, `pause`, `frame`, `speed` |
| Save a view; restore a view on the current source | `save`, `load` |
| Pixel-rendered PNG export | `export` |
| Run a command file; inspect the current state | `source`, `state` |
| Open/fetch/replace inputs; append trajectories | Launch options and input menus |
| PBC reconstruction, alignment, image anchor, ion/contact analysis setup, load sampling and cache settings | Launch options; applicable trajectory controls remain in the viewer |
| Reverse/loop/stride, trajectory analysis and interactions | Launch options and viewer controls |
| Custom colormaps, residue/entity colors, element palettes and material parameters | Launch options and appearance/material menus |
| Geometry quality and sizes, nucleotide styles, hydrogens, silhouettes, brightness, axes and periodic images | Launch options and viewer controls |
| Duplicate/edit groups and representations; group material assignments | Selection, layer and material menus |
| Coordinate export, terminal-view PNG, recording and rotation movies | Launch options and export/recording menus |
| Reopen a saved view’s source files or apply its settings to different inputs | Launch options and saved-view menu |
| Picking, hover, mouse capture, keyboard bindings, tutorial, backups and other preferences | Viewer controls, settings and applicable launch options |
| Headless panel mode, process logging, worker Python, thread count, terminal protocol/color/title setup and socket startup | Launch options |

## Command files

Write one command per line. Blank lines and lines starting with `#` are ignored.
Quote names, expressions or paths containing spaces. Quotes follow shell-style
rules, but commands do not run a shell or expand variables. There are no inline
comments or semicolon-separated statements.

```text
# inspection.traj
pause
select 'protein or nucleic'
color nucleotide
style newcartoon
layer add active-site spheres 'chainID B and resid 42:48'
layer color active-site '#F0E442'
rotate y 30
save 'inspection.pvstate.json.gz'
export 'inspection.png' 1280 960
```

Run `trajcli structure.pdb --script inspection.traj`, or enter
`source 'inspection.traj'` in the bar. Repeat `--script` to run several files;
repeat `--command 'rotate y 30'` for individual startup commands. All `--script`
files run before the `--command` arguments. Nested `source` calls are rejected.
Startup commands wait for the tutorial and other open menus to close; use
`--no-tutorial` to launch directly into the molecule.

Paths refer to the viewer's current working directory on its host. The
experimental local renderer retains its existing restrictions on operations
that need remote source files.

## Commands

| Command | Effect |
| --- | --- |
| `help [COMMAND\|all]` | Show all command names, one command’s syntax or the full syntax reference. |
| `state` | Report camera, styles, layers, loaded atom count and playback state. |
| `select EXPRESSION` | Replace visible atoms using an MDAnalysis selection. |
| `add EXPRESSION`, `remove EXPRESSION` | Add or remove matching atoms. |
| `group NAME EXPRESSION` | Add atoms and save their current membership as a named group. |
| `group-live NAME EXPRESSION` | Add a named group whose membership is recomputed each displayed frame. |
| `style MODE` | Set `backbone`, `tube`, `cartoon`, `newcartoon`, `wireframe` or `surface`. |
| `color SCHEME` | Set `structure`, `element`, `chain`, `bfactor`, `rainbow`, `plddt`, `hydrophobicity`, `restype`, `charge`, `potential` or `nucleotide`. `colour` is an alias. |
| `material PRESET` | Apply a built-in or saved material preset to base geometry. Quote names containing spaces. |
| `render MODE` | Set `ascii`, `braille`, `fine-dots`, `octant`, `quadrant`, `halfblock` or `pixels`. Pixel mode depends on terminal graphics support; Fine Dots and octants need suitable fonts. |
| `layer add NAME STYLE EXPRESSION` | Create an overlay over loaded atoms. Supports the base styles plus `sticks`, `spheres`, `sidechains`, `plain`, `filled`, `slab`, `tube-slab`, `tube-ellipsoid`, `tube-muffler`, `ladder` and `stubs`. |
| `layer color NAME '#RRGGBB'` | Give a layer a fixed color. |
| `layer material NAME PRESET` | Set a layer's material. |
| `layer show NAME`, `layer hide NAME`, `layer delete NAME` | Show, hide or delete a layer. |
| `base on`, `base off` | Show or hide base geometry independently of layers. |
| `rotate x\|y\|z DEGREES` | Rotate about the current screen/molecule reference frame. |
| `pan DX DY`, `zoom FACTOR` | Pan in viewport units; multiply the current zoom by a positive factor. |
| `fit`, `reset` | Fit the scene; reset orientation and fit. |
| `projection orthographic\|perspective`, `spin on\|off` | Set projection or Y-axis rotation. |
| `box on\|off`, `text on\|off`, `ligands on\|off` | Set display visibility. The command bar stays accessible when text is hidden. |
| `play`, `pause`, `frame INDEX`, `speed 0..10` | Control a loaded trajectory. Frame indices start at zero; speed uses the viewer's existing scale. |
| `save PATH`, `load PATH` | Save an exact view or restore it on the current source. Use `--load-state PATH` at launch to reopen its source files. |
| `export PATH.png [WIDTH HEIGHT]` | Export the current molecular scene as a pixel-rendered PNG, default 1280 × 960, independently of the terminal render mode. |
| `source PATH` | Run a command file. |

Selection expressions query the full source topology and can load atoms that
were excluded initially. Representation layers operate on loaded atoms: use
`add 'EXPRESSION'` before creating a layer if necessary. Opening the selection
backend for a static structure requires Python with MDAnalysis, as in the G menu.
Spatial expressions use the selection backend's distance units and periodic
boundary rules; see [trajectory selections](../TRAJECTORY.md).

Saved views and PNG exports refuse existing destinations. Commands do not
modify input structures or trajectories. Command files are limited to 1 MiB and
4096 lines; each command is limited to 65536 bytes. State and export operations
retain the viewer's memory and image-size limits.

## Python API

Install the dependency-free client from the source checkout or installer bundle:

```sh
python3 -m pip install ./python
```

In the terminal that will display the molecule, create a private control
directory and launch TrajCLI:

```sh
control_dir=$(mktemp -d)
chmod 700 "$control_dir"
trajcli structure.pdb --no-tutorial --control-socket "$control_dir/viewer.sock"
# The socket is removed when the viewer exits normally.
rmdir "$control_dir"
```

From another terminal or Python script, connect using the actual socket path:

```python
from trajcli import Viewer

view = Viewer('/path/to/private/directory/viewer.sock')
view.pause()
view.select('protein or nucleic')
view.color('nucleotide')
view.layer('site', 'chainID B and resid 42:48', style='spheres')
view.layer_color('site', '#F0E442')
view.rotate('y', 30)
print(view.state()['atoms'])
view.save('inspection.pvstate.json.gz')
view.export('inspection.png', width=1280, height=960)
```

`Viewer()` can also read the path from `TRAJCLI_CONTROL_SOCKET`.
`view.command(text)` accepts any command above. `view.run([...])` submits a batch
in order and returns its final result. `view.source(path)` runs a command file
on the viewer's host. Methods raise `CommandError` for a command failure and
standard Python socket errors for connection failures. The default timeout is
120 seconds; increase it with `Viewer(path, timeout=600)` for large selections.
A client timeout does not cancel commands that have already been submitted.

The control endpoint is a Unix socket in a directory with permissions 700; the
socket has permissions 600. It is opt-in and opens no TCP port. Connect from the
same host and user account. Python runs outside the viewer: loops and other
Python code stay in the user's script, while the viewer executes validated
commands. No Python interpreter or shell is embedded in the command bar.

For clients in other languages, send one newline-terminated JSON request per
connection: `{"command":"state"}` or `{"commands":["rotate y 30","state"]}`.
The newline-terminated response is `{"ok":true,"result":...}` or
`{"ok":false,"error":"..."}`. Requests are limited to 1 MiB; at most eight
connections are handled concurrently. Within a batch, commands execute serially.
