# Molecular property colours

Open **E**, select **Colour scheme**, and use Left/Right. These schemes
work in terminal views, pixel rendering, PNGs and recordings, and are retained
in saved views. The `c` viewport shortcut cycles the same schemes.

| Scheme | Values and native colours |
| --- | --- |
| Hydrophobicity | Kyte–Doolittle: −4.5 Teal, 0 White, +4.5 Ochre |
| Residue charge | Formal side-chain charge: negative red, neutral white, positive blue |
| Potential | Coulombic potential: −10 red, 0 white, +10 blue, kcal/(mol·e) |
| B-factor | Mean residue B-factor from the structure (Å²); also available for ligands |
| Relative accessibility | Calculated solvent-accessible area divided by the residue normalization area; Viridis, 0–1 |
| RMSF | Mean atomic RMSF per polymer residue over a fitted frame window (Å); Viridis, 0–maximum |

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
Explicit entity colours retain precedence. Use Hydrophobicity for the continuous Kyte–Doolittle scale.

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
on load and are not embedded in saved-view files.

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

## Accessibility and RMSF

Calculate these properties in the command bar or through the Python API:

```text
property sasa
property sasa 960 1.4
property rmsf 0 999 5 'protein and backbone'
property values 0 100
color sasa
color rmsf
```

Frame ranges are zero-based and inclusive. `property` calculates and selects the
scheme; `color sasa` and `color rmsf` reuse retained results. `property values`
returns up to 10,000 residue values per page with chain, residue and insertion-code
identities. Results retain their calculation context in saved views and undo
history. Applying settings to different inputs discards calculated values.

Accessibility is a **snapshot**, rather than a quantity recomputed during
playback. It uses Shrake–Rupley sphere sampling (default 960 points per heavy atom,
1.4 Å solvent probe) and tabulated van der Waals radii. All non-water heavy solute
atoms occlude the surface, including atoms excluded from display. The calculation
uses the reconstructed isolated system; periodic copies are not included. An
unsupported element produces an error rather than a guessed radius.

Standard amino-acid areas are normalized using the theoretical ALLOWED maxima of
[Tien et al. (2013)](https://doi.org/10.1371/journal.pone.0080635). Nonstandard
residues and nucleic acids have no assigned normalization and appear grey.
Values above one are retained numerically and clipped only for colour mapping.
Absolute areas (Å²), sampling and probe settings are retained in the saved data.
The radius model and numerical sampling affect the result; incomplete structures
can overestimate exposure. [Shrake and Rupley (1973)](https://doi.org/10.1016/0022-2836(73)90011-9),
[Bondi (1964)](https://doi.org/10.1021/j100785a001).

RMSF requires at least two trajectory frames or ensemble models. Loaded atom
membership is frozen for the calculation; an optional target selection restricts it further. Hidden loaded atoms remain included unless excluded by that target. Each frame is fitted to frame 0 using
the supplied selection, the configured alignment selection, or protein backbone
and nucleic-acid P atoms by default. Fitting requires three non-collinear atoms.
The calculation streams frames with a running mean and variance; it does not
retain a trajectory in memory. The displayed residue value is the mean of its
atomic RMSFs. The selected frame window and fit selection remain attached to the
result; playback does not change them. [GROMACS RMSF reference](https://manual.gromacs.org/current/onlinehelp/gmx-rmsf.html).

The gallery's RMSF example uses chain A (424 residues) from a 100 ns molecular
dynamics trajectory based on 1XTG: 1,001 frames at 100 ps intervals, whole-molecule
reconstruction, fitted to chain A's backbone in frame 0. The target contains only
chain A. All six property panels share the 1XTG chain A crystal coordinates, camera
and common crop. MD RMSF values are mapped after verifying all 424 residue
identities (GROMACS 1–424 → crystal 2–425; histidine naming normalized). The
B-factor panel retains the experimental crystal values. Exact selections, frame
range and input hashes accompany the image in
[the gallery provenance](../assets/showcase/property-rmsf.json).
Crystallographic B-factors also include static disorder and are not direct MD
RMSF measurements. [RCSB guide](https://pdb101.rcsb.org/learn/guide-to-understanding-pdb-data/dealing-with-coordinates).
