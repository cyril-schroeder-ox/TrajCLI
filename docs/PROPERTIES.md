# Residue type, hydrophobicity, residue charge and electrostatic potential

Open **E**, select **Colour scheme**, and use Left/Right. These schemes
work in terminal views, pixel rendering, PNGs and recordings, and are retained
in saved views. The `c` viewport shortcut cycles the same schemes.

| Scheme | Values and native colours |
| --- | --- |
| Residue type (VMD) | Basic blue, acidic red, polar green, nonpolar white; unknown grey |
| Hydrophobicity | Kyte–Doolittle: −4.5 Teal, 0 White, +4.5 Ochre |
| Residue charge | Formal side-chain charge: negative red, neutral white, positive blue |
| Potential | Coulombic potential: −10 red, 0 white, +10 blue, kcal/(mol·e) |

```sh
trajcli structure.pdb --color restype
trajcli structure.pdb --color hydrophobicity
trajcli structure.pdb --color charge
trajcli production.tpr production.xtc --color electrostatic
```

The palette uses Teal (`#008B8B`), White (`#FFFFFF`) and Ochre (`#B7860B`),
matched to colour-managed sRGB samples of the reference ChimeraX palette;
it is **residue hydropathy**, not ChimeraX's molecular lipophilicity potential
(MLP). The standard twenty Kyte–Doolittle values are used, with common protonation
and MSE aliases. Unknown residues and nonprotein molecules are grey.

Residue charge is an explicit, simple annotation: Asp/Glu/CYM are −1;
Arg/Lys/HIP/HSP are +1. HIS/HID/HIE are neutral, as are protonated ASH/GLH and
neutral LYN. Termini, nucleotide phosphates and ligand charge states are not
inferred. This scheme is not a pH-dependent titration calculation.

## VMD residue type

This categorical scheme combines residue charge class and polarity. The standard
residues follow VMD's ResType defaults, including HIS as basic, GLY as polar and
CYS as nonpolar. CHARMM HSD/HSE are polar and HSP basic. Additional aliases are:
HID/HIE, ASH/GLH and LYN polar; HIP basic; CYM acidic; MSE nonpolar. CYX and LYR
follow VMD's nonpolar assignment. This is a residue classification, not an
inference of protonation or a calculated charge. Unknown residues and nonprotein
molecules are grey. The native palette remains available independently of any
chosen Matplotlib map; categorical map changes preserve the classifications.

Use E's scheme selector or `c`: Hydrophobicity → Residue type (VMD) → Residue charge → Potential. Layers can choose `restype` independently, so it
also works for selected chains, residues, sidechains and atoms, including surfaces.
Explicit entity colours retain precedence. The continuous Kyte–Doolittle
hydrophobicity scheme remains available alongside it.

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

- [VMD ResType tutorial](https://www.ks.uiuc.edu/Training/Tutorials/vmd/vmd-tutorial-large.pdf).
- [VMD residue-type definitions (source mirror)](https://github.com/thatchristoph/vmd-cvs-github/blob/master/vmd/scripts/vmd/restypes.dat).
- [VMD category colours (source mirror)](https://github.com/thatchristoph/vmd-cvs-github/blob/master/vmd/scripts/vmd/colordefs.dat).
