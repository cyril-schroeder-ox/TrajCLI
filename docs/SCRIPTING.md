# Commands and scripting

Press **/** to open the command bar. Enter executes the command; Esc closes the
bar. Typed text is white and a suggested suffix is grey. **Tab** accepts a
completion and cycles forward through matches; **Shift+Tab** cycles backward.
Completion covers command names, known argument values, settings, material and
layer names, groups and selection vocabulary. It also works within a command,
preserving following arguments. Up/Down recalls previously entered commands.

- `help` lists all command names.
- `help projection`, `help layer`, etc. give a command's syntax.
- `help all` gives the full syntax reference.

Long output shows its position. Use PgUp/PgDn (**Fn+↑/Fn+↓ on a Mac**) or the
mouse wheel over the command bar. Help is read-only and responds while other
work is queued. Letters and arrows edit the command while the bar has focus.

The bar, command files and Python client use the same dispatcher. Commands
execute serially. Selection changes, input loading, calculations and exports
wait for completion. Live recording continues after `record start`; `record
stop` ends capture and `record save` waits for the file to be written. Syntax is
checked before a batch is queued. A runtime error stops the batch; earlier
successful commands remain applied.

## Settings and inspection

For natural-language requests, use `ask`, for example
`ask highlight all ions within 5 Å of chain B`. This optional feature requires
a local Ollama model. See [setup, model choices and SSH connections](NATURAL_LANGUAGE.md).


`get` lists the named settings and their current values; `get brightness` reads
one. `set` assigns an exact value using the same validated settings as saved
views. Unknown names, invalid enum values and out-of-range numbers are rejected
before applying the change.

```text
projection perspective
background '#18202A'
set brightness 1.3
set axes on
set axes-position top-left
set nucleotide-style ladder
set material.protein.opacity 0.7
set images.counts '[1,0,0]'
set rotation-frame molecule
```

Use `state` for the camera, appearance, material library, groups, layers,
playback, reader configuration, source files, runtime settings and history.
`info [START COUNT]` returns source mapping and frame metrics, with up to 10,000
atom indices per page. `property values [START COUNT]` pages through the current
calculated property. These are data queries, rather than screen scraping.

`entity get chain A` reads the colour shown for that target. Entity colours
accept hexadecimal RGB, a named colour, `random`, or `default` to remove the
override. Python scripts can read a colour or material and apply its values to
other targets. Explicit entity and residue colours retain their usual
precedence over property colours.

## Group visibility

`state` lists standard and custom groups with loaded (`selected`) and visible
(`visible`) atom counts. `show` and `hide` accept a group name or selection:

```text
hide 'Chain PROB'
show 'Chain PROB'
hide 'segid seg_1_PROB'
show all
```

Visibility affects the base representation and every layer without changing
loaded atoms, group definitions, reader alignment, contacts or property targets. A visibility operation
captures the matching atoms at the current frame, including spatial or live
group selections. It persists during playback and in saved views, and supports
undo/redo. `show` reveals matching loaded atoms; use `add` to load excluded atoms.
RMSF can independently restrict its target with the optional target selection:

```text
property rmsf 0 1000 1 'segid seg_0_PROA and backbone' 'segid seg_0_PROA'
```

## Undo and redo

Use **Ctrl+Z** or `undo` to reverse the last view or selection change.
**Ctrl+Y** or `redo` restores it. Ctrl+Shift+Z also redoes when the terminal
reports Shift separately; Ctrl+Y is the portable alternative. In the **H** menu,
Ctrl+Y retains its coordinate-export action. Text-entry surfaces retain focus;
when the command field contains text, execute `undo` after submitting the
command or close the bar to use the viewer shortcut.

History is shared across keyboard controls, mouse changes, menus, commands and
Python. Each mouse drag and each executed command forms one action. Automatic
playback and continuous spin do not fill the history. `history` lists available
actions. Up to **50 actions** are retained within a **128 MiB metadata budget**;
older entries may be evicted sooner for large selections or calculated data.
Selections restore recorded atom membership, including fixed groups and layers.

Opening or appending source files starts a new history. Exported files,
recordings, downloaded inputs and preference-file writes are not undone.
Undoing a runtime preference restores its effective value in this session.
History stores settings, memberships and required alignment references, rather
than copies of trajectory frames. It is separate from Up/Down command recall
and from persistent [saved views](VIEWS.md).

## Inputs and reader configuration

```text
backup now
open structure.pdb
open system.tpr production.xtc continuation.xtc --load-stride 5
append 'replicate-*.xtc' --load-stride 2
fetch 1UBQ
reopen inspection.pvstate.json.gz
apply inspection.pvstate.json.gz
```

`open` explicitly replaces the current scene. Use `backup now` first to retain
it. Inputs are resolved and prepared before replacement; a failure preserves
the old scene. Wildcards are resolved on the viewer host. `reopen` loads a saved
view's source files and exact state within the running viewer; `apply` uses its
settings on the current inputs/frame and re-evaluates selections.

```text
pbc whole
fit-selection 'protein and backbone'
align off
contacts 'segid A' 'segid B' 4.5
ions 5.0 'protein'
image-reference 'segid A'
load-stride 2
water-cache off
configure '{"pbc":"continuous","fit":"protein and backbone"}'
```

Reader configuration is rebuilt transactionally. A failed fit or invalid
selection keeps the previous reader and scene. Changing load stride changes the
logical frame count; seek to a valid frame before reducing it. `stride` controls
playback sampling independently. Distances are in Å. `fit-selection none`,
`contacts off` and `ions off` disable those calculations.

The experimental local renderer sends reader operations to its existing remote
worker. Operations that open source files directly on the viewer host, including
input replacement and coordinate exports, retain that mode's documented host
restrictions. [Experimental local rendering](../experiments/local_render/README.md).

## Representations and output

```text
group-live nearby 'within 5 of segid B'
layer add partner sticks 'segid B'
layer set partner add-style surface
layer set partner opacity 0.3 1
layer set partner scheme hydrophobicity 1
material assign nearby Neon
property sasa
property rmsf 0 999 5 'protein and backbone'
export scene.png 1920 1080 --style pixels --quality high --transparent
coordinates selected.pdb displayed
coordinates sample.xtc 'protein' 0 999 10
record start viewport
record stop
record save inspection.gif
movie rotation.gif y 144 20 pixels
```

Representation indices are zero-based; index 0 is the first style. Layers
operate on loaded atoms: use `add EXPRESSION` to load excluded atoms first.
Selections query the full source topology. Static structures start the selection
backend when needed, requiring Python with MDAnalysis as in the **G** menu.

PNG exports support pixel or terminal appearance, mesh quality, dimensions,
transparency and explicit `--overwrite`. Live recordings and full-turn movies
use the viewport's dimensions; GIF is built in and MP4 needs FFmpeg. Use
`record quality low|medium|high` before recording. `movie --overwrite` and
`record save PATH overwrite` explicitly allow replacement. Coordinate frame
ranges are zero-based and inclusive. `cancel coordinates`, `cancel input` and
`cancel recording` request cancellation of those jobs; `cancel all` covers
those three job types.

Files are written on the viewer host. `settings export-dir PATH` changes the
default export directory. Local companion downloads are configured separately
with `settings downloads`. Source structures and trajectories are not modified.
See [exports](EXPORTS.md), [layers](LAYERS.md) and [property definitions](PROPERTIES.md)
for format, geometry and scientific limits.

## Command files

Write one command per line. Blank lines and lines starting with `#` are ignored.
Quote names, expressions or paths containing spaces. Quotes follow shell-style
rules; no shell, variable expansion, inline comments or semicolon-separated
statements are executed.

```text
pause
select 'protein or nucleic'
style newcartoon
color chain
rotate y 30
save 'inspection.pvstate.json.gz'
export 'inspection.png' 1280 960
```

Run `trajcli structure.pdb --script inspection.traj`, or enter
`source inspection.traj` in the bar. Repeat `--script` or `--command` at launch;
all script files run before individual command arguments. Nested `source` calls
are rejected. Startup commands wait for open menus/tutorials; `--no-tutorial`
launches directly into the molecule.

Command files are limited to 1 MiB and 4096 lines; each command is limited to
65536 bytes. Paths are resolved on the viewer host. Saved views and exports
refuse existing destinations unless replacement is explicitly requested.

## Command reference

<!-- command-reference:start -->
| Command | Syntax |
| --- | --- |
| `show` | show GROUP_OR_SELECTION (restore visibility of loaded atoms; show all restores all) |
| `hide` | hide GROUP_OR_SELECTION (hide atoms without changing loaded atoms or group definitions) |
| `help` | help [COMMAND\|all] |
| `ask` | ask REQUEST (local Ollama; preview by default); ask mode on\|off (persistent natural-language input; Esc leaves); ask retry (new proposal, always reviewed); ask confirm [on\|off]; ask apply; ask cancel. TRAJCLI_OLLAMA_MODEL selects the installed model; see docs/NATURAL_LANGUAGE.md |
| `state` | state |
| `undo` | undo |
| `redo` | redo |
| `history` | history |
| `select` | select EXPRESSION |
| `add` | add EXPRESSION |
| `remove` | remove EXPRESSION |
| `group` | group NAME EXPRESSION (add a fixed group) |
| `group-live` | group-live NAME EXPRESSION (add a group updated each frame) |
| `style` | style backbone\|tube\|cartoon\|newcartoon\|wireframe\|surface |
| `color` | color structure\|element\|chain\|bfactor\|rainbow\|plddt\|hydrophobicity\|restype\|charge\|potential\|nucleotide\|sasa\|rmsf |
| `material` | material PRESET; material list; material create NAME; material copy\|rename OLD NEW; material set TARGET FIELD VALUE; material apply TARGET PRESET; material assign GROUP PRESET\|inherit; material load\|save PATH |
| `render` | render ascii\|braille\|fine-dots\|octant\|quadrant\|halfblock\|pixels |
| `layer` | layer add NAME STYLE EXPRESSION<br>layer color NAME #RRGGBB<br>layer material NAME PRESET<br>layer show\|hide\|delete NAME<br>layer copy NAME NEW_NAME<br>layer set NAME FIELD VALUE [REPRESENTATION_INDEX]<br>Fields: name, expression, style, add-style, remove-style, color, scheme, elements, material, opacity, radius, bond, material.ambient/diffuse/specular/shininess/glow |
| `base` | base on\|off |
| `rotate` | rotate x\|y\|z DEGREES |
| `pan` | pan DX DY (viewport units) |
| `zoom` | zoom FACTOR |
| `fit` | fit |
| `reset` | reset |
| `projection` | projection orthographic\|perspective |
| `spin` | spin on\|off; spin x\|y\|z forward\|reverse\|off |
| `box` | box on\|off (show/hide the unit-cell outline; preserves PBC processing) |
| `text` | text on\|off |
| `ligands` | ligands on\|off |
| `play` | play |
| `pause` | pause |
| `frame` | frame INDEX (zero-based) |
| `speed` | speed 0..10 |
| `save` | save PATH [overwrite] [relative\|absolute] (saved view) |
| `load` | load PATH (restore view on current source) |
| `export` | export PATH.png [WIDTH HEIGHT] [--style pixels\|viewport] [--quality low\|medium\|high] [--transparent] [--overwrite] |
| `source` | source PATH (run a command file) |
| `set` | set SETTING VALUE (get lists settings; arrays use quoted JSON) |
| `get` | get [SETTING] |
| `background` | background COLOR\|default\|random |
| `entity` | entity chain\|ligand\|ion\|element NAME COLOR\|default\|random; entity ion '*' COLOR sets the fallback for ion elements without overrides; entity get KIND NAME |
| `residue` | residue CHAIN:RES[ICODE] COLOR\|default; residue clear |
| `colormap` | colormap NAME\|native\|save-default |
| `palette` | palette INDEX (0..6); palette save; palette load PATH |
| `group-edit` | group-edit SOURCE NAME fixed\|live EXPRESSION |
| `group-copy` | group-copy SOURCE NAME fixed\|live EXPRESSION |
| `group-toggle` | group-toggle NAME |
| `configure` | configure '{JSON}' (reader: pbc, fit, image_reference, group_a, group_b, cutoff, ions_cutoff, ions_around, water_cache, load_stride) |
| `analysis` | analysis interface\|interactions\|off [FOCUS_CHAIN] |
| `center` | center (follow molecular geometry centre) |
| `direction` | direction forward\|reverse |
| `loop` | loop on\|off |
| `stride` | stride POSITIVE_INTEGER |
| `align` | align on\|off (toggle a configured fit) |
| `quit` | quit (exit viewer) |
| `open` | open TOPOLOGY [TRAJECTORY ...] [--load-stride N] |
| `fetch` | fetch RCSB_OR_ALPHAFOLD_ID |
| `append` | append TRAJECTORY ... [--load-stride N] |
| `reopen` | reopen STATE_FILE (source files and exact view) |
| `apply` | apply STATE_FILE (settings on current inputs/frame) |
| `save-copy` | save-copy STATE_FILE DESTINATION |
| `backup` | backup now\|load\|reopen; backup auto on\|off; backup interval MINUTES |
| `settings` | settings save; settings mouse\|wildcards on\|off; settings keyboard english\|swiss; settings downloads; settings export-dir PATH |
| `keys` | keys list; keys bind ACTION KEY; keys load\|save PATH [overwrite]; keys reset |
| `coordinates` | coordinates PATH [SELECTION\|displayed] [FIRST LAST STRIDE] (zero-based, inclusive) |
| `record` | record start [viewport\|pixels]; record stop; record save PATH [overwrite]; record discard; record status; record quality low\|medium\|high |
| `movie` | movie PATH x\|y\|z FRAMES FPS [viewport\|pixels] [--overwrite] (viewport dimensions) |
| `cancel` | cancel coordinates\|input\|recording\|all |
| `property` | property sasa [SAMPLES PROBE_ANGSTROM]; property rmsf FIRST LAST STRIDE [FIT_SELECTION [TARGET_SELECTION]] (zero-based inclusive frames); property values [START COUNT] |
| `info` | info [START COUNT] (source mapping, units and frame metrics; max 10000 indices per page) |
| `pbc` | pbc none\|whole\|continuous (coordinate reconstruction, not box visibility; rebuilds reader) |
| `fit-selection` | fit-selection EXPRESSION\|none (fit to frame 0) |
| `image-reference` | image-reference EXPRESSION\|none |
| `contacts` | contacts EXPRESSION_A EXPRESSION_B CUTOFF_ANGSTROM; contacts off |
| `ions` | ions CUTOFF_ANGSTROM [REFERENCE_SELECTION]; ions off |
| `load-stride` | load-stride POSITIVE_INTEGER |
| `water-cache` | water-cache on\|off |
| `fps` | fps VALUE (legacy rate converted to speed 0..10) |
<!-- command-reference:end -->

## Python API

Install the dependency-free client from the source checkout or installer bundle:

```sh
python3 -m pip install ./python
control_dir=$(mktemp -d)
chmod 700 "$control_dir"
trajcli structure.pdb --no-tutorial --control-socket "$control_dir/viewer.sock"
# The socket is removed on normal exit; remove the directory when finished.
```

Connect from another terminal or script using the actual socket path:

```python
from trajcli import Viewer

view = Viewer('/path/to/private/directory/viewer.sock')
view.command('projection perspective')
view.set('brightness', 1.3)
view.select('protein or nucleic')
view.layer('site', 'chainID B and resid 42:48', style='spheres')
view.layer_color('site', '#F0E442')
view.configure(pbc='whole', fit='protein and backbone')
view.property('rmsf', 0, 999, 5, 'protein and backbone')
print(view.property('values', 0, 100))
view.undo()
view.redo()
view.save('inspection.pvstate.json.gz')
```

`Viewer()` also reads `TRAJCLI_CONTROL_SOCKET`. `command(text)` accepts every
command above; `run([...])` executes a batch and returns its last result.
`source(path)` runs a command file on the viewer host. Convenience methods include
`get`, `set`, `state`, `configure`, `property`, `undo`, `redo` and `history`, as
well as the selection, camera, representation and export methods shown in the
client module. Python loops run in the caller's script.

Calls raise `CommandError` for viewer failures and ordinary socket errors for
connection failures. The default timeout is 120 seconds; increase it for large
loads or calculations. A timeout disconnects the caller and does not cancel
commands already submitted.

The optional control endpoint is a Unix socket in a directory with permissions
700; the socket has permissions 600. It opens no TCP port and accepts connections
from the same host/user account. Other languages can send one newline-terminated
JSON request per connection: `{"command":"state"}` or
`{"commands":["rotate y 30","state"]}`. Responses are
`{"ok":true,"result":...}` or `{"ok":false,"error":"..."}`.
Requests are limited to 1 MiB, with at most eight concurrent connections.

## Launch-only options

Process setup remains in `trajcli --help`: worker Python, thread count, control
socket startup, logs, terminal title/colour/protocol setup, startup tutorial
policy and headless panel-server transport. Screenshot-and-exit behaviour is
available as `export` followed by `quit`; the bar itself runs inside a viewer.
Search boxes, cursor movement and interactive confirmation prompts are UI
mechanics; scripts use explicit values, paths and replacement options.
The [coverage inventory](COMMAND_AUDIT.md) maps the launch options and viewer
controls to their commands and identifies these process/UI boundaries.
