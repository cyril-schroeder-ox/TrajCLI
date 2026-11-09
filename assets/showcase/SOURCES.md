# Gallery provenance

These images were newly generated with ProteinView-light. No screenshot or video
was copied from the original repository. The molecular structures are public
example inputs inherited from that repository.

| Input | Identity | Used for |
| --- | --- | --- |
| [4HHB](https://www.rcsb.org/structure/4HHB) | Human deoxyhaemoglobin | Main image, renderer comparison, colour and selection menus |
| [1UBQ](https://www.rcsb.org/structure/1UBQ) | Ubiquitin | Representations, box, transparent PNG, rotations and export styles |
| [1AOI](https://www.rcsb.org/structure/1AOI) | Nucleosome core particle with DNA and histones | Protein–DNA geometry |
| [1ZVH](https://www.rcsb.org/structure/1ZVH) | VHH D2-L24 bound to hen egg-white lysozyme | Interface and interactions |
| [Bundled AlphaFold file](../../examples/AF3_TNFa.pdb) | Human TNFAIP8L3, accession A0A494C051 | pLDDT colouring |

The last input's legacy filename is misleading. Its PDB header identifies an
**AlphaFold monomer v2.0 prediction of TNF alpha-induced protein 8-like 3**, rather
than an AlphaFold3 model of TNFα. It is unchanged from the public upstream example.

The five input files were verified by Git blob hash against the public upstream
[ProteinView commit](https://github.com/001TMF/ProteinView/tree/9b9a0790bc78f1d2a7c0923905049d27c67c05e2/examples).
The gallery uses no work trajectories, unpublished structures or simulation data.

Text images decode actual PTY output using the bundled molecular glyphs and a
system-font fallback for UI symbols. Headless PNGs use the software renderer;
GIFs use the viewer's recorder. Contact sheets only resize/combine those outputs
and add labels. The [generation script](../../scripts/build_showcase.py) and
[manifest](manifest.json) record the rendering inputs/settings.

The layer example uses ubiquitin with an illustrative `resid 40:45` sidechain
highlight. Its “Binding site” label demonstrates naming; it does not report an
interface calculation. Surface and layer examples are real viewer exports.

## Neon glow comparison

[glow.png](glow.png) uses the unchanged bundled 1UBQ ubiquitin structure,
NewCartoon, High mesh quality and cyan (#03EDF9) for both panels. The right
panel uses Neon with glow 0.7. Both are actual transparent viewer renders,
composited on a dark background and labelled by Pillow.
[Exact settings](glow.json) · [Rebuild script](../../scripts/build_glow_showcase.py).
