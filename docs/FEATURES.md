# All functionalities

[Guide](README.md) · [All keyboard shortcuts](KEYBOARD.md) · [Gallery](GALLERY.md)

The same feature index is in **Ctrl+G → All functionalities**. Each section
below links to a task guide with instructions and limitations.

## Open and manage inputs

[Instructions and details](INPUTS.md)

| Feature | What it does |
| --- | --- |
| Beginner tutorial | Startup walkthrough with active shortcuts, remembered Don't show again and Ctrl+T to reopen. --tutorial forces it; --no-tutorial skips this launch. |
| Empty startup | Start without data and load inputs inside the viewer. |
| Topology-only views | Inspect a static structure without a trajectory. |
| Local molecular inputs | PDB/mmCIF/XYZ structures and topology/coordinate formats supported by the trajectory reader, including TPR/XTC. |
| Public structures | Retrieve RCSB PDB IDs and available AlphaFold DB models using UniProt accessions, isoforms or explicit model IDs; cache downloads on the viewer host. |
| Replace a system | Open a different topology with optional trajectories; Save backup/Discard/Cancel protects the previous session. |
| Append trajectories | Load additional trajectories against the current topology with atom-count/order checks and source-file/frame labels. |
| Wildcards and ordering | Accept ?, * and recursive ** patterns; show the resolved file list/order and require confirmation before loading. |
| Sample during loading | Load every Nth source frame through the CLI or Open dialog; appends can use a separate interval. |
| Background preparation | Show frame-loading progress and commit a successfully prepared replacement/append as one transaction. |

## Orient and navigate

[Instructions and details](KEYBOARD.md#camera-and-orientation)

| Feature | What it does |
| --- | --- |
| Rotation reference frame | Switch between fixed screen axes (default) and moving molecular axes; rotation keys, mouse and spin use that frame. Saved views retain it. |
| Frame the molecule | Centre, fit, reset, pan and zoom without modifying source coordinates. |
| Model and screen rotations | Arrows pitch/yaw; Shift+Left/Right roll. Switch the whole set between screen-fixed and moving molecule axes. |
| Continuous rotation | Combine forward/reverse X/Y/Z rotation with adjustable speed, independent of trajectory playback. |
| Projection and following | Switch orthographic/perspective projection and optionally follow the geometry centre. |
| Mouse navigation | Click-drag rotates the front surface with the pointer; right/middle-drag pans, and the wheel or two-finger scroll zooms. Trackpad secondary-click-drag pans. Pinch gestures are not exposed by terminal mouse input. Disable capture to select terminal text. |
| System axes | Show labelled red/yellow/blue X/Y/Z vectors at corners or edge centres. |

## Play and analyse trajectories

[Instructions and details](../TRAJECTORY.md)

| Feature | What it does |
| --- | --- |
| Playback | Pause/play, reverse, loop/once, step by one/ten frames and seek using displayed 1-based frame numbers. |
| Speed and stride | Adjust playback speed separately from frame stride and loading-time sampling. |
| Periodic reconstruction | Use continuous/whole/no reconstruction; continuous sampling can process intermediate source frames when needed. |
| Alignment | Align to a configured atom selection and toggle it during playback. |
| Periodic cell | Show a valid cell automatically, toggle its complete outline and preserve camera framing. |
| Frame provenance | Display trajectory filename, local source frame and simulation time for each loaded segment. |

## Represent molecules

[Instructions and details](RENDERING_STYLES.md)

| Feature | What it does |
| --- | --- |
| Protein styles | Backbone, Tube, Cartoon, NewCartoon, Wireframe and standalone Surface. |
| Atomic detail | Ball and stick and Spheres for ligands, ions, polymers or arbitrary atom selections. |
| DNA/RNA styles | Plain, Filled, Slab, Tube/Slab, Tube/Ellipsoid, Tube/Muffler, Ladder and Stubs; choose globally or per layer. |
| Terminal renderers | Braille, denser FineDots, Octant, Quadrant, shaded half-blocks and ASCII. |
| Native pixels | Automatically detect Kitty/Sixel/iTerm2 graphics and cell size; select pixel graphics without supplying a manual resolution flag. |
| Mesh quality | Low/Medium/High geometric detail, independent of output pixel dimensions. |
| Borders and flat colours | Live silhouettes with width/depth controls; flat/unlit colours avoid lighting and depth shading. |
| Size controls | Per-style atom radii, bond widths and tube/cartoon dimensions; global ligand/ion controls. |
| Visibility | Toggle hydrogens, loaded ligands/ions and the base representation independently. |
| Sugar representations | 3D SNFG shape/colour symbols and filled covalent sugar rings for recognised residues; incomplete rings retain atomic detail. |
| Lipid representations | Headgroup spheres and skeletal tails/sterol rings from supplied connectivity, with conservative intra-residue distance fallback. |

## Select groups and combine styles

[Instructions and details](LAYERS.md)

| Feature | What it does |
| --- | --- |
| Selection expressions | Select atom/index, residue, chain, segment, molecule type and species; combine Boolean and distance expressions with explicit Å/nm units. |
| Expression completion | Tab completes command names, supported arguments and selection expressions at the caret. A grey suffix previews a match; repeated Tab cycles forward and Shift+Tab cycles backward. |
| Frozen/live groups | Choose fixed membership or recompute custom selections each frame. show/hide changes visibility independently of loaded membership; state lists groups with loaded and visible atom counts. |
| Edit and duplicate | Copy groups or layers and change their expressions/names independently. |
| Combined representations | Attach several styles to one selection, add/remove styles without duplicating that selection. |
| Independent appearances | Each combined style keeps its own colour scheme, exact colour, material, opacity and size controls. |
| Shared scene | Layers share camera and depth buffers in the live view and exports; the base view can be hidden. |
| Periodic selections | Distance-based trajectory selections use the current periodic cell; missing cells are reported. |

## Choose colours

[Instructions and details](COLOURS.md)

| Feature | What it does |
| --- | --- |
| Colour schemes | Structure, element, chain, B-factor, sequence/rainbow, pLDDT, nucleotide, hydrophobicity, residue charge, electrostatic potential and VMD residue type (basic blue, acidic red, polar green, nonpolar white). |
| Colour picker | Named swatches, hex input, RGB sliders, hue and a 2D saturation/brightness map with live preview and cancellation. |
| Named colours | Fuzzy-find standard CSS/Tableau colour names. |
| Element palette | Edit all 118 elements, reset defaults, save for later sessions and embed choices in saved views/backups. |
| Colormaps | Search 182 bundled Matplotlib maps, including reversed variants; no Matplotlib runtime dependency. |
| Independent property colouring | Assign separate schemes to different groups/styles, such as hydrophobicity Surface and potential NewCartoon. |
| Exact overrides | Choose background/entity/residue/style colours; copy/paste entity colours or randomise an entity colour. |
| Property definitions | Hydrophobicity uses Kyte–Doolittle teal–white–ochre; charge/potential use red–white–blue. Potential labels whether complete topology partial charges or a formal-charge approximation is used. |
| Confidence colouring | Use AlphaFold pLDDT bands; predicted confidence is not an experimental B-factor or binding measurement. |

## Create and assign materials

[Instructions and details](RENDERING.md)

| Feature | What it does |
| --- | --- |
| Presets and creation | Matte, Translucent matte, Soft matte, Satin, Glossy, Neon and Unlit; create fresh presets or duplicate/edit existing ones. |
| Parameter editing | Sliders, coarse steps, exact numeric entry and copy/paste for ambient/diffuse/specular, shininess, opacity and glow. General has Brightness (whole view): 0.25–3, neutral at 1; reset with Ctrl+R. This display adjustment preserves the scientific colour map; high values can clip highlights. |
| Group assignments | Apply materials to existing geometry by selection; later stored group assignments win overlaps. |
| Per-style overrides | An explicit style material overrides group assignments; Inherit falls back to a matching group or category default. |
| Neon glow | Soft bloom in pixel renders and an approximation in text views; glow strength is independently adjustable. |
| Persistent library | Save custom materials on the viewer host, use a shared library path, and embed used materials in saved views. |

## Inspect contacts and properties

[Instructions and details](PROPERTIES.md)

| Feature | What it does |
| --- | --- |
| Interface analysis | Analyse contacts for the selected chain; use the current periodic cell when available. |
| Interaction lines | Show distance/element-based interaction classifications; these are heuristics, not measured affinity. |
| Electrostatic potential | Compute a Coulombic potential using the documented charge/dielectric assumptions; it is not a Poisson–Boltzmann calculation. |
| Nucleotide pairing | Ladder depiction matches compatible bases by heavy-atom geometry; it is not a hydrogen-bond analysis. |

## Save, reuse and recover

[Instructions and details](VIEWS.md)

| Feature | What it does |
| --- | --- |
| Complete saved views | Preserve orientation, camera/framing, exact frame, representations, colours, groups, materials and referenced input files. |
| Reuse on another system | Apply saved settings to currently loaded data or reopen the recorded topology/trajectories. |
| Versions and paths | Duplicate/overwrite named versions; choose relative or absolute input paths. |
| Compressed states | Compress/decompress state files transparently; trajectories are referenced, not embedded. |
| Rolling backup | Optional periodic full-session backup, initially every five minutes and off for new users; overwrite one latest file and restore with --backup or inside S. |
| Safe quitting | Offer save/discard/cancel on normal quit, with a separate immediate-exit shortcut. |

## Export and share

[Instructions and details](EXPORTS.md)

| Feature | What it does |
| --- | --- |
| PNG images | Save the actual terminal viewport or a smooth pixel render, with resolution, mesh-quality and transparency controls. |
| GIF and MP4 | Record playback/rotation; GIF is built in and MP4 uses optional FFmpeg. |
| Seamless rotations | Render one full turn with configurable axis/frame count/rate and no duplicate endpoint; retain the live camera. |
| Background writing | Requested image/video writes finish in the background and report success/failure; replace-file prompts default to No. |
| Local downloads | Optional client companion transfers completed exports to a chosen local folder while computation/data remain on the remote host. |
| Headless PNG and panel server | Render snapshots without terminal setup; an NDJSON panel server supports persistent programmatic render sessions. |

## Find, customise and install

[Instructions and details](KEYBOARD.md#custom-bindings)

| Feature | What it does |
| --- | --- |
| Task guide | Compact topic overview ordered from orientation to saving, with a complete shortcut page and functionality index. |
| Fuzzy search | Find help text, menu entries, groups, styles, presets, colours, files, views and settings; query editing shares the standard text editor. |
| Text editing | Underlined caret, character/word navigation, punctuation-aware deletion, whole-field clearing and UTF-8-safe edits. |
| Keyboard layouts | English and Swiss German profiles, with the user's remembered preference taking priority. |
| Custom bindings | Edit keys in D; import/review/share JSON maps; apply live with collision checks and persist across sessions. CLI --keys/--bind remain available. |
| Portable installation | Prebuilt macOS/Linux bundles and private Python. On Mac, Applications/TrajCLI.command chooses local files or SSH, with local drawing and Ollama. |
| Terminal fonts | The Mac launcher selects a fitted Terminal font per session and restores the original font on exit. No login monitor is needed. GNOME Console has an optional app-wide font helper. |
| Remote execution | Read trajectories beside their storage, use Slurm CPU allocation where appropriate, or explicitly choose permitted local execution. |
| Documentation gallery | Browse curated rendered/terminal comparisons and movies on one page, with reproducible input/settings provenance. |

## Commands and scripting

[Instructions and details](SCRIPTING.md)

| Feature | What it does |
| --- | --- |
| Command bar | Press / for commands. help lists commands; help NAME gives syntax; help all shows the full reference. Settings, selections, visibility, materials, playback, inputs and exports share the same API. Long results scroll with Page Up/Down (Mac: Fn+Up/Down). |
| Command files | Run command files with --script PATH or source PATH. Commands execute in order and stop on the first error. |
| Natural-language commands | ask REQUEST uses local Ollama. ask mode on keeps input in natural language until Esc or ask mode off. Edit the interpreted commands, then Enter to run or Esc to discard. Ctrl+R or ask retry produces another proposal for review. ask confirm off enables direct execution; ask confirm on restores review. Undo reverts one applied request. See docs/NATURAL_LANGUAGE.md. |
| Python API | The optional --control-socket PATH accepts commands from the Python client through a private Unix socket. See docs/SCRIPTING.md for setup and examples. |
