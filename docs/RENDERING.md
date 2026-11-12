# Materials, cartoon widths and surfaces

Press **M** to open **Materials by group**, initially focused on **General**.
The list includes the same selection groups as G, plus representation layers.

![Materials assigned by selection group](../assets/showcase/group-materials.png)

Up/Down selects a row; Enter opens its editor. Right also opens **General** and
the **molecule defaults**. On group/layer rows, Left/Right assigns a material,
including Inherit. Ctrl+F finds a group, Ctrl+R restores inheritance, and Esc goes back.
Changes preview live; colours remain in **E**.

Group assignments change the material of existing base geometry without adding
an overlay. Overlaps use the last assignment in the saved assignment order.
Surface faces take the material of the nearest atom; explicit representation
layer materials take precedence over group assignments. Assignments follow the
loaded atoms, and named custom groups retain their frozen/live membership.
Custom groups with identical expressions retain separate material assignments.
Assignments are part of saved views; presets are shared with L.

Choose **General** at the top for whole-view brightness and base bond width.
The **Protein / Ligand / Ion / Surface defaults** entries below contain materials and atom
sizes. The following controls apply inside the material parameter editor:

| Control | Action |
| --- | --- |
| Up / Down | Next / previous field, including Target |
| Left / Right | Adjust the focused slider, target or preset; Shift takes larger steps |
| Mouse click / drag | Adjust a slider (enable mouse capture with Q in the view) |
| Enter | Type an exact parameter value |
| Ctrl+D | Duplicate the current material with a unique name |
| Ctrl+N | Create a new named material, starting from neutral Matte values |
| c / v | Copy / paste material values |
| Ctrl+Q | Cycle Low / Medium / High mesh quality |
| Ctrl+S | Save choices and edits to the selected custom material |
| Ctrl+R | Reset the focused field |
| Esc | Close |

The presets are Matte, Translucent matte, Soft matte, Satin, Glossy, Neon and Unlit.
Neon combines a bright core with a soft coloured halo; [glow controls](GLOW.md).
Ions default to **Matte**, without a shiny highlight. Copies never modify the
built-in presets. Materials control shading independently of entity colours.

To create a material, open **M → a group → Enter**, then **Ctrl+N** for a fresh
material or **Ctrl+D** to start from the current material. Name it, adjust the six
sliders (ambient, diffuse, highlights, shininess, opacity and glow), and press
**Ctrl+S** to keep your finished preset across sessions. Enter on a slider accepts
an exact value. The view previews changes immediately; Esc returns to the group
list. Creating a new material starts from Matte values, with every parameter
editable. Selecting a different preset does not overwrite your saved materials.

| Parameter | Meaning / range |
| --- | --- |
| Ambient light | Constant illumination, 0–1 |
| Diffuse shading | Directional illumination, 0–1 |
| Highlight strength | Specular highlight, 0–1; zero disables shine |
| Shininess | Highlight concentration, 1–256 |
| Opacity | 0 transparent, 1 opaque |
| Glow strength | Soft coloured halo, 0–1; 0 disables it |
| Helix width multiplier | Cartoon helices, 0.1–3 |
| Sheet width multiplier | Cartoon sheets and arrows, 0.1–3 |
| Surface grid spacing | Requested Gaussian grid spacing, 0.75–4 Å |

Width multipliers change the ribbon cross-section, preserving coordinates,
backbone paths and camera framing. Materials apply to cartoon triangles,
ligand/ion spheres and surface triangles; backbone/wireframe lines and ligand
bonds retain their existing line shading.

Choices and custom materials are stored in
`$XDG_CONFIG_HOME/trajcli/materials.json` (normally
`~/.config/trajcli/materials.json`). Nothing is written until you save.
A library can be shared or selected explicitly:

```sh
trajcli structure.pdb --materials my-materials.json
trajcli structure.pdb --helix-width 0.7 --sheet-width 0.8
trajcli structure.pdb --mode surface --surface-spacing 2 --surface-opacity 0.35
```

![Current material editor with Neon and glow controls](../assets/showcase/materials.png)

## Atom and bond sizes

In **M → Ion defaults** or **M → Ligand defaults**, then
use Up/Down to select the radius multiplier. Left/Right changes it by 0.1;
Enter opens exact numeric entry. Ctrl+R restores the default. Multipliers range
from 0.1 to 5; 1 preserves the existing size. Ions start at a visual radius of
0.9 Å; ligand atom radii depend on element. These controls affect the base view.

**M → General** exposes the base bond-width multiplier (0.1–3).
Cartoon helix/sheet widths and surface grid spacing remain available. Geometry
settings are independent of shading presets. Ctrl+S saves them in the material
library for future sessions; saved views also retain them.

In **L**, each layer has its own atom-radius and bond-width multipliers. Atom
radius applies to Spheres, Ball and stick, Sidechains and Backbone atom meshes;
bond width applies to styles that draw bonds. Layer size controls are independent
of the base representation. A layer multiplier of 1 keeps the factory size; old
states retain their original inherited width when restored. Layer bond width uses
0.1–5. Duplicating a layer preserves both values. All controls
apply to text views, PNGs and recordings without changing atom positions,
connectivity, selections or analysis distances. Old saved files retain the
previous sizes when these fields are absent.

```sh
trajcli structure.pdb --ion-radius-scale 2 --ligand-radius-scale 1.3 --bond-scale 1
```

## Gaussian surface

See the envelope in the [representation comparison](GALLERY.md#protein-representations).

Press **v** to cycle NewCartoon, wireframe, surface, backbone, Tube and Cartoon. Surface mode draws
only the molecular surface. To include ribbons too, explicitly combine Surface
and NewCartoon in L. For independent per-group
styles, use [L: representation layers](LAYERS.md). It uses Gaussian atom
densities and an isosurface, inspired by
[VMD QuickSurf](https://www.ks.uiuc.edu/Research/vmd/vmd-1.9.3/ug/node73.html).
This is an approximate visual envelope, not a solvent-excluded surface or a
surface-area measurement. It does not reproduce VMD's implementation or settings.

The default spacing is 2 Å and opacity is 1 (opaque). Existing saved views and
material preferences retain their chosen opacity. Smaller spacing gives a finer,
more expensive mesh. Low uses the existing detail policy: 80 samples per axis
for text and 128 for smooth exports. Medium and High refine the grid.
Gradient normals and interpolated vertex shading preserve smooth lighting.
Surfaces coarsen as a whole when the scene budget is reached; very small features
can disappear. Atom/bond layers report a budget error rather than drawing a
partial selection.

## Mesh quality and memory

Quality controls polygon density independently of pixel resolution:

| Quality | Cartoon spline / ring subdivisions | Layer sphere latitude / longitude |
| --- | --- | --- |
| Low | Existing detail (14 / 12 for a full-detail small structure) | 6 / 8 |
| Medium | 2× subdivisions in each direction | 12 / 16 |
| High | 4× subdivisions in each direction | 24 / 32 |

Text cartoons retain screen-space LOD. Analysis coordinates and camera framing
are unchanged. Analytically shaded ligand/ion disks are already continuous;
quality increases the explicit triangle meshes used for layer spheres and bonds.

Use **Ctrl+Q** everywhere: in the live scene, materials, PNG and recording options.
In H, Up/Down selects the Resolution field; Left/Right changes pixel dimensions. Terminal-view
exports preserve the displayed appearance; quality controls apply to smooth renders.
The command-line equivalent is `--quality low|medium|high`. Saved views retain it;
older saved views default to Low.

The combined scene has a budget of 500,000 / 1,000,000 / 2,000,000 triangles for
Low / Medium / High. Base meshes and visible layers share it. Cartoon/surface
detail can adapt to fit; large atom/bond selections can require fewer visible
layers. Retained/projected geometry can require roughly 0.5 / 1 / 2 GiB at these
budgets, in addition to topology, grids, pixels and reader memory. Typical small
scenes use much less. The budget bounds geometry, not total process RAM.
Cached geometry is borrowed directly during rendering, avoiding combined copies.

The envelope uses the visible selection and its existing PBC-processed
coordinates, without independently wrapping atoms or refitting the camera.
Ligand visibility and hydrogen visibility also affect the envelope. Periodic
selection distances continue to use the original topology and current cell.

Density and triangles are cached during rotation, zooming and window resizing.
Changing coordinates, selection, colours or grid spacing rebuilds the surface.
Surface playback therefore costs more than cartoon playback; use a larger grid
spacing or a frame stride for large trajectories.

## Transparency and exports

Smooth renders use weighted blended transparency, an approximation that avoids
sorting triangles each frame. Opaque geometry still occludes transparent
geometry correctly; overlapping translucent layers have approximate colour
ordering. See the [weighted blended transparency paper](https://www.jcgt.org/published/0002/02/09/).
There is no refraction or ray tracing.

Mouse controls and layers use the same renderer, including smooth gradient shading.

PNG exports can preserve partial alpha over a transparent background. GIF and
MP4 composite against the chosen background. In **H** (screenshots) and **V**
(recordings), choose **Terminal view** to keep the text/pixel look or **Smooth
render** for the rasterized molecular scene. These choices use the same camera,
widths and material settings.

Braille and other text views approximate translucency with a fixed spatial
pattern: fewer occupied dots let the underlying cartoon show through. This
reuses the existing font and does not animate the pattern. Multiple dot sizes
would require extra glyph encodings and font support without providing true
alpha blending; they are not needed for this inexpensive approximation.

Silhouettes use geometric coverage before transparency dithering, preserving
coloured interiors for translucent materials in terminal views.

## Display brightness

In M, open General and find **Brightness (whole view)** (Ctrl+F
searches controls). Left/Right or the mouse slider adjusts 0.25–3 in 0.05 steps;
Enter accepts an exact value and Ctrl+R resets to 1. This display-only RGB gain
brightens matte/shaded molecular rendering while retaining the scientific
colour map, geometry, depth, transparency, black outlines and background.
Highlights can clip at high values. It applies to terminal views and all image
and video exports; saved views retain it. M's Save action remembers it for
future launches. `--brightness 1.5` sets it for a command-line run.

The default 1 bypasses the pass entirely. Other values use a 256-byte lookup
table in place, with no additional framebuffer allocation.
