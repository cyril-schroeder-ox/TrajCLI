# Hydrophobicity, residue charge and electrostatic potential

Open **E**, select **Colour scheme**, and use Left/Right. The three new schemes
work in terminal views, pixel rendering, PNGs and recordings, and are retained
in saved views. The `c` viewport shortcut cycles the same schemes.

| Scheme | Values and native colours |
| --- | --- |
| Hydrophobicity | Kyte–Doolittle: −4.5 Dodger Blue, 0 White, +4.5 Orange Red |
| Residue charge | Formal side-chain charge: negative red, neutral white, positive blue |
| Potential | Coulombic potential: −10 red, 0 white, +10 blue, kcal/(mol·e) |

```sh
pv structure.pdb --color hydrophobicity
pv structure.pdb --color charge
pv production.tpr production.xtc --color electrostatic
```

The [Chimera hydrophobicity palette](https://www.cgl.ucsf.edu/chimera/docs/UsersGuide/tutorials/surfprop.html)
uses Dodger Blue (`#1E90FF`), White (`#FFFFFF`) and Orange Red (`#FF4500`);
it is **residue hydropathy**, not ChimeraX's molecular lipophilicity potential
(MLP). The standard twenty Kyte–Doolittle values are used, with common protonation
and MSE aliases. Unknown residues and nonprotein molecules are grey.

Residue charge is an explicit, simple annotation: Asp/Glu/CYM are −1;
Arg/Lys/HIP/HSP are +1. HIS/HID/HIE are neutral, as are protonated ASH/GLH and
neutral LYN. Termini, nucleotide phosphates and ligand charge states are not
inferred. This scheme is not a pH-dependent titration calculation.

## Calculated potential and charge provenance

The status and E menu distinguish **Potential (partial charges)** from
**Potential (formal approximation)**:

- Complete topology charges (e.g. TPR) are used as supplied, including loaded
  hydrogens, ions, ligands and solvent. Hiding hydrogens does not discard their
  charges. Missing or nonfinite charges are never silently treated as zero.
- Without complete partial charges, a formal side-chain approximation places
  the residue charges above on their charged functional-group atoms. CA/first
  atom is used only when that group is missing, such as a CA-only structure.
  Termini, ligands, ions and nucleic-acid charges are omitted in this fallback.
  It does not assign a force field or add hydrogens.

The field is `332.06371 Σ qᵢ/(4 rᵢ²)`, with charge in elementary charges and
separation in Å: a distance-dependent dielectric ε = 4r. These dielectric and
colour-range conventions follow ChimeraX's Coulombic display. Atoms sample at
their positions, excluding coincident source points; ribbons sample at the
residue's backbone/first atom. Surfaces sample the field 1.4 Å outward from each
vertex along its normal. Colour values saturate at ±10.

Potential uses **currently loaded atoms**, including atoms hidden only by
representation/hydrogen visibility. Changing the G selection changes the
sources. Coordinates are the displayed, PBC-processed coordinates; this is a
finite-system Coulombic visualisation, without periodic image sums or a
Poisson–Boltzmann/ionic-strength solvent calculation. Exact agreement with
ChimeraX requires matching structures, charges, sampling locations and surfaces.

A signed Barnes–Hut octree accelerates field evaluation (opening ratio 0.3,
separate positive/negative centres). Leaves are evaluated directly; distances
below 0.5 Å are regularised. The field is rebuilt after coordinate/selection
changes and reused while rotating a paused frame. Derived fields are rebuilt
on load instead of making saved-view files larger. No new runtime dependencies
are required.

Explicit entity/residue colours override atom and ribbon property colours. Potential
surfaces sample the field; explicit layer colour overrides also apply to those
surfaces. Selecting a separate
Matplotlib map switches to a supported map-driven scheme; these property modes
use their native palettes.

## Sources

- [Kyte & Doolittle (1982), original hydropathy scale](https://doi.org/10.1016/0022-2836(82)90515-0).
- [ChimeraX residue hydrophobicity guidance](https://www.rbvi.ucsf.edu/pipermail/chimerax-users/2022-August/004196.html).
- [ChimeraX Coulombic potential conventions](https://www.rbvi.ucsf.edu/chimerax/docs/user/commands/coulombic.html).
- [ChimeraX MLP, a distinct spatial lipophilicity calculation](https://www.rbvi.ucsf.edu/chimerax/docs/user/commands/mlp.html).
