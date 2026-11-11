# Selection completion and representation layers

**G loads atoms; L styles them.** A layer defines one visual selection
and one or more representations. Each style has independent colour,
material, opacity and size controls; several layers can still cover the same atoms.
They share the base camera, coordinates, periodic cell and depth buffer in the
live view, screenshots and recordings.

## Complete a selection

The G expression form lists common selectors by atom, residue and molecule.
Press **Tab** to extend the current word to the longest unambiguous prefix.
When several choices remain, the form shows matching suggestions; keep typing
and press Tab again. Values such as residue names, atom names, chains and
segments come from the loaded topology, including currently hidden species.
Completion is local and does not read trajectory frames.

For example, `chai` + Tab becomes `chainID `. If chain IDs are `PROA` and `PROB`,
`chainID P` + Tab extends only to `chainID PRO`. Add `A` and Tab to finish `PROA`.
Keywords and topology values are case-sensitive. Completion does not invent
atom numbers or silently change expressions as you type.

| Selector | Meaning |
| --- | --- |
| `atomnr` / `bynum` | Consecutive **1-based** original topology atom numbers |
| `index` | Consecutive **0-based** original topology atom indices |
| `resid` | Residue ID from the topology; supports ranges |
| `resnr` / `resnum` | Canonical residue number from the topology |
| `resname` | Residue name, e.g. `POPC`, `ALA`, `ZN2` |
| `name` | Atom name, e.g. `CA`, `CB`, `NZ` |
| `chainID` | Original chain identifier |
| `segid` | Segment identifier |
| `moltype` | Molecule type, when supplied by the topology |
| `element` / `type` | Element or topology atom type |
| `protein`, `nucleic`, `water`, `backbone` | Standard presets |
| `and`, `or`, `not`, parentheses | Boolean combinations |
| `within`, `around` | Periodic distance queries; Å by default, explicit `nm` accepted for `within` |

These are convenient common selectors, not the whole parser.
[MDAnalysis selection documentation](https://docs.mdanalysis.org/2.10.0/documentation_pages/selections.html)
describes additional topology attributes, wildcards and selection syntax.
`atomnr` and `resnr` are ProteinView aliases; `within` is ProteinView's
unit-aware, reference-inclusive distance expression.

In G and L, **Up / Down** moves to the next / previous field.
Enter applies; Escape cancels the form. Blank names use the expression.

## Combine representations

Open **L**, then **Ctrl+N** for a new layer. Alternatively, highlight an existing group
in **G** and press **L** to create a layer with that group's expression already
filled in. Menus pause trajectory playback; press Space after closing to resume.

| Control in L | Action |
| --- | --- |
| Up / Down | Choose the base row or a layer |
| Ctrl+N | New layer |
| Enter | Edit the selected layer |
| Ctrl+D | Duplicate the selected layer |
| Space | Show / hide the base or selected layer |
| Delete | Remove the selected layer |
| Esc | Close |

The base row preserves the existing `v` representation control. Hide it when you
want all visible representations to come from explicit layers. Layers remain
independent when you change the base style. Up to 16 layers are available per
session; saved views retain them across runs.

In the editor, select **Representation** and press **Enter** to manage styles:

- **Space** adds or removes the highlighted style; at least one must remain.
- **Ctrl+F** finds a style by name. Up/Down wraps through the list.
- **Enter** selects a style and returns to its appearance controls. The editor
  labels these **Appearance for: …** when the group has multiple styles.
- **Esc** undoes changes made in the style list and returns to the editor.

For example, add **Surface + NewCartoon** once to a `protein` selection. Set
Surface opacity to 0.25 and NewCartoon opacity to 1; each can have a different
colour/property and material. Enter on Representation lets you switch which
style you are editing; Left/Right on that field also switches between combined
styles without replacing them. Apply the whole layer with Enter from another field.
The list shows the combined styles on one row. M also lists each style separately
for material assignment. Duplication and saved views preserve every style.

Surface itself draws only a surface, without an implicit cartoon underneath.

In the editor, Up/Down selects a field. Left/Right changes representation,
material preset or opacity. Text fields accept typing and Backspace; **Ctrl+U**
clears the current field. Tab completes expressions; Enter applies the layer.
Invalid expressions keep the previous view and show an error.

Representations include NewCartoon, Cartoon, Tube, Surface, Backbone, Ball and stick,
Sidechains + CA, and Spheres. A cartoon includes whole residues touched by the
selection; it never connects across an unselected residue. Other styles use the
exact atom selection. Sidechains + CA excludes protein N, C, O and OXT atoms,
retaining CA as an anchor. The global `J` hydrogen toggle also applies to layers.

Colour choices are **inherit**, **element**, or a **single RRGGBB hex colour**.
The `g` ligand toggle affects the base representation; explicit layers use their
own visibility. Each style has an independent material preset, opacity, atom-radius multiplier and bond-width multiplier. Radius uses 0.1–5; bond width uses 0.1–5, with 1 retaining the previous size. Presets include named
copies made in M; subsequent edits in M do not alter an existing layer's copy.

A typical scene uses:

| Layer | Selection | Style | Opacity |
| --- | --- | --- | --- |
| Protein styles | `protein` | NewCartoon + Surface | 1 / 0.25 |
| Residue detail | `resid 40:45` | Sidechains + CA | 1 |
| Highlight | `chainID A and resid 50` | Ball and stick, single colour | 1 |

Add or remove styles inside Protein styles to reuse that selection. Duplicate
a group when you want a separate selection or a second version of the same style.

![One protein selection with NewCartoon and Surface; NewCartoon appearance controls selected](../assets/showcase/layer-editor.png)

The `resid 40:45` detail is an illustrative selection, not an assigned binding
site. For a mixed protein/DNA scene, see the [nucleosome example](GALLERY.md#mixed-molecules-and-atomic-detail).

## Coordinates, bonds and cost

Layer selections style **currently loaded atoms**; they never load solvent or
refit the camera. Load missing species through G first. The layer list reports
its matched loaded-atom count, including zero for an empty visual subset.
Selections use original topology identities; spatial membership is refreshed for
each displayed frame using that frame's full original topology and periodic cell.
Static memberships are cached. Hiding or recolouring a layer does not query the
trajectory again.

Bonds use topology connectivity when available. Files without connectivity use
a visual covalent-radius guess restricted to individual residues; no contacts
between neighbouring residues are invented. Backbone traces connect adjacent
selected CA/C4′ anchors within one chain. Bond displacements use the current
minimum-image cell; wrapped bonds have half-bonds attached to their own displayed
atoms. These visual guesses are not a replacement for chemical topology.

Layer geometry is cached during rotation, zoom and terminal resizing. Coordinate,
selection or geometry-setting changes rebuild it. Surfaces are costlier than
selected sidechains; hide unneeded layers for faster playback. Smooth exports
use finer surface geometry; text rendering uses spatial dithering for opacity.

On the Colour row, Left/Right cycles element → inherit → hex (and back).
Hex mode shows a live colour swatch; type six hex digits to replace the value.
Switching modes retains the last hex colour.

Layer editors start on Expression, with Name immediately underneath, followed by representation and appearance settings.

Select a layer and press **Ctrl+D** to duplicate, or **Enter** to edit. A copy keeps
its expression, representation, visibility, colours and material; its independent
ID and unique suggested name prevent overwriting the original. Edit Expression
then Name using the usual field controls; Ctrl+U clears a field. Enter applies,
Esc cancels. Ctrl+Q mesh quality also applies to these layers.

## Colour picker and glow

Enter on the Colour field opens the same RGB / HSV / named-colour picker as E.
Applying returns to the size field; Enter then applies the layer. Choose Neon
as the material preset for a soft halo on just that layer. Copies preserve the
material, glow, colour and geometry controls. [Colours](COLOURS.md) · [Glow](GLOW.md).

## Independent properties and inherited materials

Each layer can use its own colour property. On its **Colour** field press
**Ctrl+F**, search for **hydrophobicity**, **electrostatic**, **charge**, or another
scheme, and press Enter. Colours are evaluated using that layer's selection;
electrostatic source charges come from the full loaded scene. For example, select
`chainID A` in one layer and colour it by hydrophobicity; use `chainID B` in
another layer with electrostatic colouring. Hide the base representation when
you want only these independent layers. Fixed hex colours keep their priority.

The material choice includes **Inherit** in both L and M. Inherited layers use
matching group assignments or the global protein/surface default, including
opacity; explicit presets remain independent. Ctrl+R in M returns to Inherit.
Copying or saving a layer preserves both its colour property and inheritance.

Sugar SNFG symbols, filled sugar rings and lipid head/tail cartoons are also available in the Representation checklist. Load the matching Sugars/Lipids group first if needed; see [sugars and lipids](SUGARS_LIPIDS.md).
