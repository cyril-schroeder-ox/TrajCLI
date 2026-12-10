# Command coverage audit

Scope: **development after v0.11.0**. Audited code revision: `d479748a2c6027258912abd20a160a92427df18e`.

The Mac launcher chooses local files or an SSH reader before starting the viewer.
`--remote HOST`, `--ssh-config` and reader-allocation options are launch configuration,
covered in the [Mac guide](MAC.md). The 91-row launch inventory below covers the
Rust viewer itself.

The command bar, command files and Python client use the same dispatcher. The
catalogue contains 78 commands covering the molecular state, groups and visibility,
rendering, playback, analysis, input management, exports, saved views and preferences.

**Full** means an equivalent operation exists, including a documented composition.
**Process/UI** identifies terminal setup, process/service lifecycle, focus, pointer
gestures and navigation. These inventories overlap and must not be added into a
single percentage. No Partial or Missing domain operations remain in this inventory.

Projection uses `projection orthographic|perspective`; background uses
`background COLOR|default|random`. `help all` gives the full command reference,
`get` lists scalar settings, and `state` reports groups, visible/loaded counts,
appearance, source, playback, reader configuration and retained calculations.

See [the scripting guide](SCRIPTING.md) for syntax, argument completion and shared
undo/redo. [The machine-readable inventory](command-coverage.json) lists every row
and source hash. `scripts/check_command_audit.py` checks the audited revision and
inventory drift. [Runtime checks](command-audit-runtime.json) identify the tested
binary and suites; static inventory coverage does not imply a runtime test for
every individual setting. The optional local language translator uses a restricted
subset; command coverage does not establish model interpretation accuracy.
[Model comparison](NATURAL_LANGUAGE.md#model-comparison).

## Inventory counts

- launch: 91 rows — Full: 78, Process/UI: 13
- shortcuts: 187 rows — Full: 77, Process/UI: 110
- features: 86 rows — Full: 74, Process/UI: 12
- menu fields: 60 rows — Full: 58, Process/UI: 2

- Commands: 78; Python public methods: 29.

## Boundaries

- `show`/`hide` affects visibility; `select`/`add`/`remove` changes loaded membership.
- Frames are zero-based. RMSF has independent fitting and target selections.
- Undo retains up to 50 actions within a 128 MiB metadata budget. Exports and disk writes are not undone; changing source topology clears history.
- Input and export operations acknowledge completion. A failed batch retains earlier successful commands.
- Process flags such as the Python interpreter, terminal colour transport and HTTP panel server are configured at launch. Pointer picking and menu navigation remain UI interactions.
- Recording follows the live viewport dimensions, as in the recording menu. PNG export accepts explicit dimensions.

## Launch options

| Control | Status | Equivalent / boundary |
| --- | --- | --- |
| --script | Full | source PATH or submit commands through the shared dispatcher |
| --command | Full | source PATH or submit commands through the shared dispatcher |
| --control-socket | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --tutorial | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --no-tutorial | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --load-state | Full | reopen STATE_FILE; load STATE_FILE restores onto the current source |
| --backup | Full | backup reopen |
| --apply-state | Full | apply STATE_FILE |
| FILE | Full | open TOPOLOGY [TRAJECTORY ...] |
| TRAJECTORY... | Full | open TOPOLOGY [TRAJECTORY ...] |
| --append-trajectory | Full | append TRAJECTORY ... |
| --yes | Full | open/append take explicit ordered arguments and do not require the launch review prompt |
| --trajectory | Full | open TOPOLOGY [TRAJECTORY ...] |
| --python | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --select | Full | select EXPRESSION; show/hide controls visibility independently |
| --align | Full | fit-selection EXPRESSION; align on/off toggles the configured fit |
| --pbc | Full | pbc none\|whole\|continuous |
| --box | Full | box on/off |
| --no-box | Full | box on/off |
| --image-reference | Full | image-reference EXPRESSION\|none |
| --contact-a | Full | contacts EXPRESSION_A EXPRESSION_B CUTOFF; contacts off |
| --contact-b | Full | contacts EXPRESSION_A EXPRESSION_B CUTOFF; contacts off |
| --contact-cutoff | Full | contacts EXPRESSION_A EXPRESSION_B CUTOFF; contacts off |
| --speed | Full | speed N |
| --fps | Full | fps VALUE (same legacy FPS-to-speed conversion) |
| --stride | Full | stride N |
| --load-stride | Full | load-stride N; open/append ... --load-stride N |
| --axes | Full | set axes on/off; set axes-position POSITION |
| --axes-position | Full | set axes on/off; set axes-position POSITION |
| --nucleotide-style | Full | set nucleotide-style STYLE |
| --no-water-cache | Full | water-cache off |
| --keys | Full | keys load PATH; keys bind ACTION KEY; settings keyboard english\|swiss |
| --keyboard-layout | Full | keys load PATH; keys bind ACTION KEY; settings keyboard english\|swiss |
| --bind | Full | keys load PATH; keys bind ACTION KEY; settings keyboard english\|swiss |
| --projection | Full | projection orthographic\|perspective |
| --ions-cutoff | Full | ions CUTOFF [REFERENCE_SELECTION]; ions off |
| --ions-around | Full | ions CUTOFF [REFERENCE_SELECTION]; ions off |
| --reverse | Full | direction reverse |
| --no-loop | Full | loop off |
| --frame | Full | frame INDEX |
| --trajectory-info | Full | info [START COUNT]; state includes source, reader configuration and frame metrics |
| --detail | Full | set detail on/off (full detail enabled/disabled) |
| --hd | Full | render MODE (halfblock/pixels for the launch convenience flags) |
| --fullhd | Full | render MODE (halfblock/pixels for the launch convenience flags) |
| --no-terminal-title | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --render | Full | render MODE (halfblock/pixels for the launch convenience flags) |
| --truecolor | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --color | Full | color SCHEME |
| --colormap | Full | colormap NAME\|native\|save-default |
| --residue-color | Full | residue CHAIN:RES[ICODE] COLOR\|default |
| --mode | Full | style MODE |
| --fetch | Full | fetch IDENTIFIER |
| --panel-server | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --output | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --panel-width | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --panel-height | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --snapshot | Full | export PATH WIDTH HEIGHT; quit when exit-after-export behavior is wanted |
| --export-coordinates | Full | coordinates PATH [SELECTION\|displayed] [FIRST LAST STRIDE] |
| --export-select | Full | coordinates PATH [SELECTION\|displayed] [FIRST LAST STRIDE] |
| --export-range | Full | coordinates PATH [SELECTION\|displayed] [FIRST LAST STRIDE] |
| --export-stride | Full | coordinates PATH [SELECTION\|displayed] [FIRST LAST STRIDE] |
| --export-dir | Full | settings export-dir PATH |
| --screenshot-style | Full | export PATH WIDTH HEIGHT --style pixels\|viewport |
| --quality | Full | set quality VALUE |
| --record-style | Full | record start pixels\|viewport; movie PATH AXIS FRAMES FPS pixels\|viewport |
| --hydrogens | Full | set hydrogens VALUE |
| --silhouette | Full | set silhouette VALUE |
| --flat-colours | Full | set flat-colours VALUE |
| --brightness | Full | set brightness VALUE |
| --silhouette-width | Full | set silhouette-width VALUE |
| --silhouette-depth-jump | Full | set silhouette-depth-jump VALUE |
| --tube-radius-scale | Full | set tube-radius-scale VALUE |
| --bond-scale | Full | set bond-scale VALUE |
| --ion-radius-scale | Full | set ion-radius-scale VALUE |
| --ligand-radius-scale | Full | set ligand-radius-scale VALUE |
| --materials | Full | material load PATH |
| --helix-width | Full | set helix-width VALUE |
| --sheet-width | Full | set sheet-width VALUE |
| --surface-spacing | Full | set surface-spacing VALUE |
| --surface-opacity | Full | set surface-opacity VALUE |
| --snapshot-width | Full | export PATH WIDTH HEIGHT; quit when exit-after-export behavior is wanted |
| --snapshot-height | Full | export PATH WIDTH HEIGHT; quit when exit-after-export behavior is wanted |
| --snapshot-transparent | Full | export PATH WIDTH HEIGHT --transparent |
| --snapshot-interface-chain | Full | analysis interface\|interactions [CHAIN]; export PATH WIDTH HEIGHT |
| --snapshot-interactions | Full | analysis interface\|interactions [CHAIN]; export PATH WIDTH HEIGHT |
| --snapshot-hide-ligands | Full | ligands off; export PATH WIDTH HEIGHT |
| --log | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --no-mouse | Full | settings mouse off |
| --threads | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --help / -h | Process/UI | Launch-only process, terminal, service or help configuration; start a process with the corresponding launch option |
| --version / -V | Full | state.version |

## Viewer capabilities

| Control | Status | Equivalent / boundary |
| --- | --- | --- |
| Beginner tutorial | Process/UI | Guide/editor/installation/terminal/execution mechanics; use the documented interface or launch options |
| Empty startup | Full | open TOPOLOGY [TRAJECTORY ...] or fetch ID after empty launch |
| Topology-only views | Full | open TOPOLOGY [TRAJECTORY ...] |
| Local molecular inputs | Full | open TOPOLOGY [TRAJECTORY ...] |
| Public structures | Full | fetch RCSB_OR_ALPHAFOLD_ID |
| Replace a system | Full | open TOPOLOGY [TRAJECTORY ...] |
| Append trajectories | Full | append PATTERN ...; open accepts explicit patterns/order |
| Wildcards and ordering | Full | append PATTERN ...; open accepts explicit patterns/order |
| Sample during loading | Full | load-stride N; open/append ... --load-stride N |
| Background preparation | Full | open/append/fetch use the same transactional worker; cancel input aborts preparation |
| Rotation reference frame | Full | set rotation-frame molecule\|screen; rotate AXIS DEGREES |
| Frame the molecule | Full | fit; reset; center; pan; zoom |
| Model and screen rotations | Full | set rotation-frame molecule\|screen; rotate AXIS DEGREES |
| Continuous rotation | Full | spin AXIS forward\|reverse\|off; set rotation-speed N |
| Projection and following | Full | projection orthographic\|perspective; set follow on/off |
| Mouse navigation | Full | rotate/pan/zoom reproduce scene changes; settings mouse on/off controls capture. Pointer gestures are UI mechanics |
| System axes | Full | set axes on/off; set axes-position POSITION |
| Playback | Full | play/pause; frame INDEX; speed N; stride N; direction forward\|reverse; loop on/off. Relative seeks compose state.frame and stride |
| Speed and stride | Full | play/pause; frame INDEX; speed N; stride N; direction forward\|reverse; loop on/off. Relative seeks compose state.frame and stride |
| Periodic reconstruction | Full | pbc none\|whole\|continuous; image-reference SELECTION\|none |
| Alignment | Full | fit-selection EXPRESSION\|none; align on/off |
| Periodic cell | Full | box on/off |
| Frame provenance | Full | info; state.source, frame and metrics |
| Protein styles | Full | style MODE; layer add NAME STYLE EXPRESSION |
| Atomic detail | Full | layer add NAME sticks\|spheres EXPRESSION; layer set radius/bond; set hydrogens, bond-scale and ligand/ion radius scales |
| DNA/RNA styles | Full | set nucleotide-style STYLE; layer add NAME ladder\|STYLE EXPRESSION. Pairing uses the same geometry as the menu |
| Terminal renderers | Full | render ascii\|braille\|fine-dots\|octant\|quadrant\|halfblock\|pixels |
| Native pixels | Full | render ascii\|braille\|fine-dots\|octant\|quadrant\|halfblock\|pixels |
| Mesh quality | Full | set quality low\|medium\|high |
| Borders and flat colours | Full | set silhouette, silhouette-width, silhouette-depth-jump and flat-colours |
| Size controls | Full | layer add NAME sticks\|spheres EXPRESSION; layer set radius/bond; set hydrogens, bond-scale and ligand/ion radius scales |
| Visibility | Full | show/hide GROUP_OR_SELECTION; base, ligands and text on/off; set hydrogens on/off |
| Sugar representations | Full | layer add NAME glycan-symbols\|sugar-rings\|lipid-cartoon EXPRESSION |
| Lipid representations | Full | layer add NAME glycan-symbols\|sugar-rings\|lipid-cartoon EXPRESSION |
| Selection expressions | Full | select/add/remove EXPRESSION; queries retain original topology and cell |
| Expression completion | Process/UI | Tab/Shift+Tab and grey previews in the command field; selection tokens complete at the caret |
| Frozen/live groups | Full | group/group-live; group-edit; group-copy; group-toggle; state.groups |
| Edit and duplicate | Full | group/group-live; group-edit; group-copy; group-toggle; state.groups |
| Combined representations | Full | layer set NAME add-style\|remove-style STYLE; optional representation index for appearance edits |
| Independent appearances | Full | layer set NAME FIELD VALUE [REPRESENTATION_INDEX] |
| Shared scene | Full | All layers and visible groups use one camera and coordinate transform |
| Periodic selections | Full | select/add/remove EXPRESSION; queries retain original topology and cell |
| Colour schemes | Full | color SCHEME; state.colors reports active definition and retained calculations |
| Colour picker | Full | background/entity/residue COLOR; named or hex colours accepted. RGB/hue picker navigation is UI mechanics |
| Named colours | Full | background/entity/residue COLOR; named or hex colours accepted. RGB/hue picker navigation is UI mechanics |
| Element palette | Full | palette INDEX; palette load/save; entity element NAME COLOR\|default |
| Colormaps | Full | colormap NAME\|native\|save-default |
| Independent property colouring | Full | layer set NAME FIELD VALUE [REPRESENTATION_INDEX] |
| Exact overrides | Full | residue CHAIN:RES[ICODE] COLOR\|default; residue clear |
| Property definitions | Process/UI | help property and docs/PROPERTIES.md; state.colors and property values report context |
| Confidence colouring | Full | color SCHEME; state.colors reports active definition and retained calculations |
| Presets and creation | Full | material list/create/copy/rename/set/apply; layer set material.FIELD |
| Parameter editing | Full | material list/create/copy/rename/set/apply; layer set material.FIELD |
| Group assignments | Full | material assign GROUP PRESET\|inherit |
| Per-style overrides | Full | layer set NAME FIELD VALUE [REPRESENTATION_INDEX] |
| Neon glow | Full | material neon; material set TARGET glow VALUE |
| Persistent library | Full | material save/load PATH; settings save |
| Interface analysis | Full | analysis interface\|interactions [FOCUS_CHAIN]; analysis off |
| Interaction lines | Full | analysis interface\|interactions [FOCUS_CHAIN]; analysis off |
| Electrostatic potential | Full | color SCHEME; state.colors reports active definition and retained calculations |
| Nucleotide pairing | Full | set nucleotide-style STYLE; layer add NAME ladder\|STYLE EXPRESSION. Pairing uses the same geometry as the menu |
| Complete saved views | Full | save PATH; load PATH; reopen PATH |
| Reuse on another system | Full | apply STATE_FILE |
| Versions and paths | Full | save PATH overwrite relative\|absolute; save-copy SOURCE DESTINATION |
| Compressed states | Full | save PATH; load PATH; reopen PATH |
| Rolling backup | Full | backup now/load/reopen/auto/interval |
| Safe quitting | Full | save PATH followed by quit; bar quit is explicit. Interactive save/discard/cancel prompts remain UI mechanics |
| PNG images | Full | export PATH WIDTH HEIGHT --style pixels\|viewport --quality LEVEL --transparent --overwrite |
| GIF and MP4 | Full | record start/stop/save/discard/status/quality |
| Seamless rotations | Full | movie PATH AXIS FRAMES FPS [STYLE] [--overwrite] |
| Background writing | Full | export/movie/record share background workers; commands acknowledge completion; overwrite must be explicit |
| Local downloads | Process/UI | settings downloads opens the installed client setup; export directory via settings export-dir PATH |
| Headless PNG and panel server | Process/UI | export produces PNG from an existing viewer; headless launch and HTTP server lifecycle use launch flags |
| Task guide | Process/UI | Guide/editor/installation/terminal/execution mechanics; use the documented interface or launch options |
| Fuzzy search | Process/UI | Guide/editor/installation/terminal/execution mechanics; use the documented interface or launch options |
| Text editing | Process/UI | Guide/editor/installation/terminal/execution mechanics; use the documented interface or launch options |
| Keyboard layouts | Full | settings keyboard PROFILE; keys list/bind/load/save/reset |
| Custom bindings | Full | settings keyboard PROFILE; keys list/bind/load/save/reset |
| Portable installation | Process/UI | Mac launcher chooses local or SSH inputs; --remote HOST and --ssh-config configure the remote reader at launch |
| Terminal fonts | Process/UI | Mac launcher selects and restores the Terminal tab font per session; other terminal apps use their configured font |
| Remote execution | Process/UI | Guide/editor/installation/terminal/execution mechanics; use the documented interface or launch options |
| Documentation gallery | Process/UI | Guide/editor/installation/terminal/execution mechanics; use the documented interface or launch options |
| Command bar | Full | help/help all; source PATH; Viewer.command()/run() use the same dispatcher |
| Command files | Full | help/help all; source PATH; Viewer.command()/run() use the same dispatcher |
| Natural-language commands | Full | ask REQUEST; ask retry; ask mode on/off; ask confirm on/off; ask apply; ask cancel; undo/redo |
| Python API | Full | help/help all; source PATH; Viewer.command()/run() use the same dispatcher |

## Menu fields

| Control | Status | Equivalent / boundary |
| --- | --- | --- |
| Background RGB | Full | background COLOR\|default\|random |
| Per-chain RGB | Full | entity chain NAME COLOR\|default\|random |
| Per-ligand RGB | Full | entity ligand NAME COLOR\|default\|random |
| Per-ion RGB | Full | entity ion NAME COLOR\|default\|random |
| Element RGB/default palette | Full | entity element NAME COLOR\|default; palette INDEX |
| Named-color selection | Full | Named colours accepted by background/entity/residue/layer color |
| Colormap selection/editing | Full | colormap NAME\|native\|save-default |
| Copy/paste/random/reset colors | Full | entity get KIND NAME followed by entity KIND NAME COLOR; random/default values; state.appearance |
| Ambient light | Full | material set TARGET ambient VALUE; layer set NAME material.ambient VALUE [INDEX] |
| Diffuse shading | Full | material set TARGET diffuse VALUE; layer set NAME material.diffuse VALUE [INDEX] |
| Highlight strength | Full | material set TARGET specular VALUE; layer set NAME material.specular VALUE [INDEX] |
| Shininess | Full | material set TARGET shininess VALUE; layer set NAME material.shininess VALUE [INDEX] |
| Opacity | Full | layer set NAME opacity VALUE [INDEX] |
| Glow strength | Full | material set TARGET glow VALUE; layer set NAME material.glow VALUE [INDEX] |
| Helix width | Full | set helix-width VALUE |
| Sheet width | Full | set sheet-width VALUE |
| Surface grid spacing | Full | set surface-spacing VALUE |
| Ion radius | Full | set ion-radius-scale VALUE |
| Ligand atom radius | Full | set ligand-radius-scale VALUE |
| Bond width | Full | set bond-scale VALUE; layer set NAME bond VALUE [INDEX] |
| Tube/coil radius | Full | set tube-radius-scale VALUE |
| Whole-view brightness | Full | set brightness VALUE |
| Create | Full | material create NAME |
| Duplicate | Full | material copy SOURCE NAME |
| Rename/update | Full | material rename OLD NEW; material set NAME FIELD VALUE |
| Copy/paste | Full | state.material_library and material copy/set |
| Save library | Full | material save PATH |
| Group assignment | Full | material assign GROUP PRESET |
| Inherit/reset assignment | Full | material assign GROUP inherit |
| Expression | Full | layer set NAME expression EXPRESSION |
| Name | Full | layer set NAME name NEW_NAME |
| Representation | Full | layer set NAME style STYLE [INDEX] |
| Material | Full | layer set NAME material PRESET [INDEX] |
| Colour | Full | layer set NAME color COLOR [INDEX]; layer set NAME scheme SCHEME [INDEX] |
| Opacity | Full | layer set NAME opacity VALUE [INDEX] |
| Radius | Full | layer set NAME radius VALUE [INDEX] |
| Bond width | Full | set bond-scale VALUE; layer set NAME bond VALUE [INDEX] |
| Add/remove combined styles | Full | layer set NAME add-style\|remove-style STYLE |
| PNG path/width/height | Full | export PATH WIDTH HEIGHT |
| PNG transparency | Full | export ... --transparent |
| PNG terminal/pixel appearance | Full | export ... --style viewport\|pixels |
| PNG quality | Full | export ... --quality low\|medium\|high |
| Overwrite confirmation | Full | export/movie --overwrite; save/record save overwrite; existing files are otherwise refused |
| Recording appearance | Full | record start viewport\|pixels |
| Recording mode | Full | record start for live capture; movie for turntable |
| Recording dimensions | Process/UI | Same live viewport dimensions as the recording menu; resize terminal to choose dimensions |
| Recording quality | Full | record quality low\|medium\|high |
| Recording start/stop/discard/save | Full | record start/stop/discard/save |
| Rotation axis/frame count/FPS | Full | movie PATH AXIS FRAMES FPS |
| Coordinate path/selection/frame range/stride | Full | coordinates PATH [SELECTION\|displayed] [FIRST LAST STRIDE] |
| Coordinate cancellation | Full | cancel coordinates |
| Mouse capture | Full | settings mouse on/off |
| Keyboard layout/bindings | Full | settings keyboard PROFILE; keys list/bind/load/save/reset |
| Search wildcards | Full | settings wildcards on/off |
| Silhouettes/width/depth jump | Full | set silhouette, silhouette-width, silhouette-depth-jump |
| Flat colors | Full | set flat-colours on/off |
| Automatic backup enable/interval/now | Full | backup auto on/off; backup interval MINUTES; backup now |
| Axes visible/position | Full | set axes on/off; set axes-position POSITION |
| Save rendering defaults | Full | settings save |
| Download folder/setup | Process/UI | settings downloads invokes client setup; selection of a local folder belongs to the client UI |

## Keyboard and contextual controls

| Control | Status | Equivalent / boundary |
| --- | --- | --- |
| Camera and orientation — h | Full | text on/off |
| Camera and orientation — O | Full | fit |
| Camera and orientation — P | Full | set follow on/off |
| Camera and orientation — Ctrl+R | Full | reset |
| Camera and orientation — + | Full | zoom FACTOR |
| Camera and orientation — - | Full | zoom FACTOR |
| Camera and orientation — o | Full | projection MODE |
| Camera and orientation — Ctrl+B | Full | set rotation-frame FRAME |
| Camera and orientation — left | Full | rotate x\|y\|z DEGREES (signed) |
| Camera and orientation — right | Full | rotate x\|y\|z DEGREES (signed) |
| Camera and orientation — up | Full | rotate x\|y\|z DEGREES (signed) |
| Camera and orientation — down | Full | rotate x\|y\|z DEGREES (signed) |
| Camera and orientation — Shift+Left | Full | rotate x\|y\|z DEGREES (signed) |
| Camera and orientation — Shift+Right | Full | rotate x\|y\|z DEGREES (signed) |
| Camera and orientation — w | Full | pan DX DY |
| Camera and orientation — s | Full | pan DX DY |
| Camera and orientation — a | Full | pan DX DY |
| Camera and orientation — d | Full | pan DX DY |
| Camera and orientation — Q | Full | settings mouse on/off |
| Camera and orientation — Ctrl+A | Full | set axes on/off |
| Camera and orientation — Ctrl+E | Process/UI | Pointer picking or guide navigation; explicit selections and layer commands provide molecular operations |
| Camera and orientation — p | Process/UI | Pointer picking or guide navigation; explicit selections and layer commands provide molecular operations |
| Camera and orientation — k | Process/UI | Pointer picking or guide navigation; explicit selections and layer commands provide molecular operations |
| Camera and orientation — / | Process/UI | help and command entry |
| Camera and orientation — Ctrl+Z | Full | undo |
| Camera and orientation — Ctrl+Y | Full | redo |
| Camera and orientation — Ctrl+Shift+Z | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Continuous rotation — X | Full | spin AXIS forward\|reverse\|off |
| Continuous rotation — Y | Full | spin AXIS forward\|reverse\|off |
| Continuous rotation — Z | Full | spin AXIS forward\|reverse\|off |
| Continuous rotation — 7 | Full | spin AXIS forward\|reverse\|off |
| Continuous rotation — 8 | Full | spin AXIS forward\|reverse\|off |
| Continuous rotation — 9 | Full | spin AXIS forward\|reverse\|off |
| Continuous rotation — 5 | Full | set rotation-speed N |
| Continuous rotation — 6 | Full | set rotation-speed N |
| Continuous rotation — z | Full | spin off |
| Playback and frames — space | Full | play/pause |
| Playback and frames — F | Full | direction forward; play |
| Playback and frames — R | Full | direction forward\|reverse |
| Playback and frames — Ctrl+L | Full | loop on/off |
| Playback and frames — comma | Full | frame INDEX; derive relative/end target from state.frame, frames and playback.stride |
| Playback and frames — period | Full | frame INDEX; derive relative/end target from state.frame, frames and playback.stride |
| Playback and frames — pageup | Full | frame INDEX; derive relative/end target from state.frame, frames and playback.stride |
| Playback and frames — pagedown | Full | frame INDEX; derive relative/end target from state.frame, frames and playback.stride |
| Playback and frames — home | Full | frame INDEX; derive relative/end target from state.frame, frames and playback.stride |
| Playback and frames — end | Full | frame INDEX; derive relative/end target from state.frame, frames and playback.stride |
| Playback and frames — t | Full | frame INDEX |
| Playback and frames — 1 | Full | speed N |
| Playback and frames — 2 | Full | speed N |
| Playback and frames — 0 | Full | pause |
| Playback and frames — Ctrl+K | Full | stride N |
| Playback and frames — 3 | Full | stride N |
| Playback and frames — 4 | Full | stride N |
| Playback and frames — A | Full | align on/off |
| Appearance and analysis — v | Full | style MODE |
| Appearance and analysis — m | Full | render MODE |
| Appearance and analysis — Ctrl+P | Full | render pixels |
| Appearance and analysis — c | Full | color SCHEME |
| Appearance and analysis — C | Full | palette INDEX |
| Appearance and analysis — b | Full | set silhouette on/off |
| Appearance and analysis — U | Full | set flat-colours on/off |
| Appearance and analysis — J | Full | set hydrogens on/off |
| Appearance and analysis — g | Full | ligands on/off |
| Appearance and analysis — B | Full | box on/off |
| Appearance and analysis — [ | Full | set chain INDEX |
| Appearance and analysis — ] | Full | set chain INDEX |
| Appearance and analysis — f | Full | analysis interface\|off |
| Appearance and analysis — I | Full | analysis interactions\|off |
| Appearance and analysis — Ctrl+W | Full | set images.counts ARRAY; set images.symmetric on/off |
| Open windows and export — G | Full | select/add/remove/group/group-live/group-edit/group-copy/show/hide; state.groups |
| Open windows and export — L | Full | layer add/set/copy/show/hide/delete |
| Open windows and export — M | Full | material commands; get/set material fields |
| Open windows and export — E | Full | background/entity/residue/colormap/palette |
| Open windows and export — N | Full | set nucleotide-style STYLE |
| Open windows and export — S | Full | save/load/reopen/apply/save-copy; backup |
| Open windows and export — H | Full | export PATH WIDTH HEIGHT |
| Open windows and export — V | Full | record commands; movie |
| Open windows and export — W | Full | record start STYLE |
| Open windows and export — D | Full | settings, keys and backup commands |
| Open inputs and shared menu commands — Ctrl+O | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Up / Down | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Home / End | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Space | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Ctrl+N | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Ctrl+D | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Ctrl+S | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Ctrl+R | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Ctrl+Q | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Open inputs and shared menu commands — Esc | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Ctrl+F | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — u | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — L | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Tab | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Space | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Delete | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Space | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Esc | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Groups and representation layers — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Ctrl+F | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — c / v | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Shift+R | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Ctrl+R | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Ctrl+S | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Enter / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Up / Down | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Shift+Left / Shift+Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Enter / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Left / Right / Up / Down | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Esc | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Colours and element palette — Type a name | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Ctrl+F | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Up / Down | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Ctrl+N | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Ctrl+D | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — c / v | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Ctrl+S | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Materials and geometry — Ctrl+R | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — Ctrl+F | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — Ctrl+N | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — Ctrl+D | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — Ctrl+S | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — Ctrl+O | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — a | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — Shift+O | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — p | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — Ctrl+R | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Saved views and backups — Left / Right, Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Ctrl+F | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Up / Down | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Ctrl+Q | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Ctrl+R | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Space | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Esc | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| PNG, recording and viewer settings — Ctrl+S | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Keyboard binding editor — Ctrl+F | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Keyboard binding editor — Enter / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Keyboard binding editor — Ctrl+U, Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Keyboard binding editor — Ctrl+R | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Keyboard binding editor — Ctrl+O | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Keyboard binding editor — Ctrl+S | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Keyboard binding editor — Esc | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Ctrl+Left / Ctrl+Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Home / End | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Backspace / Delete | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Ctrl+Backspace / Ctrl+Delete | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Shift+Backspace / Shift+Delete | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Ctrl+U | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Ctrl+A / Ctrl+E | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Ctrl+Home / Ctrl+End | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Alt+Left / Alt+Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Alt+Backspace / Alt+Delete | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Text editing in every field — Ctrl+W / Ctrl+H | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide, search and quitting — Ctrl+G | Process/UI | Pointer picking or guide navigation; explicit selections and layer commands provide molecular operations |
| Guide, search and quitting — escape | Process/UI | Pointer picking or guide navigation; explicit selections and layer commands provide molecular operations |
| Guide, search and quitting — Ctrl+C | Full | save PATH and/or quit |
| Guide, search and quitting — Ctrl+X | Full | quit |
| Guide and fuzzy-search navigation — Ctrl+F | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide and fuzzy-search navigation — Type text | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide and fuzzy-search navigation — Up / Down | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide and fuzzy-search navigation — Enter | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide and fuzzy-search navigation — Left / Right | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide and fuzzy-search navigation — PageUp / PageDown | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide and fuzzy-search navigation — Home / End | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide and fuzzy-search navigation — Ctrl+U | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide and fuzzy-search navigation — Esc | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |
| Guide and fuzzy-search navigation — Ctrl+T | Process/UI | Pointer picking or guide navigation; explicit selections and layer commands provide molecular operations |
| Guide and fuzzy-search navigation — D → Search wildcards | Process/UI | Contextual navigation, text entry, preview, clipboard, confirmation or menu focus; domain controls are mapped in the feature and menu-field inventories |

## Language input controls

`ask mode on` keeps command-bar input in natural language until Esc or
`ask mode off`. Reviewed commands remain literal. Ctrl+R in the bar maps to
`ask retry`, which always returns a proposal for review.
