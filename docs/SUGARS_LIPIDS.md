# Sugars and lipids

Open **G**, choose **Sugars** or **Lipids** and add/show that group. Then use
**L → new layer**, select its expression and choose a representation:

| Representation | Depiction |
| --- | --- |
| Sugars: SNFG symbols | One 3D symbol at each complete recognised sugar ring |
| Sugars: Filled rings | Filled ring faces with selected atoms and bonds |
| Lipids: Heads and tails | Polar head markers and the actual heavy-atom skeleton, including branches and sterol rings |

In the G list, Ctrl+L creates a layer from the selected group. The L editor's
Representation checklist combines styles with independent material, opacity,
colour and size controls. Hide the base row in L to inspect only your overlays.
The styles work in text, native pixel rendering, PNGs and recordings; trajectories
update them from the same PBC-processed coordinates as other representations.
Saved views retain them. Atom identity, selections and exported coordinates do
not change. Custom colour overrides also override the symbolic palette.

## Recognition and chemical limits

Recognition uses the explicit, shared [bundled table](../assets/molecule-names.json).
It covers common PDB monosaccharides and selected CHARMM aliases, plus common
phospholipid, sphingolipid and sterol names (including POPC/POPE/POPS, DPPC,
CHOL/CHL1 and PDB CLR/CHS). It is deliberately not a complete chemical dictionary.
Unrecognised names remain available through Ball and stick, Spheres and Surface;
the specialist styles draw recognised residues only. Names are case-sensitive.
`CL` is chloride, and `CHL` is chlorophyll; neither is treated as a lipid alias.

Glucose/mannose/galactose use blue/green/yellow spheres; GlcNAc/GalNAc use
blue/yellow cubes, fucose a red cone, Neu5Ac a purple diamond and xylose an
orange star. Shapes and RGB assignments adapt the [NCBI SNFG standard](https://www.ncbi.nlm.nih.gov/glycans/snfg.html)
to 3D. Symbols follow the ring orientation; they do not annotate linkage positions,
anomericity, substitutions or stereochemical variants. Use atomic detail and the
source topology for those distinctions. Residue identities follow the
[wwPDB Chemical Component Dictionary](https://www.wwpdb.org/data/ccd); lipid names
also follow the [CHARMM-GUI lipid library](https://www.charmm-gui.org/?doc=archive&lib=lipid).

A sugar ring requires a closed five- or six-atom covalent path containing one
oxygen. Missing/unselected ring atoms or bonds retain atomic detail instead of
inventing a ring. Inter-sugar symbol links require supplied inter-residue bonds;
nearby residues are never connected merely by proximity. No linkage labels are
guessed. The same atom mask applies to atomic fallback geometry.

Lipid head markers use phosphate P/PO4, sterol ROH, or otherwise supplied O/N
positions. Carbon skeletons retain unsaturation geometry, branches and rings;
this is a display abstraction, not a membrane surface or a bond-order analysis.
Coarse-grained lipids need supplied bead connectivity; unsupported cases retain
atomic/bead detail. No tails or missing atoms are synthesised.

Supplied topology/CONECT connectivity takes precedence. Only without connectivity
is the existing covalent-distance rule used within each residue, with a 512-atom
fallback limit. Minimum-image geometry uses the viewer's existing cell. Global
mesh budgets fail explicitly rather than truncate molecules. Default atomistic
views and default loaded selections are unchanged.
