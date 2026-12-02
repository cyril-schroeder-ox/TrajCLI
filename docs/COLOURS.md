# Choosing colours

The default molecular background is dark grey (`#121212`) in dot views,
smooth pixel views and opaque PNG/GIF exports. **E → Background** changes it for
the current view. Enable transparency in H for an interactive PNG, or use `--snapshot-transparent`.
Shaded midtones are lifted to keep colours visible while retaining depth cues;
**M → General → Brightness** adjusts whole-view brightness.

Open **E**, choose Background / Chain / Ligand / Ion, and press **Enter** or **Right**.
**Ctrl+F** finds colour targets; in the picker it opens named-colour search.
The same picker opens with **Enter** on a layer's Colour field in **L**.

- **Up/Down** selects Named colours, Hex, Red, Green, Blue, Hue, then the 2D map.
- **Left/Right** adjusts an RGB channel by 1 (0–255) or hue by 1 degree.
  Hold **Shift** for steps of 10. A focused channel also accepts an exact number.
- The **2D map** shows saturation horizontally and brightness vertically.
  Choose a hue first. Press **Enter** or **Right** on the map to move its cursor with all four
  arrows; **Enter** returns to the fields, and **Esc** undoes that map edit.
- With mouse capture enabled, click or drag an RGB/hue slider or the 2D map.
- **Named colours** opens a swatch palette: 148 CSS names and 10 Tableau names.
  Common colours appear first. Type a name to fuzzy-find, use arrows to choose, then
  **Enter**. Exact names rank first; spaces and hyphens are ignored, so
  `light sky blue`, `LightSkyBlue` and `light-sky-blue` find the same colour.
- The preview, RGB values and hex colour update together. **Enter** on a value
  applies it; **Esc** restores the original entity colour. **Ctrl+U** clears a
  value/search, **Ctrl+R** resets the colour. **Ctrl+C** opens quit/save choices; **Ctrl+X** exits immediately.

For layers, applying the picker returns to the size field; Enter then applies
all layer changes. Esc in the picker preserves the original layer form.

![Live RGB sliders, hex input, hue and 2D map](../assets/showcase/colour-picker.png)

## Matplotlib maps

In **E**, select **Colour scheme** and use Left/Right to choose what the colour
encodes. Select **Colour map**, then Enter or Right to browse all **182 Matplotlib 3.11.2
maps**, including `_r` reversed variants, with gradient swatches. Type a name or abbreviation to
fuzzy-find (for example `viridis`, `cividis`, `RdBu_r` or `tab20`). Up/Down wraps;
Enter applies and Esc cancels. Native colours restores the original palette;
Ctrl+R on Colour map does the same.

Maps apply to these schemes:

| Scheme | Mapping |
| --- | --- |
| Chain | Stable chain/species identifiers; qualitative maps use their original individual colours; continuous maps sample seven distinct positions |
| Rainbow | Residue sequence position / residue count, clamped to 0–1 |
| B-Factor | Mean residue/ligand B-factor, fixed range 5–80 Å² |
| pLDDT | Mean residue confidence, range 0–100; ligand fallback colours stay unchanged |
| Hydrophobicity | Kyte–Doolittle value, fixed range -4.5 to +4.5 |
| Residue charge | Formal side-chain charge, fixed range -1 to +1 e |
| Electrostatics | Calculated potential, fixed range -10 to +10 kcal/(mol e) |
| Structure / Nucleotide / Element | Stable categories within the selected scheme; explicit element palette entries retain priority |

Selecting a map keeps the current property. Each property remembers its own map
within the view, so choosing Viridis for Hydrophobicity does not change the
Electrostatics palette. **E → Colour map → Ctrl+R** restores that property's
built-in palette. The standard hydrophobicity and charge palettes remain
available; choosing a map never overwrites them.

**E → Ctrl+S** explicitly saves only the current property's map as your personal
default, in `trajcli/colour-defaults.json` under the viewer host's config
folder. Choosing/resetting a map alone does not write defaults. Reset to Native
colours and explicitly save again to remove a personal override. Defaults apply
to new interactive views and headless exports; `--colormap` overrides them for
that invocation. Explicit entity, residue and layer colours keep priority.
Native pLDDT retains the standard AlphaFold confidence bands.

Maps and exact colours persist in saved views, settings applied to other inputs,
and automatic backups. Maps are stored by name, not by copying their tables into
each state file. Older state files use Native colours.

CLI example: `trajcli model.pdb --color bfactor --colormap viridis`.
The option also works with headless `--snapshot`; no Matplotlib installation is
required. Tables and attribution are in [assets/colours](../assets/colours/README.md).

## Element palette

Open **E → Element colours** to edit any of the 118 elements. **Ctrl+F** finds an
element by symbol or name; **Enter** or **Right** opens the named-colour, hex, RGB slider and
2D picker with live preview. **Ctrl+R** restores the selected element's default.
**Esc** cancels a picker preview or returns to the previous menu.

Applied colours are saved automatically in `~/.config/trajcli/elements.json`
(or under `$XDG_CONFIG_HOME`) and included in saved views and session backups.
They apply to Element colouring in the viewer, image exports and individual
representation styles. Explicit chain/residue/ligand or style colours retain
priority. Loading a saved view restores its palette without overwriting your
default palette; **Ctrl+S** in the element menu saves it as your future default.
