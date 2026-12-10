# TrajCLI guide

[Project home](../README.md) · [Getting started](GETTING_STARTED.md) · [Keyboard reference](KEYBOARD.md) · [Gallery](GALLERY.md)

In the viewer, **Ctrl+G** opens the guide from any window. **Ctrl+F** searches
features, commands and your current shortcuts. The first page lists topic titles:
**Up/Down** chooses, **Enter** opens details, **Esc** goes back. **Left/Right**
moves between detailed topics. The final two topics collect **All keyboard shortcuts**
and **All functionalities** on one scrollable page each.

## Open and explore

| I want to… | Start here |
| --- | --- |
| Install on my laptop or HPC | [Installation](LINUX.md) |
| Open local or SSH files from a Mac | [Mac launcher](MAC.md) |
| Open my first structure or trajectory | [Getting started](GETTING_STARTED.md) |
| Rotate, pan and frame a molecule | [Camera controls](KEYBOARD.md#camera-and-orientation) |
| Play, seek, align or reconstruct periodic trajectories | [Trajectory guide](../TRAJECTORY.md) |
| Add trajectories / use recursive wildcards | [Loading inputs](INPUTS.md) |
| Control the viewer with commands or Python | [Commands and scripting](SCRIPTING.md) |
| Describe a view in natural language | [Local Ollama support](NATURAL_LANGUAGE.md) |
| Download a model from AlphaFold DB / RCSB PDB | [Public structures](DOWNLOADS.md) |
| Understand pLDDT colouring | [Public structures](DOWNLOADS.md#confidence-colours) |
| Use dense dots or native pixel graphics | [Terminal font and graphics](TERMINAL_FONT.md) |

## Build a view

| I want to… | Start here |
| --- | --- |
| Choose RGB values, a colour name or a Matplotlib map | [Colours](COLOURS.md) |
| Colour by charge, potential or hydrophobicity | [Molecular properties](PROPERTIES.md) |
| Use Tube, Cartoon, NewCartoon, silhouettes or flat shading | [Representations](RENDERING_STYLES.md) · [Sugars and lipids](SUGARS_LIPIDS.md) |
| Add a soft neon halo to selected shapes | [Neon glow](GLOW.md) |
| Enlarge ions or adjust shading / mesh quality | [Materials and geometry](RENDERING.md) |
| Select atoms or make groups update each frame | [Selections](SELECTIONS.md) |
| Style DNA/RNA bases or show atoms and bonds | [Nucleotides](NUCLEOTIDES.md) |
| Combine representations, edit or duplicate them | [Layers](LAYERS.md) |

## Save and share

| I want to… | Start here |
| --- | --- |
| Save / load a complete view or reuse its settings | [Saved visualizations](VIEWS.md) |
| Recover my latest session automatically | [Rolling session backup](SESSION_BACKUP.md) |
| Export PNG / GIF / MP4 and download files locally | [Exports](EXPORTS.md) |
| Make a seamless rotating GIF | [Rotation movies](ROTATIONS.md) |

## Reference

- [All keyboard shortcuts, including Swiss German and menu controls](KEYBOARD.md)
- [All functionalities, grouped by task](FEATURES.md)
- [Command/API coverage audit](COMMAND_AUDIT.md)
- [Visual comparisons and movies](GALLERY.md)
- [Text editing and terminal key setup](TERMINAL_KEYS.md)
- [Performance and memory](PERFORMANCE.md)

## For developers

[Architecture](ARCHITECTURE.md) · [Upstream comparison](UPSTREAM_COMPARISON.md) · [Implementation history](development/README.md) · [Image provenance and regeneration](../assets/showcase/SOURCES.md).

Historical implementation notes describe earlier versions; use the guides above
for the current interface. The in-app guide shows your active keyboard bindings.

New users see a startup walkthrough. Space remembers **Don’t show again**; reopen it with **Ctrl+T inside the guide**. See [the beginner tutorial](TUTORIAL.md).
