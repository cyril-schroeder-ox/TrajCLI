# Species and atom selections

Press **Shift+G** for the topology-backed selection menu. Arrows choose a group;
Space adds/removes the whole group. Partial selections show `[-]`. The list includes
protein, nucleic acids, water, available chains/segments/molecule types, and
non-polymer residue names such as POPC, LIG, NA or CL. Groups are resolved against
the full original topology, including atoms absent from the initial render cache.

Downloaded mmCIF files use a bundled streaming reader; no optional mmCIF parser
installation is needed. It retains first-model atom order, author chain/residue
IDs, alternate locations and insertion codes. PDB and mmCIF unitary placeholder
cells (1 Å, 90°) are treated as missing cells, as specified by wwPDB, rather than
used for periodic analysis. Actual trajectory cells retain their existing rules.

Nonempty default groups follow the [GROMACS definitions](https://manual.gromacs.org/documentation/current/reference-manual/analysis/using-groups.html):
System, Protein, Protein-H, C-alpha, Backbone, MainChain, MainChain+Cb,
MainChain+H, SideChain, SideChain-H, Non-Protein, DNA, RNA, Water, non-Water,
Ion, Water_and_Ions, Other and non-polymer residue names. Prot-Masses is offered
when recognized dummy-mass names make it differ from Protein. Backbone contains
N/CA/C; MainChain additionally contains oxygen atoms. The GROMACS SideChain group
includes alpha hydrogens; the visual **Side chain** picking mode excludes atoms
attached to the backbone. Residue-name classification is an educated guess and
does not read a custom GROMACS residuetypes.dat or reconstruct force-field data.
Protein is the first standard group in the list.

**Ctrl+W** opens periodic images. Set copies along X/a, Y/b and Z/c with arrows,
and choose both directions or positive directions only. Zero keeps the original
cell; one in both directions adds its two neighbours on that axis. At most 27
cells are displayed. Copies share geometry, atom identities, selections and
colours; PDB/trajectory exports retain the original system. The cell vectors
also support triclinic systems. Refocusing with O always fits the original cell
and system, keeping the neighbouring copies as surrounding context.
These display settings are saved with the session. No copies are available
without a valid cell.

The first selectable row is **+ New custom selection…**. Select it and press
Enter, or press Ctrl+N for a new selection. Enter edits the selected group.

| Control | Action |
| --- | --- |
| Tab | Complete the expression to its unambiguous prefix |
| Down | Next field: expression, optional name, recomputation, operation |
| Up | Previous field |
| Space | Toggle recomputation while that field is focused |
| Left / Right on Operation | Choose replace / add / remove |
| Ctrl+R | Reset the focused field |
| Enter | Create the group and apply the expression |
| Escape | Cancel the form |

A blank name uses the expression itself. Created groups appear as **Custom: NAME**
at the top of the list and remain available for this viewer session. Space
toggles a listed group. Names are display labels; the expression still uses the
selection language below. Reusing a name updates that group's expression.

**Recompute each frame** defaults to **off**: the group keeps the atom identities
matched when it was created, including when hidden and restored later. Switch it
**on** for a distance/coordinate selection whose membership should follow each
displayed frame. The aligned **Recompute** column shows `[ ]` for fixed custom groups and `[x]` for live groups (a dash for built-in groups); `u` toggles it for the selected custom group. New groups receive focus automatically; a confirmation reports when recomputation is ON or OFF. Turning it off freezes the current
membership. Selections use original atom indices and the current periodic cell;
backward seeks re-evaluate the requested frame. Opted-in queries also update while
their group is hidden, so restoring them uses current membership.

Invalid expressions preserve the scene and group list. An empty result is allowed.
Playback pauses while editing; press Space afterward to resume. Distance expressions
are evaluated against the current frame and periodic cell when created, and on
each displayed frame only for custom groups with recomputation enabled.

Examples (names are case sensitive and must exist in your topology):

```text
resname POPC
resname NA CL
(protein or resname LIG) and not name H*
segid PROA
chainID A
moltype Protein_A
bynum 1:100
index 0:99
water and within 5 of (protein)
resname POPC and within 0.5 nm of (protein)
```

The expression language is [MDAnalysis selection syntax](https://docs.mdanalysis.org/2.11.0/documentation_pages/selections.html),
with an added `within` convenience form. It is not the complete GROMACS selection
language. `bynum` uses **one-based original topology positions**; `index` is
zero-based. Neither renumbers atoms after hiding water. PDB atom serial numbers
can differ from these positions. `resname` means residue/species name; `moltype`
is the molecule-type attribute supplied by a topology such as TPR. Unavailable
attributes produce an error, not guessed identities.

## Distances and periodicity

Distances default to **angstroms**. `within 5 of (protein)` and
`within 0.5 nm of (protein)` are equivalent. `A`, `Å` and `angstrom` are accepted.
`within` includes the reference atoms; add `and not protein` or restrict to
`water`/a `resname` to exclude them. Native MDAnalysis `around` excludes the
reference atoms and retains its usual angstrom semantics.

Spatial queries use minimum-image distances in the **current frame's periodic
cell**, including triclinic cells. They evaluate once when applied, then retain
that atom set during playback; they are not an automatically changing distance
selection. A spatial trajectory selection without a valid cell fails explicitly.
Native PDB CRYST1 and mmCIF cell metadata are retained independently of box
visibility. Invalid cell dimensions fail explicitly. A static file with no cell
describes a non-periodic scene.

## Coordinates, camera and performance

A selection change retains the frame, camera angles, zoom, pan and original
coordinate origin. It releases geometry-centre tracking so new species do not
pull the camera toward a new centre. `O` explicitly centres/fits; Shift+P explicitly
re-enables tracking. The `B` box toggle is also visual only and never fits.

Existing cached atoms can be hidden/restored without rebuilding the trajectory.
Adding atoms outside that cache creates a suitable reader/cache in the background;
the current scene remains visible until the new topology and frame both validate.
All added bonded fragments use the same whole/no-jump reconstruction, initial
image anchor and global alignment reference. Original files are preserved. First
loading a large solvent/lipid selection can take time and reduces render speed.

For static PDB files the Python backend starts only when this menu is opened,
so ordinary static viewing retains its dependency-free Rust path. Advanced
selection requires the optional MDAnalysis environment (`--with-trajectories`
in the installer). Static TPR also needs GROMACS; mmCIF/XYZ availability in this
menu depends on MDAnalysis's reader support and topology attributes. The native
viewer continues to support these files independently.

## Interface analysis

`f` analyses the current frame; `I` requests interaction lines. Trajectory playback
pauses first. Analysis runs in the background and uses the same periodic metric
for inter-chain contacts, ligand pockets and closest atom pairs, whether or not
the box overlay is visible. Interaction segments end at the closest periodic
image of the partner, which may differ from its displayed no-jump image.

Changing frames/selections discards stale analyses and restores normal colours.
A missing/invalid trajectory cell prevents analysis. Static cells, including PDB
CRYST1, are used when supplied; no cell is invented for non-periodic structures.
This implements translational periodicity, not crystallographic space-group mates.
Hydrogen-bond/salt-bridge/hydrophobic labels use distance/element
heuristics; PBC-correct distances do not add angular or protonation validation.

[Selection reference, completion and representation layers](LAYERS.md) cover
atom/residue number aliases and per-group styles. Highlight a group and press
`r` to create a representation layer from it.

Menu lists wrap in both directions with Up/Down.

## Copy and edit groups

Select a row in G and press **Ctrl+D** to duplicate or **Enter** to edit. Space toggles visibility. The editor keeps
Expression, Name and Recompute in that order. **Ctrl+U** clears a field; Enter
applies and Esc cancels. Built-in species/chain groups open a custom copy.
Copying a frozen custom group preserves its exact atom membership. Changing its
expression evaluates the new expression at the current frame. Renaming updates
references in selection history; recompute remains off unless enabled.
Group copies alone retain the current displayed selection. Toggle them normally
to add/remove their atoms. Invalid expressions or duplicate names leave the
existing groups intact. Named history entries reference group memberships and
share a 64 MiB runtime budget instead of retaining a new array on every toggle.

## Visual selection and hover

**Ctrl+E** opens/closes the right-hand Mouse selection panel. Choose **Atom**,
**Side chain**, **Residue** or **Chain** with Left/Right or the mouse, then click the molecule to
select/deselect that entity. Yellow markers and the picked-atom count confirm
selection. Choose **Colour**, **Representation** or **Save picks as a custom
group** to review the corresponding editor; Enter applies and Esc cancels.
Colour picks initially use a sphere layer so even one isolated atom is visible;
the same editor allows a different representation. Ordinary drag-to-rotate is
available after closing selection mode; wheel/two-finger-scroll zoom and right/secondary-click-drag pan remain. Pinch gestures are not passed through the terminal mouse input API.

**Hover identity** is optional and works in ordinary navigation as well as
selection mode. Its black label shows the chain, residue/insertion code and atom
name at the chosen granularity. Turning it off restores drag-only reporting.
Hover events are limited to 20 per second; other modal windows suppress them.

Picking uses the current rendered depth and visible atom anchors. Cartoon and
surface pixels between anchors select their nearest visible source atom in
world space. This is an identity anchor for an interpolated surface. The screen
index is invalidated by frame/camera/representation/visibility/material changes;
source replacement clears picks. Groups/layers use original topology indices,
not a screen order or rounded coordinates. New groups freeze membership by
default. Loading identities for a static structure starts its existing selection
backend lazily; ambiguous model/order checks fail visibly rather than selecting
an unrelated atom. Highly fragmented selections must fit the existing 64 KiB
selection-expression limit; no part of a pick is silently dropped.

Side-chain picks include supplied side-chain hydrogens and exclude the alpha carbon, peptide backbone and their hydrogens. Explicit topology bonds determine hydrogen ownership when available; otherwise standard atom names are used. Glycine has no side-chain atoms. Non-protein molecules use Residue or Chain. Picks include the whole entity within the loaded membership, including atoms currently hidden by the display style; they do not silently load excluded atoms. The “Sidechains + CA” representation keeps its alpha-carbon anchor.

The bottom bar always shows the picking size. Press `p` to start selecting at the size already shown, without opening a menu. Further presses cycle **Chain → Residue → Side chain → Atom → Chain** while selection is active. The hint reads **p:select** while rotating and **p:next** while selecting. Press `k` to keep accumulated picks and return to rotation; press it again to resume adding picks at the same selection size. Clicks add entities immediately; clicking a fully selected entity again removes it. In the main view, `Esc` clears all picks and keyboard focus and returns to rotation. In a menu or editor, `Esc` closes that first and preserves picks; press `Esc` again in the main view to clear them. **Clear picks** in the selection panel also clears all picks and focus while keeping the panel active. Clearing picks leaves saved groups, applied colours and representation layers intact. `Ctrl+E` opens the picking actions. The selection-size and keep/edit keys can be remapped in Keyboard bindings, and the displayed shortcut follows the mapping.

While click selection is active and its menu is closed, `Tab` / `Shift+Tab` move focus forward/backward at the current size; `Enter` toggles the focused entity. Residue, side-chain and atom navigation wrap within the focused chain; Chain navigation cycles the loaded chains. Cyan diamonds mark focus, yellow dots/rings mark selected entities, and the identity/count remain visible. Moving focus preserves accumulated picks. Hollow rings locate selected atoms behind a surface; filled dots mark depth-tested front anchors. Mouse picking still rejects hidden atoms. These terminal-cell markers do not alter molecular colours or exported images.
