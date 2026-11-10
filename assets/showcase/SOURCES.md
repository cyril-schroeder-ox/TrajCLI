# Gallery provenance

These images were generated with **ProteinView-light 0.8.18** from public,
unchanged bundled inputs. No work trajectories or unpublished structures appear.
The [manifest](manifest.json) records the exact binary SHA-256, input hashes,
render settings, key sequences, image hashes and GIF frame counts.

| Input | Identity | Used for |
| --- | --- | --- |
| [4HHB](https://www.rcsb.org/structure/4HHB) | Human deoxyhaemoglobin | Hero image, renderer comparison, colours/group menus, heme atoms and independently styled groups |
| [1UBQ](https://www.rcsb.org/structure/1UBQ) | Ubiquitin | Six representations, combined styles, PNG/GIF exports and glow (plus periodic-cell diagnostic capture) |
| [1BNA](https://www.rcsb.org/structure/1BNA) | DNA dodecamer | Eight nucleotide styles in smooth renders and live terminal views; style chooser |
| [1AOI](https://www.rcsb.org/structure/1AOI) | Nucleosome core particle with DNA and histones | Histones as NewCartoon; DNA as Stubs with nucleotide colours |
| [Bundled AlphaFold file](../../examples/AF3_TNFa.pdb) | Human TNFAIP8L3, accession A0A494C051 | pLDDT colouring |

The last input's legacy filename is misleading. Its PDB header identifies an
**AlphaFold monomer v2.0 prediction of TNF alpha-induced protein 8-like 3**,
rather than an AlphaFold3 model of TNFα. These inputs match the public upstream
[ProteinView examples](https://github.com/001TMF/ProteinView/tree/9b9a0790bc78f1d2a7c0923905049d27c67c05e2/examples)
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
the bundled FineDots TTF at exact 12 × 24 cell pitch with a system-font fallback
for UI symbols. This avoids desktop-specific font/line-spacing changes. Nothing
is redrawn as a mock interface. Some images crop to the viewport or focused panel;
contact sheets resize/combine outputs and add labels.

Smooth PNGs use the viewer's software renderer at **High mesh quality**. Export
comparisons use one frozen camera; their pixel and terminal appearances differ
as they do in the application. Both GIFs come from the built-in **36-frame,
full-turn, infinitely looping recorder**, without a duplicated endpoint. The
layer example highlights `resid 40:45` as **Residues 40-45**, an illustrative
selection with no claim of a binding site or interface calculation.

`open-inputs.png` shows a public AlphaFold accession entered before download;
no private path is displayed. Captures use isolated temporary preferences and
do not change the user's terminal font, saved views or material library.

Rebuild with Pillow, pyte and a Python environment containing MDAnalysis:

```sh
python scripts/build_showcase.py --binary /path/to/proteinview --python /path/to/python
```

## Neon glow comparison

[glow.png](glow.png) uses bundled 1UBQ, NewCartoon, High quality and cyan
(#03EDF9) in both panels. The right panel uses Neon with glow 0.7. Both are
actual transparent viewer renders composited on a dark background and labelled.
[Exact settings](glow.json) · [Rebuild script](../../scripts/build_glow_showcase.py).
