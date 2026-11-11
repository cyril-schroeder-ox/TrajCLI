# Representations and silhouettes

The base view (`v`), representation layers (`L`), saved views, pixel exports and
headless snapshots support the same polymer styles:

| Name | Geometry | CLI |
| --- | --- | --- |
| NewCartoon | Helical ribbons, sheet arrows and coil tubes | `--mode newcartoon` |
| Cartoon | Straight least-squares helix cylinders, smoothed sheet ribbons and connecting tubes | `--mode cartoon` |
| Tube | A smooth circular tube through protein C-alpha or nucleic C4-prime positions | `--mode tube` |

NewCartoon is the startup representation. Secondary structure is assigned by
TrajCLI; these VMD-style geometries do not invoke VMD or STRIDE. Older saved
views retain their original ribbon geometry when loaded.

Tube and Cartoon stop at missing backbone atoms or broken chains. Geometry is
visual only and does not alter atom coordinates or selections. Low/Medium/High
mesh quality applies to these styles. In `M`, the protein target has helix,
sheet and tube/coil size controls; spline layers have a backbone size multiplier.

VMD reference: [Cartoon](https://www.ks.uiuc.edu/Research/vmd/vmd-1.9.3/ug/node69.html),
[NewCartoon](https://www.ks.uiuc.edu/Research/vmd/vmd-1.9.3/ug/node70.html).

[Compare all six base representations](GALLERY.md#protein-representations).
For DNA/RNA and atom-level layers, see [Nucleotides and atoms](NUCLEOTIDES.md).

## Silhouette outlines

Press **b** for **borders/silhouettes**. The same setting is available in `D`,
under **Silhouette outlines** (Space toggles). Arrows on
**Outline width** or **Outline depth jump** adjust those values. A larger depth
jump outlines fewer internal overlaps. Ctrl+R resets the focused setting;
Ctrl+S remembers the rendering settings for future sessions. Esc closes.

Silhouettes follow the shape boundary and foreground depth discontinuities,
not triangle edges or changes in colour. A continuous depth slope is not an
occlusion edge. The effect is off by default and stored in saved visualizations,
including settings-only application. Black pixel outlines preserve the image's
existing alpha coverage.

Text cells have one foreground colour: mixed shape/outline cells use unlit dot
gaps to retain the shape colour; outline-only cells use black. Pixel PNG/GIF/MP4
exports can draw precise black outlines. No terminal character encoding can
supply a different foreground colour for every dot in one cell.

```sh
trajcli topology.tpr trajectory.xtc --local --mode cartoon --silhouette
trajcli structure.pdb --mode tube --tube-radius-scale 1.5
trajcli structure.pdb --snapshot cartoon.png --mode cartoon --silhouette --silhouette-width 2
```

## Flat colours

Press **U** for **unlit/flat colours**. These quick toggles work in both keyboard
layouts and are listed in the guide; typing in a form keeps its normal meaning.

In `D`, select **Flat colours** and press Space. Ctrl+S remembers the choice;
Ctrl+R resets the focused field. Or launch with `--flat-colours`.

Flat colours use the assigned chain/element/residue/hex RGB without directional
lighting, specular highlights or depth fog. Occlusion and optional silhouettes
still work. Opacity is preserved; translucent layers use smooth blending rather
than stippled holes. This applies to the live view, PNGs, rotations and saved
states. Older saved views keep their previous shaded appearance.

## Terminal appearance

Molecular representation and text renderer are independent. **m** changes text
renderer; **Ctrl+P** selects native pixels when supported. FineDots needs the
optional local font. For installation, font sizes and gaps between character
cells, see [Terminal font and graphics](TERMINAL_FONT.md).

## Sugars and lipids

In **L**, choose **Sugars: SNFG symbols**, **Sugars: Filled rings** or **Lipids: Heads and tails**. These can be combined with other styles and retain independent materials, colours and saved-view settings. See [recognition, connectivity and examples](SUGARS_LIPIDS.md).
