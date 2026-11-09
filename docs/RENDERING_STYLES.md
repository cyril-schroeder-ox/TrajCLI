# Representations and silhouettes

The base view (`v`), representation layers (`L`), saved views, pixel exports and
headless snapshots support the same polymer styles:

| Name | Geometry | CLI |
| --- | --- | --- |
| NewCartoon | Helical ribbons, sheet arrows and coil tubes; the previous default Cartoon | `--mode newcartoon` |
| Cartoon | Straight least-squares helix cylinders, smoothed sheet ribbons and connecting tubes | `--mode cartoon` |
| Tube | A smooth circular tube through protein C-alpha or nucleic C4-prime positions | `--mode tube` |

The startup representation remains the ribbon style, now named NewCartoon.
Existing saved states with `"Cartoon"` retain their original ribbon geometry.
New files retain stable internal enum names; the interface and CLI use the names
above. Secondary-structure assignments remain ProteinView's; this implements
VMD-style geometry without invoking VMD or STRIDE.

Tube and Cartoon stop at missing backbone atoms or broken chains. Geometry is
visual only and does not alter atom coordinates or selections. Low/Medium/High
mesh quality applies to the new styles. In `M`, the protein target has helix,
sheet and tube/coil size controls; spline layers have a backbone size multiplier.

VMD reference: [Cartoon](https://www.ks.uiuc.edu/Research/vmd/vmd-1.9.3/ug/node69.html),
[NewCartoon](https://www.ks.uiuc.edu/Research/vmd/vmd-1.9.3/ug/node70.html).

## Silhouette outlines

Open `D`, move to **Silhouette outlines**, and use Space to toggle. Arrows on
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
pv topology.tpr trajectory.xtc --local --mode cartoon --silhouette
pv structure.pdb --mode tube --tube-radius-scale 1.5
proteinview structure.pdb --snapshot cartoon.png --mode cartoon --silhouette --silhouette-width 2
```

## Dense font spacing

FineDots has 15 independently addressable positions (3 x 5), using 32,768
patterns. The font preserves all original text glyphs. Its unmapped circle
component stays within the advance width, avoiding an unnecessary negative
font side bearing. Updating the known earlier project font keeps a backup;
unrecognized conflicting font files are protected.

macOS Terminal rounds cell metrics. Sizes that are multiples of 5 pt give exact
advances and line heights for this font. A client can select 10 pt without
changing a shared Terminal profile:

```sh
python3 scripts/pv-font-companion --install --font-size 10
```

The chosen size persists through helper updates. The helper journals and restores
the original shell font and size on exit. Other users retain their size unless
they choose an override. This affects the local terminal, not remote trajectories.

Increasing to 4 x 8 independently addressable dots cannot use a prebuilt glyph
for every pattern: 2^32 patterns exceed the 65,535-glyph OpenType maximum. A
compositional encoding would need terminal compatibility testing. Saved views
store settings, not a bitmap or a copy of the font, so density alone does not
increase state-file size.
