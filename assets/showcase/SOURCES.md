# Gallery provenance

Gallery images use public bundled structures, the `#121212` canvas and
Okabe–Ito nucleotide colours. Capture versions are recorded per image, including
older images kept in the inventory.
The [manifest](manifest.json) records each capture's version and binary SHA-256,
input hashes, render settings, key sequences, image hashes and GIF frame counts.

| Input | Identity | Used for |
| --- | --- | --- |
| [4HHB](https://www.rcsb.org/structure/4HHB) | Human deoxyhaemoglobin | Hero image, renderer comparison, colours/group menus, heme atoms and independently styled groups |
| [1XTG](https://www.rcsb.org/structure/1XTG) | Chain A crystal reference and a derived molecular dynamics trajectory | Common coordinates for all six properties; experimental B-factors and mapped 100 ns MD RMSF |
| [1UBQ](https://www.rcsb.org/structure/1UBQ) | Ubiquitin | Six representations in Braille and smooth output; six material presets in Braille; combined styles, PNG/GIF exports and glow (plus periodic-cell diagnostic capture) |
| [1BNA](https://www.rcsb.org/structure/1BNA) | DNA dodecamer | Eight nucleotide styles in Braille, FineDots and smooth renders; style chooser |
| [1RNA](https://www.rcsb.org/structure/1RNA) | RNA duplex containing 14 A and 14 U residues | Eight nucleotide styles in Braille (capture inventory) |
| [1AOI](https://www.rcsb.org/structure/1AOI) | Nucleosome core particle with DNA and histones | Histones as NewCartoon; DNA as Stubs with nucleotide colours |
| [Bundled AlphaFold file](../../examples/AF3_TNFa.pdb) | Human TNFAIP8L3, accession A0A494C051 | pLDDT colouring |

The last input's legacy filename is misleading. Its PDB header identifies an
**AlphaFold monomer v2.0 prediction of TNF alpha-induced protein 8-like 3**,
rather than an AlphaFold3 model of TNFα. These inputs match the public upstream
[Original ProteinView examples](https://github.com/001TMF/ProteinView/tree/9b9a0790bc78f1d2a7c0923905049d27c67c05e2/examples)
by Git blob hash.

## Published examples and capture inventory

The [user gallery](../../docs/GALLERY.md) selects comparisons and examples that
help choose a representation, colour property or export style. It omits individual
panels already included in comparison sheets and development diagnostics such as
the periodic-cell capture. Menu screenshots appear only in the relevant task guide.
The manifest retains all captures for reproducibility, including unpublished ones.

`scripts/build_gallery_page.py` controls this selection; rebuilding captures does
not automatically publish every asset. Regenerate the page after changing that list:

```sh
python3 scripts/build_gallery_page.py
python3 scripts/check_docs.py
```

## How images are captured

Text images decode actual ANSI output from a fixed-size PTY. Pillow rasterizes
the glyphs at exact 12 × 24 cell pitch, using the bundled **TrajCLI Geometry
Fine Dots** font at 20 px with an 18 px baseline. Its Braille dots keep a uniform
6 px pitch within and across character rows and columns. This uses the fitted
font geometry described in the [terminal font guide](../../docs/TERMINAL_FONT.md),
rather than a system Braille fallback with different cell metrics. A system font
is used only for UI symbols absent from the bundled face. Regression checks
cover cross-cell Braille spacing and all 256 distinct dot patterns. The font
is loaded directly from the repository; capture requires no font installation.
Images are cropped to the viewport or focused panel where indicated;
contact sheets resize/combine captures. Comparison sheets use two columns,
640 × 400 px image panels and a 40 px heading band at the top of each panel.

The dot comparisons use the default **Braille renderer and Low mesh quality**
in a 100-column, 36-row terminal.
They show six protein representations; Matte, Translucent matte, Satin, Glossy,
Neon and Unlit materials with the same cyan residue colours; and all eight
nucleotide styles on both DNA and RNA. Materials are selected through the live
menu and their exact values are recorded in the manifest. The gallery uses the
DNA comparison to illustrate the shared nucleotide styles; the RNA captures
remain in the inventory. 1BNA contains A, C, G and T; 1RNA contains only A and U,
so its two-colour appearance reflects its sequence.

Smooth PNGs use the viewer's software renderer at **High mesh quality**. Export
comparisons use one frozen camera; their pixel and terminal appearances differ
as they do in the application. Both GIFs come from the built-in **144-frame,
20 fps full-turn recorder** (7.2 seconds per turn, infinitely looping), without
a duplicated endpoint. The
layer example highlights `resid 40:45` as **Residues 40-45**, an illustrative
selection with no claim of a binding site or interface calculation.

`open-inputs.png` shows a public AlphaFold accession entered before download;
no private path is displayed. Captures use isolated temporary preferences and
do not change the user's terminal font, saved views or material library.

Rebuild with Pillow, pyte and a Python environment containing MDAnalysis:

```sh
python scripts/build_showcase.py --binary /path/to/trajcli --python /path/to/python
```

Regenerate only the Braille comparisons while preserving older captures and
their provenance:

```sh
python scripts/build_showcase.py --binary /path/to/trajcli --python /path/to/python --section terminal
```

## Neon glow comparison

[glow.png](glow.png) uses bundled 1UBQ, NewCartoon, High quality and cyan
(#03EDF9) in both panels. The right panel uses Neon with glow 0.7. Both are
actual transparent viewer renders composited on a dark background and labelled.
[Exact settings](glow.json) · [Rebuild script](../../scripts/build_glow_showcase.py).

## Property comparisons

The six-panel property sheet is captured through the same command dispatcher as
interactive commands and Python scripts:

```sh
python3 scripts/build_property_showcase.py --binary /path/to/trajcli
```

All six panels use the same 1XTG chain A crystal coordinates, camera, surface
settings and common crop. The B-factors are experimental values from that
structure. Relative accessibility uses 960 sphere points per heavy atom, a
1.4 Å probe and all non-water heavy atoms of the crystal complex as occluders.

RMSF comes from chain A of a 100 ns MD trajectory (1,001 frames at 100 ps
intervals), fitted to chain A's backbone in frame 0 after whole-molecule
reconstruction. Exact ordered residue identities match after histidine naming
normalization: GROMACS residues 1–424 correspond to crystal residues 2–425.
The calculated residue values are mapped onto the common crystal reference;
the MD coordinates are not substituted into the RMSF panel. Input hashes,
residue correspondence, the independent numerical check and display settings
are in [property-rmsf.json](property-rmsf.json). The trajectory stays on its
source host; only compact results are needed to assemble the gallery.
Reproduce the remote capture with:

```bash
python3 scripts/build_property_showcase.py --binary /path/to/trajcli --rmsf-only \
  --topology production.tpr --trajectory production.xtc \
  --selection 'segid seg_0_PROA' --fit 'segid seg_0_PROA and backbone' \
  --first 0 --last 1000 --stride 1 --output /path/to/panels
```
