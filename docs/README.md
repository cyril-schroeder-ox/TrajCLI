# ProteinView guide

[Project home](../README.md) · [Getting started](GETTING_STARTED.md) · [Keyboard reference](KEYBOARD.md) · [Feature gallery](FEATURES.md) · [All images and videos](GALLERY.md)

In the viewer, **Ctrl+G** opens the guide from any window. **Ctrl+F** searches
features, commands and your current shortcuts. The first page lists topic titles:
**Up/Down** chooses, **Enter** opens details, **Esc** goes back. **Left/Right**
moves between detailed topics.

![Compact guide topic list, starting with camera orientation](../assets/showcase/help.png)

## Open and explore

| I want to… | Start here |
| --- | --- |
| Install on my laptop or HPC | [Installation](LINUX.md) |
| Open my first structure or trajectory | [Getting started](GETTING_STARTED.md) |
| Add trajectories / use recursive wildcards | [Loading inputs](INPUTS.md) |
| Rotate, pan and frame a molecule | [Camera controls](KEYBOARD.md#viewport-and-playback) |
| Download a model from AlphaFold DB / RCSB PDB | [Public structures](DOWNLOADS.md) |
| Colour by charge, potential or hydrophobicity | [Molecular properties](PROPERTIES.md) |
| Understand pLDDT colouring | [Public structures](DOWNLOADS.md#confidence-colours) |
| Play, seek, align or reconstruct periodic trajectories | [Trajectory guide](../TRAJECTORY.md) |
| Use dense dots or native pixel graphics | [Terminal font and graphics](TERMINAL_FONT.md) |

## Build a view

| I want to… | Start here |
| --- | --- |
| Choose RGB values, a colour name or a Matplotlib map | [Colours](COLOURS.md) |
| Use Tube, Cartoon, NewCartoon, silhouettes or flat shading | [Representations](RENDERING_STYLES.md) |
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

## Reference and development

- [All default shortcuts, including Swiss German layout](KEYBOARD.md)
- [Feature gallery](FEATURES.md) and [image provenance](../assets/showcase/SOURCES.md)
- [Performance and memory](PERFORMANCE.md)
- [Architecture and coordinate invariants](ARCHITECTURE.md)
- [Differences from upstream ProteinView](UPSTREAM_COMPARISON.md)

Older development notes remain in this directory. The pages above describe the
current interface; the in-app guide always shows the bindings active in your session.

Modified deletion keys and terminal setup: [Text editing](TERMINAL_KEYS.md).
