# DNA, RNA and atom-level views

[Guide index](README.md) · [Layers](LAYERS.md) · [Gallery](GALLERY.md)

Press **N**, type a style name or use Up/Down, and press Enter. Esc cancels.
The status bar shows the selected DNA/RNA style. **E → Nucleotide** selects
base colours: A orange, T/U sky blue, G bluish green and C reddish purple. Protein chains retain
chain colours in this scheme; explicit colours keep their priority.

| Style | Depiction |
| --- | --- |
| Plain | Atoms and bonds |
| Filled | Atoms and bonds with filled sugar and base rings |
| Slab | Atomic sugar/backbone, filled sugar rings and rectangular bases |
| Tube/Slab | Sugar backbone and connectors with rectangular bases |
| Tube/Ellipsoid | Sugar backbone and connectors with smooth oval bases |
| Tube/Muffler | Sugar backbone and connectors with flattened cylindrical bases |
| Ladder | Backbone and geometrically matched Watson–Crick rungs; unpaired bases remain stubs |
| Stubs | Backbone and separate half-rungs |

Compare all eight styles in [Braille dot views of DNA and RNA, followed by smooth renders](GALLERY.md#dna-and-rna-styles).

These modes follow the visual conventions of the
[ChimeraX nucleotide representations](https://www.cgl.ucsf.edu/chimerax/docs/user/commands/nucleotides.html).
Base shapes align with the ring plane and remain aligned during trajectory
updates and rotations. No atom coordinates or selections are changed.

```sh
trajcli structure.pdb --nucleotide-style tube-ellipsoid --color nucleotide
trajcli structure.cif --nucleotide-style filled --color element
```

In **L**, choose a **Nucleotides: …** representation to style an individual chain
or selection. You can combine different nucleotide modes in one view. Materials,
opacity and colour properties remain independent. Saved views include the styles.

## Atoms and small ligands

**L → Ball and stick** or **Spheres** works for small ligands, nucleic acids and
protein atoms. Use a selection such as `resname HEM` or `nucleic`. Atom-radius
and bond-width multipliers control their visual size; **J** toggles hydrogens.
Atomic detail comes from the atoms present in the input, without inventing
missing atoms or bond orders. See the [heme example](GALLERY.md#mixed-molecules-and-atomic-detail).

Native nucleotide depictions infer intra-residue covalent bonds by distance and
connect adjacent O3′–P atoms only when close enough. Native PDB ligands use explicit CONECT bonds when present; atomic layers and
trajectory ligands use supplied topology bonds when available. Distance-based
fallbacks are used only without supplied connectivity. Ladder pairing uses compatible base identities,
ring-plane geometry and canonical heavy-atom contact distances. This geometric
approximation does not run ChimeraX's hydrogen-bond calculation or report a
hydrogen-bond analysis.

The nucleotide palette uses the colourblind-friendly
[Okabe–Ito colours](https://jfly.uni-koeln.de/color/): A `#E69F00`, T/U `#56B4E9`,
G `#009E73`, C `#CC79A7`, and I `#F0E442`. DNA and RNA use the same base identities;
unknown/noncanonical bases retain their applicable fallback colour.
