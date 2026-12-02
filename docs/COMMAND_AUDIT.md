# Command coverage audit

Baseline: **v0.10.1**, source `b82c5b55594537779fa991e587bd20a2a070d9ed`. This audit describes the released implementation; it does not add missing commands.

## Findings

- **Projection: supported.** `projection perspective` and `projection orthographic`; launch option `--projection`. Python: `view.command("projection perspective")`. No dedicated Python `projection()` method.
- **Background color: missing from commands and launch flags.** E → Background changes it in the viewer. There is no `background` command, `color background` form or `--background` flag. Saved-view restoration is indirect.
- **State inspection is incomplete.** `state.camera.projection` is present, but background/appearance, group catalogue, playback speed/direction/loop/stride, analysis settings, source provenance and rendering parameters are not fully reported.
- The bar, command files and generic Python `command()`/`run()` share the same dispatcher and therefore the same missing operations. A Python wrapper cannot expose a missing dispatcher command.
- Full parity is absent. Highest-impact gaps include background/entity colors, render/geometry parameters, playback direction/loop/stride, input management, PBC/alignment/analysis setup, group/style editing, coordinate/video export and backup/settings controls.

## Method and classifications

The audit inventories all launch fields (including hidden FPS compatibility), both built-in CLI actions, all shortcut rows and all feature rows from the bundled catalogue. Nested source-level fields are listed separately so broad menu headings do not hide parameters. These inventories overlap: their counts must not be added or interpreted as a single completeness percentage.

**Full**: equivalent domain behavior exists, sometimes as a composition or a client-side calculation. **Partial**: only a subset exists. **Missing**: no direct operation. **Process/UI**: process setup, installation, preferences or UI mechanics, separately identified rather than presented as molecular setters. A dedicated Python convenience method is not required when generic `command()` supports the operation.

Static evidence: exhaustive `Command` enum/parser/executor in [commands.rs](../src/commands.rs), [launch and event handlers](../src/main.rs), bundled [reference catalogue](../assets/guide-reference.json), [Python client](../python/trajcli/__init__.py) and the source paths listed below. Source hashes and every inventory row are in [command-coverage.json](command-coverage.json). `python3 scripts/check_command_audit.py` detects inventory/source drift. Runtime [probe results](command-audit-runtime.json) verify both projection values and rejection of background commands; they do not claim to exercise every row. The snapshot hashes are verified against the audited Git revision, while current launch/shortcut/feature/command inventories are checked for drift.

## Inventory counts

- launch: 91 rows — Full: 15, Missing: 51, Partial: 9, Process/UI: 16
- shortcuts: 183 rows — Full: 37, Missing: 86, Partial: 16, Process/UI: 44
- features: 85 rows — Full: 14, Missing: 39, Partial: 22, Process/UI: 10
- menu fields: 60 rows — Full: 1, Missing: 54, Partial: 5

- Canonical top-level commands: 31. Python public methods: 19.

## Direct command catalogue

All commands below are also available through `view.command(...)`; `colour` aliases `color`. Help is immediate/read-only. Other commands execute serially; failures stop a batch without undoing earlier successful changes.

| Command | Accepted syntax |
| --- | --- |
| `help` | help [COMMAND / all] |
| `state` | state |
| `select` | select EXPRESSION |
| `add` | add EXPRESSION |
| `remove` | remove EXPRESSION |
| `group` | group NAME EXPRESSION (add a fixed group) |
| `group-live` | group-live NAME EXPRESSION (add a group updated each frame) |
| `style` | style backbone / tube / cartoon / newcartoon / wireframe / surface |
| `color` | color structure / element / chain / bfactor / rainbow / plddt / hydrophobicity / restype / charge / potential / nucleotide |
| `material` | material PRESET |
| `render` | render ascii / braille / fine-dots / octant / quadrant / halfblock / pixels |
| `layer` | layer add NAME STYLE EXPRESSION; layer color NAME #RRGGBB; layer material NAME PRESET; layer show / hide / delete NAME |
| `base` | base on / off |
| `rotate` | rotate x / y / z DEGREES |
| `pan` | pan DX DY (viewport units) |
| `zoom` | zoom FACTOR |
| `fit` | fit |
| `reset` | reset |
| `projection` | projection orthographic / perspective |
| `spin` | spin on / off |
| `box` | box on / off |
| `text` | text on / off |
| `ligands` | ligands on / off |
| `play` | play |
| `pause` | pause |
| `frame` | frame INDEX (zero-based) |
| `speed` | speed 0..10 |
| `save` | save PATH (saved view, no overwrite) |
| `load` | load PATH (restore view on current source) |
| `export` | export PATH.png [WIDTH HEIGHT] (pixel rendering, no overwrite) |
| `source` | source PATH (run a command file) |

Important limits: frames are zero-based; `speed` is 0–10; `rotate` takes degrees and uses the existing reference frame; `zoom` is multiplicative; `spin` only starts forward Y rotation but `spin off` stops all axes. Layers only draw loaded atoms, so use `add` for excluded atoms. Named groups support creation but not the full editor lifecycle. `save`/`export` refuse overwrite; `load` restores on the current source. Pixel PNG export uses current quality, is opaque and leaves the viewer open. State files can preserve settings that have no individual command; that does not constitute direct coverage.

## Python surface

`command()`, `run()`, `source()`, `state()`, `select()`, `style()`, `color()`, `material()`, `layer()`, `layer_color()`, `rotate()`, `zoom()`, `fit()`, `frame()`, `play()`, `pause()`, `save()`, `load()`, `export()`.

There are no dedicated projection, pan, spin, render, background, layer-material/show/delete or speed wrappers. Supported operations in that list remain usable through `command()`; background remains unsupported.

## Launch options

| Area / control | Status | Equivalent or gap |
| --- | --- | --- |
| --script | Full | source FILE / the same command dispatcher; --command is launch-time submission |
| --command | Full | source FILE / the same command dispatcher; --command is launch-time submission |
| --control-socket | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --tutorial | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --no-tutorial | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --load-state | Partial | load PATH restores on the current source; cannot reopen referenced source files |
| --backup | Missing | No restore-latest/reopen/apply-settings command; load is an exact current-source restore |
| --apply-state | Missing | No restore-latest/reopen/apply-settings command; load is an exact current-source restore |
| FILE | Missing | No input open/fetch/append/review command; use launch options or Ctrl+O |
| TRAJECTORY... | Missing | No input open/fetch/append/review command; use launch options or Ctrl+O |
| --append-trajectory | Missing | No input open/fetch/append/review command; use launch options or Ctrl+O |
| --yes | Missing | No input open/fetch/append/review command; use launch options or Ctrl+O |
| --trajectory | Missing | No input open/fetch/append/review command; use launch options or Ctrl+O |
| --python | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --select | Full | select EXPRESSION |
| --align | Missing | No direct command for this option; existing launch option/menu remains available |
| --pbc | Missing | No direct command for this option; existing launch option/menu remains available |
| --box | Full | box on/off |
| --no-box | Full | box on/off |
| --image-reference | Missing | No direct command for this option; existing launch option/menu remains available |
| --contact-a | Missing | No direct command for this option; existing launch option/menu remains available |
| --contact-b | Missing | No direct command for this option; existing launch option/menu remains available |
| --contact-cutoff | Missing | No direct command for this option; existing launch option/menu remains available |
| --speed | Full | speed N / frame INDEX / projection orthographic / perspective |
| --fps | Partial | speed N is available; no legacy FPS-to-speed conversion command |
| --stride | Missing | No direct command for this option; existing launch option/menu remains available |
| --load-stride | Missing | No direct command for this option; existing launch option/menu remains available |
| --axes | Missing | No direct command for this option; existing launch option/menu remains available |
| --axes-position | Missing | No direct command for this option; existing launch option/menu remains available |
| --nucleotide-style | Missing | No direct command for this option; existing launch option/menu remains available |
| --no-water-cache | Missing | No direct command for this option; existing launch option/menu remains available |
| --keys | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --keyboard-layout | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --bind | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --projection | Full | speed N / frame INDEX / projection orthographic / perspective |
| --ions-cutoff | Missing | No direct command for this option; existing launch option/menu remains available |
| --ions-around | Missing | No direct command for this option; existing launch option/menu remains available |
| --reverse | Missing | No direct command for this option; existing launch option/menu remains available |
| --no-loop | Missing | No direct command for this option; existing launch option/menu remains available |
| --frame | Full | speed N / frame INDEX / projection orthographic / perspective |
| --trajectory-info | Partial | state gives selected display state; topology mapping, frame metrics and full provenance are absent |
| --detail | Missing | No direct command for this option; existing launch option/menu remains available |
| --hd | Full | render MODE; pixels requires terminal graphics; hd maps to halfblock |
| --fullhd | Full | render MODE; pixels requires terminal graphics; hd maps to halfblock |
| --no-terminal-title | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --render | Full | render MODE; pixels requires terminal graphics; hd maps to halfblock |
| --truecolor | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --color | Full | color SCHEME; electrostatic is named potential in the bar |
| --colormap | Missing | No direct command for this option; existing launch option/menu remains available |
| --residue-color | Missing | No direct command for this option; existing launch option/menu remains available |
| --mode | Full | style MODE |
| --fetch | Missing | No input open/fetch/append/review command; use launch options or Ctrl+O |
| --panel-server | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --output | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --panel-width | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --panel-height | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --snapshot | Partial | export PATH.png [WIDTH HEIGHT] renders pixels; interactive viewer remains open |
| --export-coordinates | Missing | No direct command for this option; existing launch option/menu remains available |
| --export-select | Partial | select changes the displayed subset, but there is no coordinate-export command or separate export selection |
| --export-range | Missing | No direct command for this option; existing launch option/menu remains available |
| --export-stride | Missing | No direct command for this option; existing launch option/menu remains available |
| --export-dir | Missing | No direct command for this option; existing launch option/menu remains available |
| --screenshot-style | Partial | export always uses Pixels; no terminal-view choice |
| --quality | Missing | No direct command for this option; existing launch option/menu remains available |
| --record-style | Missing | No direct command for this option; existing launch option/menu remains available |
| --hydrogens | Missing | No direct command for this option; existing launch option/menu remains available |
| --silhouette | Missing | No direct command for this option; existing launch option/menu remains available |
| --flat-colours | Missing | No direct command for this option; existing launch option/menu remains available |
| --brightness | Missing | No direct command for this option; existing launch option/menu remains available |
| --silhouette-width | Missing | No direct command for this option; existing launch option/menu remains available |
| --silhouette-depth-jump | Missing | No direct command for this option; existing launch option/menu remains available |
| --tube-radius-scale | Missing | No direct command for this option; existing launch option/menu remains available |
| --bond-scale | Missing | No direct command for this option; existing launch option/menu remains available |
| --ion-radius-scale | Missing | No direct command for this option; existing launch option/menu remains available |
| --ligand-radius-scale | Missing | No direct command for this option; existing launch option/menu remains available |
| --materials | Missing | No direct command for this option; existing launch option/menu remains available |
| --helix-width | Missing | No direct command for this option; existing launch option/menu remains available |
| --sheet-width | Missing | No direct command for this option; existing launch option/menu remains available |
| --surface-spacing | Missing | No direct command for this option; existing launch option/menu remains available |
| --surface-opacity | Missing | No direct command for this option; existing launch option/menu remains available |
| --snapshot-width | Partial | export PATH.png [WIDTH HEIGHT] renders pixels; interactive viewer remains open |
| --snapshot-height | Partial | export PATH.png [WIDTH HEIGHT] renders pixels; interactive viewer remains open |
| --snapshot-transparent | Missing | No transparent-export or interface-analysis command |
| --snapshot-interface-chain | Missing | No transparent-export or interface-analysis command |
| --snapshot-interactions | Missing | No transparent-export or interface-analysis command |
| --snapshot-hide-ligands | Full | ligands off then export |
| --log | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --no-mouse | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --threads | Process/UI | Process/service/terminal setup or UI preference; no in-bar equivalent. Some have viewer settings controls |
| --help / -h | Partial | help lists the bar API, not the launch-option help |
| --version / -V | Full | state.version |

## Documented viewer capabilities

| Area / control | Status | Equivalent or gap |
| --- | --- | --- |
| Open and manage inputs — Beginner tutorial: Startup walkthrough with active shortcuts, remembered Don't show again and Ctrl+T to reopen. --tutorial forces it; --no-tutorial skips this launch. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Open and manage inputs — Empty startup: Start without data and load inputs inside the viewer. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Open and manage inputs — Topology-only views: Inspect a static structure without a trajectory. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Open and manage inputs — Local molecular inputs: PDB/mmCIF/XYZ structures and topology/coordinate formats supported by the trajectory reader, including TPR/XTC. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Open and manage inputs — Public structures: Retrieve RCSB PDB IDs and available AlphaFold DB models using UniProt accessions, isoforms or explicit model IDs; cache downloads on the viewer host. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Open and manage inputs — Replace a system: Open a different topology with optional trajectories; Save backup/Discard/Cancel protects the previous session. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Open and manage inputs — Append trajectories: Load additional trajectories against the current topology with atom-count/order checks and source-file/frame labels. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Open and manage inputs — Wildcards and ordering: Accept ?, * and recursive ** patterns; show the resolved file list/order and require confirmation before loading. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Open and manage inputs — Sample during loading: Load every Nth source frame through the CLI or Open dialog; appends can use a separate interval. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Open and manage inputs — Background preparation: Show frame-loading progress and commit a successfully prepared replacement/append as one transaction. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Orient and navigate — Rotation reference frame: Switch between fixed screen axes (default) and moving molecular axes; rotation keys, mouse and spin use that frame. Saved views retain it. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Orient and navigate — Frame the molecule: Centre, fit, reset, pan and zoom without modifying source coordinates. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Orient and navigate — Model and screen rotations: Arrows pitch/yaw; Shift+Left/Right roll. Switch the whole set between screen-fixed and moving molecule axes. | Partial | rotate x/y/z DEGREES; cannot choose the screen/molecule rotation reference frame |
| Orient and navigate — Continuous rotation: Combine forward/reverse X/Y/Z rotation with adjustable speed, independent of trajectory playback. | Partial | spin on/off controls Y forward rotation; no per-axis spin, direction or speed setters |
| Orient and navigate — Projection and following: Switch orthographic/perspective projection and optionally follow the geometry centre. | Partial | projection orthographic/perspective works; follow-center toggle missing |
| Orient and navigate — Mouse navigation: Capture mouse input for rotation, panning and zoom; disable capture to select terminal text. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Orient and navigate — System axes: Show labelled red/yellow/blue X/Y/Z vectors at corners or edge centres. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Play and analyse trajectories — Playback: Pause/play, reverse, loop/once, step by one/ten frames and seek using displayed 1-based frame numbers. | Partial | play/pause and absolute zero-based frame seek; no reverse, forward-direction, loop or relative-step commands |
| Play and analyse trajectories — Speed and stride: Adjust playback speed separately from frame stride and loading-time sampling. | Partial | speed 0..10; playback stride missing |
| Play and analyse trajectories — Periodic reconstruction: Use continuous/whole/no reconstruction; continuous sampling can process intermediate source frames when needed. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Play and analyse trajectories — Alignment: Align to a configured atom selection and toggle it during playback. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Play and analyse trajectories — Periodic cell: Show a valid cell automatically, toggle its complete outline and preserve camera framing. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Play and analyse trajectories — Frame provenance: Display trajectory filename, local source frame and simulation time for each loaded segment. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Represent molecules — Protein styles: Backbone, Tube, Cartoon, NewCartoon, Wireframe and standalone Surface. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Represent molecules — Atomic detail: Ball and stick and Spheres for ligands, ions, polymers or arbitrary atom selections. | Partial | layer add with sticks/spheres; sizes, hydrogens and other atomic controls missing |
| Represent molecules — DNA/RNA styles: Plain, Filled, Slab, Tube/Slab, Tube/Ellipsoid, Tube/Muffler, Ladder and Stubs; choose globally or per layer. | Partial | layer add supports all eight nucleotide styles; no global nucleotide-style setter |
| Represent molecules — Terminal renderers: Braille, denser FineDots, Octant, Quadrant, shaded half-blocks and ASCII. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Represent molecules — Native pixels: Automatically detect Kitty/Sixel/iTerm2 graphics and cell size; select pixel graphics without supplying a manual resolution flag. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Represent molecules — Mesh quality: Low/Medium/High geometric detail, independent of output pixel dimensions. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Represent molecules — Borders and flat colours: Live silhouettes with width/depth controls; flat/unlit colours avoid lighting and depth shading. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Represent molecules — Size controls: Per-style atom radii, bond widths and tube/cartoon dimensions; global ligand/ion controls. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Represent molecules — Visibility: Toggle hydrogens, loaded ligands/ions and the base representation independently. | Partial | base/text/box/ligands on/off; hydrogen visibility missing |
| Represent molecules — Sugar representations: 3D SNFG shape/colour symbols and filled covalent sugar rings for recognised residues; incomplete rings retain atomic detail. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Represent molecules — Lipid representations: Headgroup spheres and skeletal tails/sterol rings from supplied connectivity, with conservative intra-residue distance fallback. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Select groups and combine styles — Selection expressions: Select atom/index, residue, chain, segment, molecule type and species; combine Boolean and distance expressions with explicit Å/nm units. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Select groups and combine styles — Expression completion: Complete selections at the caret with Tab. | Partial | command-name Tab completion only; selection-expression completion exists in G/L editors |
| Select groups and combine styles — Frozen/live groups: Choose fixed atom membership by default or recompute custom selections each frame; see the update checkbox in the list. | Partial | create fixed or live groups; no group list/edit/rename/duplicate/delete or recompute-toggle command |
| Select groups and combine styles — Edit and duplicate: Copy groups or layers and change their expressions/names independently. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Select groups and combine styles — Combined representations: Attach several styles to one selection, add/remove styles without duplicating that selection. | Partial | one initial representation per layer; no add/remove styles within the same layer |
| Select groups and combine styles — Independent appearances: Each combined style keeps its own colour scheme, exact colour, material, opacity and size controls. | Partial | layer color RGB and material preset; no per-style property map/opacity/radius/bond settings |
| Select groups and combine styles — Shared scene: Layers share camera and depth buffers in the live view and exports; the base view can be hidden. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Select groups and combine styles — Periodic selections: Distance-based trajectory selections use the current periodic cell; missing cells are reported. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Choose colours — Colour schemes: Structure, element, chain, B-factor, sequence/rainbow, pLDDT, nucleotide, hydrophobicity, residue charge, electrostatic potential and VMD residue type (basic blue, acidic red, polar green, nonpolar white). | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Choose colours — Colour picker: Named swatches, hex input, RGB sliders, hue and a 2D saturation/brightness map with live preview and cancellation. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Choose colours — Named colours: Fuzzy-find standard CSS/Tableau colour names. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Choose colours — Element palette: Edit all 118 elements, reset defaults, save for later sessions and embed choices in saved views/backups. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Choose colours — Colormaps: Search 182 bundled Matplotlib maps, including reversed variants; no Matplotlib runtime dependency. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Choose colours — Independent property colouring: Assign separate schemes to different groups/styles, such as hydrophobicity Surface and potential NewCartoon. | Partial | global color SCHEME exists; per-layer/per-style property choice missing |
| Choose colours — Exact overrides: Choose background/entity/residue/style colours; copy/paste entity colours or randomise an entity colour. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Choose colours — Property definitions: Hydrophobicity uses Kyte–Doolittle teal–white–ochre; charge/potential use red–white–blue. Potential labels whether complete topology partial charges or a formal-charge approximation is used. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Choose colours — Confidence colouring: Use AlphaFold pLDDT bands; predicted confidence is not an experimental B-factor or binding measurement. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Create and assign materials — Presets and creation: Matte, Translucent matte, Soft matte, Satin, Glossy, Neon and Unlit; create fresh presets or duplicate/edit existing ones. | Partial | material PRESET and layer material NAME PRESET; preset creation/duplication missing |
| Create and assign materials — Parameter editing: Sliders, coarse steps, exact numeric entry and copy/paste for ambient/diffuse/specular, shininess, opacity and glow. General has Brightness (whole view): 0.25–3, neutral at 1; reset with Ctrl+R. This display adjustment preserves the scientific colour map; high values can clip highlights. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Create and assign materials — Group assignments: Apply materials to existing geometry by selection; later stored group assignments win overlaps. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Create and assign materials — Per-style overrides: An explicit style material overrides group assignments; Inherit falls back to a matching group or category default. | Partial | one newly created layer can receive a material; combined-style override editing missing |
| Create and assign materials — Neon glow: Soft bloom in pixel renders and an approximation in text views; glow strength is independently adjustable. | Partial | can choose existing Neon preset; glow-strength parameter missing |
| Create and assign materials — Persistent library: Save custom materials on the viewer host, use a shared library path, and embed used materials in saved views. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Inspect contacts and properties — Interface analysis: Analyse contacts for the selected chain; use the current periodic cell when available. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Inspect contacts and properties — Interaction lines: Show distance/element-based interaction classifications; these are heuristics, not measured affinity. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Inspect contacts and properties — Electrostatic potential: Compute a Coulombic potential using the documented charge/dielectric assumptions; it is not a Poisson–Boltzmann calculation. | Partial | color potential selects the existing field coloring; analysis parameters/diagnostics are not exposed |
| Inspect contacts and properties — Nucleotide pairing: Ladder depiction matches compatible bases by heavy-atom geometry; it is not a hydrogen-bond analysis. | Partial | ladder layer style invokes existing geometry; no pairing inspect/configure operation |
| Save, reuse and recover — Complete saved views: Preserve orientation, camera/framing, exact frame, representations, colours, groups, materials and referenced input files. | Partial | save/load current-source exact state; reopen referenced files and apply-settings missing |
| Save, reuse and recover — Reuse on another system: Apply saved settings to currently loaded data or reopen the recorded topology/trajectories. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Save, reuse and recover — Versions and paths: Duplicate/overwrite named versions; choose relative or absolute input paths. | Partial | save/load explicit paths; no version browse/duplicate/overwrite/path-mode controls |
| Save, reuse and recover — Compressed states: Compress/decompress state files transparently; trajectories are referenced, not embedded. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Save, reuse and recover — Rolling backup: Optional periodic full-session backup, initially every five minutes and off for new users; overwrite one latest file and restore with --backup or inside S. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Save, reuse and recover — Safe quitting: Offer save/discard/cancel on normal quit, with a separate immediate-exit shortcut. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Export and share — PNG images: Save the actual terminal viewport or a smooth pixel render, with resolution, mesh-quality and transparency controls. | Partial | export pixel PNG dimensions; no terminal-view capture, transparency, export quality or overwrite controls |
| Export and share — GIF and MP4: Record playback/rotation; GIF is built in and MP4 uses optional FFmpeg. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Export and share — Seamless rotations: Render one full turn with configurable axis/frame count/rate and no duplicate endpoint; retain the live camera. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Export and share — Background writing: Requested image/video writes finish in the background and report success/failure; replace-file prompts default to No. | Partial | PNG worker completion is awaited; no video, overwrite prompt control or cancel command |
| Export and share — Local downloads: Optional client companion transfers completed exports to a chosen local folder while computation/data remain on the remote host. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Export and share — Headless PNG and panel server: Render snapshots without terminal setup; an NDJSON panel server supports persistent programmatic render sessions. | Missing | No complete direct bar operation; see the launch, shortcut and menu-field matrices |
| Find, customise and install — Task guide: Compact topic overview ordered from orientation to saving, with a complete shortcut page and functionality index. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Find, customise and install — Fuzzy search: Find help text, menu entries, groups, styles, presets, colours, files, views and settings; query editing shares the standard text editor. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Find, customise and install — Text editing: Underlined caret, character/word navigation, punctuation-aware deletion, whole-field clearing and UTF-8-safe edits. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Find, customise and install — Keyboard layouts: English and Swiss German profiles, with the user's remembered preference taking priority. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Find, customise and install — Custom bindings: Edit keys in D; import/review/share JSON maps; apply live with collision checks and persist across sessions. CLI --keys/--bind remain available. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Find, customise and install — Portable installation: Prebuilt macOS/Linux bundles and a private Python environment; optional source toolchain, fonts and video support. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Find, customise and install — Terminal fonts: Optional local font companion restores the original shell font; macOS Terminal has fitted even sizes from 6–20 pt. GNOME Console has an optional app-wide font helper. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Find, customise and install — Remote execution: Read trajectories beside their storage, use Slurm CPU allocation where appropriate, or explicitly choose permitted local execution. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Find, customise and install — Documentation gallery: Browse curated rendered/terminal comparisons and movies on one page, with reproducible input/settings provenance. | Process/UI | UI mechanics, preferences, installation or execution environment; not molecular scripting operations |
| Commands and scripting — Command bar: Press / for commands. help lists every command name; help NAME shows syntax; help all shows the full reference. Long results display scrolling controls (Mac: Fn+Up/Down). | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Commands and scripting — Command files: Run command files with --script PATH or source PATH. Commands execute in order and stop on the first error. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |
| Commands and scripting — Python API: The optional --control-socket PATH accepts commands from the Python client through a private Unix socket. See docs/SCRIPTING.md for setup and examples. | Full | Use the corresponding documented bar commands; Python command()/run() shares the dispatcher |

## Nested menu fields

| Area / control | Status | Equivalent or gap |
| --- | --- | --- |
| Appearance — Background RGB | Missing | No direct command; E appearance menu. Loading a preconfigured saved view is indirect restoration, not a setter (source: src/appearance.rs; src/colour_picker.rs; src/elements.rs) |
| Appearance — Per-chain RGB | Missing | No direct command; E appearance menu. Loading a preconfigured saved view is indirect restoration, not a setter (source: src/appearance.rs; src/colour_picker.rs; src/elements.rs) |
| Appearance — Per-ligand RGB | Missing | No direct command; E appearance menu. Loading a preconfigured saved view is indirect restoration, not a setter (source: src/appearance.rs; src/colour_picker.rs; src/elements.rs) |
| Appearance — Per-ion RGB | Missing | No direct command; E appearance menu. Loading a preconfigured saved view is indirect restoration, not a setter (source: src/appearance.rs; src/colour_picker.rs; src/elements.rs) |
| Appearance — Element RGB/default palette | Missing | No direct command; E appearance menu. Loading a preconfigured saved view is indirect restoration, not a setter (source: src/appearance.rs; src/colour_picker.rs; src/elements.rs) |
| Appearance — Named-color selection | Missing | No direct command; E appearance menu. Loading a preconfigured saved view is indirect restoration, not a setter (source: src/appearance.rs; src/colour_picker.rs; src/elements.rs) |
| Appearance — Colormap selection/editing | Missing | No direct command; E appearance menu. Loading a preconfigured saved view is indirect restoration, not a setter (source: src/appearance.rs; src/colour_picker.rs; src/elements.rs) |
| Appearance — Copy/paste/random/reset colors | Missing | No direct command; E appearance menu. Loading a preconfigured saved view is indirect restoration, not a setter (source: src/appearance.rs; src/colour_picker.rs; src/elements.rs) |
| Material parameters — Ambient light | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Diffuse shading | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Highlight strength | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Shininess | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Opacity | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Glow strength | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Helix width | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Sheet width | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Surface grid spacing | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Ion radius | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Ligand atom radius | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Bond width | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Tube/coil radius | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material parameters — Whole-view brightness | Missing | Existing presets can be applied, but these numeric fields cannot be set through commands (source: src/material_menu.rs) |
| Material library — Create | Missing | material PRESET only applies a preset globally; no library-management/group-assignment operations (source: src/materials.rs; src/group_material_menu.rs) |
| Material library — Duplicate | Missing | material PRESET only applies a preset globally; no library-management/group-assignment operations (source: src/materials.rs; src/group_material_menu.rs) |
| Material library — Rename/update | Missing | material PRESET only applies a preset globally; no library-management/group-assignment operations (source: src/materials.rs; src/group_material_menu.rs) |
| Material library — Copy/paste | Missing | material PRESET only applies a preset globally; no library-management/group-assignment operations (source: src/materials.rs; src/group_material_menu.rs) |
| Material library — Save library | Missing | material PRESET only applies a preset globally; no library-management/group-assignment operations (source: src/materials.rs; src/group_material_menu.rs) |
| Material library — Group assignment | Missing | material PRESET only applies a preset globally; no library-management/group-assignment operations (source: src/materials.rs; src/group_material_menu.rs) |
| Material library — Inherit/reset assignment | Missing | material PRESET only applies a preset globally; no library-management/group-assignment operations (source: src/materials.rs; src/group_material_menu.rs) |
| Layer fields — Expression | Partial | Values can be supplied on creation; material and fixed RGB can be changed later. No expression/name/style editing or per-style property/element-color selection (source: src/layer_menu.rs; src/commands.rs) |
| Layer fields — Name | Partial | Values can be supplied on creation; material and fixed RGB can be changed later. No expression/name/style editing or per-style property/element-color selection (source: src/layer_menu.rs; src/commands.rs) |
| Layer fields — Representation | Partial | Values can be supplied on creation; material and fixed RGB can be changed later. No expression/name/style editing or per-style property/element-color selection (source: src/layer_menu.rs; src/commands.rs) |
| Layer fields — Material | Partial | Values can be supplied on creation; material and fixed RGB can be changed later. No expression/name/style editing or per-style property/element-color selection (source: src/layer_menu.rs; src/commands.rs) |
| Layer fields — Colour | Partial | Values can be supplied on creation; material and fixed RGB can be changed later. No expression/name/style editing or per-style property/element-color selection (source: src/layer_menu.rs; src/commands.rs) |
| Layer fields — Opacity | Missing | No direct command (source: src/layer_menu.rs) |
| Layer fields — Radius | Missing | No direct command (source: src/layer_menu.rs) |
| Layer fields — Bond width | Missing | No direct command (source: src/layer_menu.rs) |
| Layer fields — Add/remove combined styles | Missing | No direct command (source: src/layer_menu.rs) |
| Export fields — PNG path/width/height | Full | export PATH.png [WIDTH HEIGHT] (source: src/screenshot.rs; src/commands.rs) |
| Export fields — PNG transparency | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — PNG terminal/pixel appearance | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — PNG quality | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — Overwrite confirmation | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — Recording appearance | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — Recording mode | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — Recording dimensions | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — Recording quality | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — Recording start/stop/discard/save | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — Rotation axis/frame count/FPS | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — Coordinate path/selection/frame range/stride | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Export fields — Coordinate cancellation | Missing | No direct command; export only writes opaque pixel PNG with current quality and refuses existing paths (source: src/screenshot.rs; src/recording.rs; src/coordinate_export.rs) |
| Settings — Mouse capture | Missing | No direct setter (source: src/settings.rs; src/main.rs) |
| Settings — Keyboard layout/bindings | Missing | No direct setter (source: src/settings.rs; src/main.rs) |
| Settings — Search wildcards | Missing | No direct setter (source: src/settings.rs; src/main.rs) |
| Settings — Silhouettes/width/depth jump | Missing | No direct setter (source: src/settings.rs; src/main.rs) |
| Settings — Flat colors | Missing | No direct setter (source: src/settings.rs; src/main.rs) |
| Settings — Automatic backup enable/interval/now | Missing | No direct setter (source: src/settings.rs; src/main.rs) |
| Settings — Axes visible/position | Missing | No direct setter (source: src/settings.rs; src/main.rs) |
| Settings — Save rendering defaults | Missing | No direct setter (source: src/settings.rs; src/main.rs) |
| Settings — Download folder/setup | Missing | No direct setter (source: src/settings.rs; src/main.rs) |

## Every documented shortcut

| Area / control | Status | Equivalent or gap |
| --- | --- | --- |
| Camera and orientation — h: Hide/restore interface text and labels; keep molecules and controls active in the full terminal. Explicit menus remain available. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — O: Centre and fit the scene. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — P: Track the geometry centre. | Missing | No direct corresponding command |
| Camera and orientation — Ctrl+R: Reset and fit the camera. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — +: Zoom in. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — -: Zoom out. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — o: Switch orthographic/perspective projection. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — Ctrl+B: Toggle screen-fixed / molecule-fixed rotation axes; applies to rotation keys, mouse and continuous spin. | Missing | No direct corresponding command |
| Camera and orientation — left: Rotate left about the chosen Y axis. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — right: Rotate right about the chosen Y axis. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — up: Rotate up about the chosen X axis. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — down: Rotate down about the chosen X axis. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — Shift+Left: Roll left about the chosen Z axis. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — Shift+Right: Roll right about the chosen Z axis. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — w: Pan up. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — s: Pan down. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — a: Pan left. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — d: Pan right. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Camera and orientation — Q: Toggle mouse capture; left-drag rotates, right/middle-drag pans, wheel zooms. | Missing | No direct corresponding command |
| Camera and orientation — Ctrl+A: Show/hide labelled X/Y/Z axes; position is set in D. | Missing | No direct corresponding command |
| Camera and orientation — Ctrl+E: Open/close mouse selection: chain/residue/side-chain/atom granularity, optional hover identity, colours, representations and named groups. Text editors retain Ctrl+E to move to the end. | Missing | No direct corresponding command |
| Camera and orientation — p: Start selecting at the size shown; press again while selecting to cycle Chain → Residue → Side chain → Atom. Current mode stays in the bottom bar; Esc in the main view clears all picks and returns to rotation. Menus close first and preserve picks. | Missing | No direct corresponding command |
| Camera and orientation — k: Keep accumulated picks and return to rotation; press again to resume adding picks at the same selection size. Esc in the main view clears all picks. Menus and text editors retain their own controls. | Missing | No direct corresponding command |
| Camera and orientation — /: Open the command bar; Enter runs a command, Up/Down recalls history, Esc closes it. | Process/UI | Command-entry/guide/tutorial UI; help is a command catalogue, not the task guide |
| Continuous rotation — X: Toggle forward X rotation. | Missing | No per-axis/reverse spin command; rotate is a one-off rotation, not continuous spin |
| Continuous rotation — Y: Toggle forward Y rotation. | Full | spin on/off (forward Y) |
| Continuous rotation — Z: Toggle forward Z rotation. | Missing | No per-axis/reverse spin command; rotate is a one-off rotation, not continuous spin |
| Continuous rotation — 7: Toggle reverse X rotation. | Missing | No per-axis/reverse spin command; rotate is a one-off rotation, not continuous spin |
| Continuous rotation — 8: Toggle reverse Y rotation. | Missing | No per-axis/reverse spin command; rotate is a one-off rotation, not continuous spin |
| Continuous rotation — 9: Toggle reverse Z rotation. | Missing | No per-axis/reverse spin command; rotate is a one-off rotation, not continuous spin |
| Continuous rotation — 5: Halve rotation speed. | Missing | No direct corresponding command |
| Continuous rotation — 6: Double rotation speed. | Missing | No direct corresponding command |
| Continuous rotation — z: Stop all rotation, retaining the current orientation. | Full | spin off stops all camera auto-rotation flags |
| Playback and frames — space: Play/pause the trajectory. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — F: Play forward. | Missing | No direct corresponding command |
| Playback and frames — R: Reverse playback direction. | Missing | No direct corresponding command |
| Playback and frames — Ctrl+L: Toggle loop / once. The header shows the active mode; once stops at the endpoint. Saved views retain it. | Missing | No direct corresponding command |
| Playback and frames — comma: Previous frame. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — period: Next frame. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — pageup: Back ten frames. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — pagedown: Forward ten frames. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — home: First frame. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — end: Last frame. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — t: Seek to a displayed frame, numbered from 1. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — 1: Reduce playback speed. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — 2: Increase playback speed. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — 0: Set playback speed to zero. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Playback and frames — Ctrl+K: Enter playback frame stride. | Missing | No direct corresponding command |
| Playback and frames — 3: Halve playback stride. | Missing | No direct corresponding command |
| Playback and frames — 4: Double playback stride. | Missing | No direct corresponding command |
| Playback and frames — A: Toggle alignment when configured. | Missing | No direct corresponding command |
| Appearance and analysis — v: Cycle Backbone, Tube, Cartoon, NewCartoon, Wireframe and Surface. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Appearance and analysis — m: Cycle Braille, FineDots, Octant, Quadrant, shaded (HD) and ASCII. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Appearance and analysis — Ctrl+P: Toggle native pixel graphics when the terminal supports them. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Appearance and analysis — c: Cycle the colour scheme. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Appearance and analysis — C: Cycle the native chain palette. | Missing | No direct corresponding command |
| Appearance and analysis — b: Toggle borders/silhouettes. | Missing | No direct corresponding command |
| Appearance and analysis — U: Toggle flat/unlit colours. | Missing | No direct corresponding command |
| Appearance and analysis — J: Show/hide hydrogen atoms. | Missing | No direct corresponding command |
| Appearance and analysis — g: Show/hide loaded ligands and ions. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Appearance and analysis — B: Show/hide the periodic cell, preserving the camera. | Full | Mapped to explicit text/fit/reset/zoom/projection/rotate/pan/style/render/color/ligands/box/play/pause/frame/speed/spin commands. Relative/end-frame actions require querying state and computing a zero-based target |
| Appearance and analysis — [: Select the previous chain. | Missing | No direct corresponding command |
| Appearance and analysis — ]: Select the next chain. | Missing | No direct corresponding command |
| Appearance and analysis — f: Analyse/toggle the selected chain's interface. Esc closes the right-hand contacts panel or cancels pending analysis. | Missing | No direct corresponding command |
| Appearance and analysis — I: Toggle classified interaction lines. | Missing | No direct corresponding command |
| Appearance and analysis — Ctrl+W: Show periodic copies along cell vectors X/a, Y/b and Z/c; display only, up to 27 cells. | Missing | No direct corresponding command |
| Open windows and export — G: Open groups and atom selections. | Partial | Only a subset of the domain operation is exposed; opening/controlling the menu itself has no command |
| Open windows and export — L: Open representation layers. | Partial | Only a subset of the domain operation is exposed; opening/controlling the menu itself has no command |
| Open windows and export — M: Open materials by group, presets and geometry controls. | Partial | Only a subset of the domain operation is exposed; opening/controlling the menu itself has no command |
| Open windows and export — E: Open colours, element palette and colormaps. | Partial | Only a subset of the domain operation is exposed; opening/controlling the menu itself has no command |
| Open windows and export — N: Choose a DNA/RNA style with fuzzy search. | Partial | Only a subset of the domain operation is exposed; opening/controlling the menu itself has no command |
| Open windows and export — S: Open saved visualization versions. | Partial | Only a subset of the domain operation is exposed; opening/controlling the menu itself has no command |
| Open windows and export — H: Open PNG export; Ctrl+Y there opens molecular coordinate export. | Partial | Only a subset of the domain operation is exposed; opening/controlling the menu itself has no command |
| Open windows and export — V: Open recording setup; stop an active recording and offer to save. | Missing | No direct corresponding command |
| Open windows and export — W: Switch the next recording's Terminal view/Smooth render appearance. | Partial | Only a subset of the domain operation is exposed; opening/controlling the menu itself has no command |
| Open windows and export — D: Open viewer settings, keyboard bindings, backups and download setup. | Missing | No direct corresponding command |
| Open inputs and shared menu commands — Ctrl+O: Viewport: open a molecule or append trajectories. Review file order before loading. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Open inputs and shared menu commands — Up / Down: Move between list entries or form fields; most lists wrap. | Process/UI | Shared focus, edit, navigation or confirmation mechanics |
| Open inputs and shared menu commands — Home / End: First/last list entry when no text field is being edited. | Process/UI | Shared focus, edit, navigation or confirmation mechanics |
| Open inputs and shared menu commands — Left / Right: Change a focused choice or slider; in text, move the caret. Right also opens navigation-only submenu rows, including General/molecule defaults in Materials, Colours, Element colours, palette/map editing, Keyboard bindings and guide topics. | Process/UI | Shared focus, edit, navigation or confirmation mechanics |
| Open inputs and shared menu commands — Space: Toggle a checkbox, selected group's visibility or layer visibility. | Partial | layer show/hide exists; no generic checkbox or group-visibility command |
| Open inputs and shared menu commands — Enter: Edit/choose the selection, apply a form, or confirm a reviewed action. | Process/UI | Shared focus, edit, navigation or confirmation mechanics |
| Open inputs and shared menu commands — Ctrl+N: Create a group, layer, named Matte material or saved view where supported. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Open inputs and shared menu commands — Ctrl+D: Duplicate a group, layer, material or saved view where supported. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Open inputs and shared menu commands — Ctrl+S: Save material/settings choices or overwrite a selected saved view with confirmation. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Open inputs and shared menu commands — Ctrl+R: Reset the focused choice, parameter or colour; viewport resets the camera. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Open inputs and shared menu commands — Ctrl+Q: Cycle Low/Medium/High mesh quality. PNG/recording setup owns its export quality. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Open inputs and shared menu commands — Esc: Cancel the current edit or return one level; while recording in the viewport, discard the recording. | Process/UI | Shared focus, edit, navigation or confirmation mechanics |
| Groups and representation layers — Ctrl+F: Find a group/layer or representation/material choice in its editor. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Groups and representation layers — u: G list: toggle per-frame recomputation of a custom group. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Groups and representation layers — L: G list: create a layer from the selected group's expression. | Partial | layer add NAME STYLE EXPRESSION; no command resolving a group name automatically |
| Groups and representation layers — Tab: Complete a selection expression at the caret in G or L; never changes fields. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Groups and representation layers — Left / Right: G editor Operation: Replace/Add/Remove. Recompute: choose off/on. | Partial | select/add/remove and initial group/group-live choice; no edit of existing group recompute flag |
| Groups and representation layers — Space: G editor Recompute: toggle off/on. Built-in group membership remains fixed. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Groups and representation layers — Delete: L list: remove the selected layer; the base row cannot be deleted. | Full | layer delete NAME |
| Groups and representation layers — Enter: L editor Representation: open the combined-style checklist. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Groups and representation layers — Space: Style checklist: add/remove a style; the last remaining style stays. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Groups and representation layers — Enter: Style checklist: select that style's independent appearance controls. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Groups and representation layers — Esc: Style checklist: undo the pending style-list changes. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Groups and representation layers — Left / Right: L editor Appearance for/Representation: choose a combined style; other choices adjust that style. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Groups and representation layers — Enter: L editor Colour: open the shared colour picker; apply returns to the layer form. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Colours and element palette — Ctrl+F: E: find a target, an element, or named colours from the picker. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Colours and element palette — c / v: E entity targets: copy/paste their colour. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Colours and element palette — Shift+R: E entity targets: choose a random colour. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Colours and element palette — Ctrl+R: Reset the selected entity/element colour; on Colour map restore Native colours. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Colours and element palette — Ctrl+S: Element palette: remember the current palette as the default for future sessions. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Colours and element palette — Enter / Right: Open a target/element's picker or browse named colours and colormaps. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Colours and element palette — Up / Down: Picker: choose Named colours, Hex, RGB channels, Hue or the 2D map. | Process/UI | Color-picker navigation/edit mechanics; the chosen color operation is audited separately |
| Colours and element palette — Left / Right: Picker: adjust RGB by 1 or hue by 1 degree. | Process/UI | Color-picker navigation/edit mechanics; the chosen color operation is audited separately |
| Colours and element palette — Shift+Left / Shift+Right: Picker: larger RGB/hue steps of 10. | Process/UI | Color-picker navigation/edit mechanics; the chosen color operation is audited separately |
| Colours and element palette — Enter / Right: On the 2D map: enter arrow-driven saturation/brightness editing; Enter finishes it. | Process/UI | Color-picker navigation/edit mechanics; the chosen color operation is audited separately |
| Colours and element palette — Left / Right / Up / Down: While editing the 2D map: change saturation/brightness. | Process/UI | Color-picker navigation/edit mechanics; the chosen color operation is audited separately |
| Colours and element palette — Esc: Undo a map edit, cancel the picker preview, or return to the parent menu. | Process/UI | Color-picker navigation/edit mechanics; the chosen color operation is audited separately |
| Colours and element palette — Type a name: Named-colour/map browsers: fuzzy-filter swatches; Up/Down selects, Enter applies. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Ctrl+F: Find a group/layer, material control or preset. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Left / Right: M group list: assign a material, including Inherit. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Enter: M group list: open material parameters; General opens whole-view controls; molecule defaults open type-specific controls. Right also opens General and molecule defaults; group/layer rows retain preset cycling. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Up / Down: Parameter editor: select Target, Preset, a material parameter or a geometry control. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Left / Right: Adjust the focused slider/choice; Shift uses larger steps. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Enter: On a parameter: type an exact value, then Enter applies it. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Ctrl+N: Create a named material from neutral Matte values. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Ctrl+D: Duplicate the current material into a separate named preset. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — c / v: Copy/paste material values between targets. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Ctrl+S: Save the material library/choices on the viewer host. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Materials and geometry — Ctrl+R: Reset the focused material field; in the group list restore Inherit. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Saved views and backups — Ctrl+F: Find a saved version. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Saved views and backups — Ctrl+N: Save the current view as a new compressed state file. | Full | save PATH (no overwrite) |
| Saved views and backups — Ctrl+D: Duplicate the selected saved version. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Saved views and backups — Ctrl+S: Replace the selected version with the current view, with confirmation. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Saved views and backups — Ctrl+O: S list: load a view in this session. In Save new: enter an explicit destination path. | Partial | load PATH on current source only; no menu/file browser command |
| Saved views and backups — a: Apply the selected state's settings to the current inputs/frame. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Saved views and backups — Shift+O: Reopen the topology/trajectories referenced by the selected state. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Saved views and backups — p: Choose relative/absolute input paths for the next save. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Saved views and backups — Ctrl+R: Restore relative input paths for the next save. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Saved views and backups — Enter: Confirm a save filename or reviewed load action. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Saved views and backups — Left / Right, Enter: File-replacement prompt: choose Yes/No and confirm; No is initially selected. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| PNG, recording and viewer settings — Ctrl+F: Find PNG/recording options or viewer settings. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| PNG, recording and viewer settings — Up / Down: Select an export/settings field. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| PNG, recording and viewer settings — Left / Right: Change resolution, mesh quality, appearance, capture mode, axis, frame count/rate or other numeric choice. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| PNG, recording and viewer settings — Ctrl+Q: In H/V setup: change that export's mesh quality independently of output pixels. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| PNG, recording and viewer settings — Ctrl+R: Reset the focused PNG/recording/settings value where supported. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| PNG, recording and viewer settings — Space: Toggle PNG transparency or a settings checkbox. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| PNG, recording and viewer settings — Enter: PNG form: export. Recording setup: start capture. Filename form: save. | Partial | export PNG exists; recording/start/save controls are absent |
| PNG, recording and viewer settings — Esc: Cancel setup, cancel a full-turn render, or discard an unsaved recording. Nested menus close first. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| PNG, recording and viewer settings — Left / Right: D Keyboard layout: switch English/Swiss German and remember the choice. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| PNG, recording and viewer settings — Enter: D Keyboard bindings: edit/import/export the current viewport binding map. | Partial | export PNG exists; recording/start/save controls are absent |
| PNG, recording and viewer settings — Enter: D Download folder: request local download setup. D Back up now: write the rolling session backup. | Partial | export PNG exists; recording/start/save controls are absent |
| PNG, recording and viewer settings — Enter: D Axes position: open the fuzzy position picker. | Partial | export PNG exists; recording/start/save controls are absent |
| PNG, recording and viewer settings — Ctrl+S: D: save rendering choices for later sessions. | Missing | No direct equivalent for this contextual operation; see feature/menu matrices |
| Keyboard binding editor — Ctrl+F: Find an action by name, description or its current shortcut; in a path field browse local JSON files. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Keyboard binding editor — Enter / Right: Edit the selected action; type one key name, then Enter validates and remembers it. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Keyboard binding editor — Ctrl+U, Enter: In an action's key field: clear it and disable that binding. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Keyboard binding editor — Ctrl+R: Reset the selected action to its current layout's default. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Keyboard binding editor — Ctrl+O: Import a JSON binding file; review all changes before Enter applies them. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Keyboard binding editor — Ctrl+S: Export the current complete binding map to a shareable JSON file. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Keyboard binding editor — Esc: Cancel editing/import review or return to viewer settings. Invalid/conflicting maps leave active bindings unchanged. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Left / Right: Move the underlined caret one character. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Ctrl+Left / Ctrl+Right: Move to the previous/next word or path component. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Home / End: Move to the start/end of the field. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Backspace / Delete: Delete one character before/after the caret. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Ctrl+Backspace / Ctrl+Delete: Delete the previous/next word, stopping at punctuation or path separators. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Shift+Backspace / Shift+Delete: Clear the whole field, if the terminal sends distinct modified-key codes. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Ctrl+U: Clear the whole field reliably. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Ctrl+A / Ctrl+E: Terminal editor compatibility: start/end of field. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Ctrl+Home / Ctrl+End: Terminal editor compatibility: start/end of field. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Alt+Left / Alt+Right: Terminal editor compatibility: previous/next word. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Alt+Backspace / Alt+Delete: Delete the previous/next word when the terminal forwards Alt (Option on Mac). | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Text editing in every field — Ctrl+W / Ctrl+H: Delete the previous word or path component. Ctrl+W is the portable SSH shortcut. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide, search and quitting — Ctrl+G: Open the guide; standard Ctrl+G works from menus while viewport remaps stay out of text fields. Shared control; not rebound in the viewport editor. | Process/UI | Command-entry/guide/tutorial UI; help is a command catalogue, not the task guide |
| Guide, search and quitting — escape: Guide: return from details to topics, or close the topic overview. Shared control; not rebound in the viewport editor. | Process/UI | Command-entry/guide/tutorial UI; help is a command catalogue, not the task guide |
| Guide, search and quitting — Ctrl+C: Open Save latest backup and quit / Quit without saving / Cancel. Shared control; not rebound in the viewport editor. | Missing | No direct corresponding command |
| Guide, search and quitting — Ctrl+X: Exit immediately without a prompt; pending writes can be abandoned. Shared control; not rebound in the viewport editor. | Missing | No direct corresponding command |
| Guide and fuzzy-search navigation — Ctrl+F: From the viewport: search the guide. In a menu: search that menu. In help: edit the guide search. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide and fuzzy-search navigation — Type text: Fuzzy search ignores case, accepts skipped letters and favours exact/contiguous matches. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide and fuzzy-search navigation — Up / Down: Choose a guide topic/search result; wraps. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide and fuzzy-search navigation — Enter: Open the chosen topic/result or accept a finder choice. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide and fuzzy-search navigation — Left / Right: Guide detail page: previous/next topic; wraps. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide and fuzzy-search navigation — PageUp / PageDown: Scroll guide details or page supported lists/results (G and generic fuzzy finders). | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide and fuzzy-search navigation — Home / End: Guide browsing: first/last topic or scroll position. While typing a search query: start/end of the query. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide and fuzzy-search navigation — Ctrl+U: Clear a search query. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide and fuzzy-search navigation — Esc: Leave search first, then details, then the guide; the underlying editor is preserved. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |
| Guide and fuzzy-search navigation — Ctrl+T: Open/close the beginner tutorial from any window. Tutorial: Enter/Right next, Left back, Up/Down scroll, Space remembers Don't show again, Esc starts viewing, G opens the guide. | Process/UI | Command-entry/guide/tutorial UI; help is a command catalogue, not the task guide |
| Guide and fuzzy-search navigation — D → Search wildcards: Left/Right toggles wildcard searches everywhere: * matches zero or more characters, ? one. On by default and remembered; ordinary queries stay fuzzy. Molecular selection expressions keep MDAnalysis syntax. | Process/UI | Editor/search/navigation or binding configuration; not a molecular domain command |

## Additional consistency findings

- Launch color/style parsing accepts case-insensitive names and some aliases (`electrostatic`, `b-factor`, `vmd`); command parsing uses different names (`potential`, `bfactor`, `restype`) and is case-sensitive. There is no shared option schema.
- The bar's editor intercepts Ctrl+G, Ctrl+T and Ctrl+X before global guide/tutorial/immediate-quit handling. Ctrl+C clears the field. This differs from the guide's global-shortcut descriptions; Esc first leaves command entry. This is a source-review finding, not one of the runtime probes.
- `state` does not expose enough configuration for a client to query every existing setting before changing it. Missing setters and missing introspection are separate gaps.
- File operations in experimental local drawing retain the existing remote-source-path limitations; generic Python control does not resolve them.
- Audit results are based on the dispatcher and handlers, not merely which words appear in help. There are 31 canonical names but multiple `layer`/`help` forms; this count is not a feature-completeness measure.

## Follow-up order

1. Add direct setters/getters for background and entity colors, rendering/material/geometry settings, camera reference/spin/follow controls and complete playback controls.
2. Add input open/fetch/append/reload operations and validated reader/analysis configuration, with explicit reload semantics.
3. Expose complete group/layer/material lifecycle, all export/recording operations, saved-view/backup and preference operations.
4. Expand state inspection and add typed Python convenience methods; keep parser, help, documentation and coverage checks synchronized.
