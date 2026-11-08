# Materials, cartoon widths and surfaces

Press **K** to open Rendering. Changes preview live; colours remain in **E**.

| Control | Action |
| --- | --- |
| Tab / Shift+Tab | Choose protein cartoon, ligand spheres, ion spheres or surface |
| Up / Down | Select a parameter |
| Left / Right | Change a value or choose a preset |
| Enter | Type an exact parameter value |
| c | Save the current material as a new named copy |
| s | Save current choices for future runs |
| d | Reset this target to Matte |
| Esc / K | Close |

The presets are Matte, Translucent matte, Soft matte, Satin, Glossy and Unlit.
Ions default to **Matte**, without a shiny highlight. Copies never modify the
built-in presets. Materials control shading independently of entity colours.

| Parameter | Meaning / range |
| --- | --- |
| Ambient light | Constant illumination, 0–1 |
| Diffuse shading | Directional illumination, 0–1 |
| Highlight strength | Specular highlight, 0–1; zero disables shine |
| Shininess | Highlight concentration, 1–256 |
| Opacity | 0 transparent, 1 opaque |
| Helix width multiplier | Cartoon helices, 0.1–3 |
| Sheet width multiplier | Cartoon sheets and arrows, 0.1–3 |
| Surface grid spacing | Requested Gaussian grid spacing, 0.75–4 Å |

Width multipliers change the ribbon cross-section, preserving coordinates,
backbone paths and camera framing. Materials apply to cartoon triangles,
ligand/ion spheres and surface triangles; backbone/wireframe lines and ligand
bonds retain their existing line shading.

Choices and custom materials are stored in
`$XDG_CONFIG_HOME/proteinview/materials.json` (normally
`~/.config/proteinview/materials.json`). Nothing is written until you save.
A library can be shared or selected explicitly:

```sh
pv structure.pdb --materials my-materials.json
pv structure.pdb --helix-width 0.7 --sheet-width 0.8
pv structure.pdb --mode surface --surface-spacing 2 --surface-opacity 0.35
```

## Gaussian surface

![Ubiquitin cartoon inside a translucent Gaussian envelope](../assets/showcase/surface-pixels.png)

![The surface in Braille with spatial dithering](../assets/showcase/surface.png)

Press **v** to cycle cartoon, wireframe, surface and backbone. Surface mode adds
a translucent molecular envelope around the cartoon. For independent per-group
styles, use [T: representation layers](LAYERS.md). It uses Gaussian atom
densities and an isosurface, inspired by
[VMD QuickSurf](https://www.ks.uiuc.edu/Research/vmd/vmd-1.9.3/ug/node73.html).
This is an approximate visual envelope, not a solvent-excluded surface or a
surface-area measurement. It does not reproduce VMD's implementation or settings.

The default spacing is 2 Å and opacity is 0.35. Smaller spacing gives a finer,
more expensive mesh. Text-view grids are limited to 80 samples per axis and 250,000 triangles.
Smooth PNG/recording/native-pixel output uses spacing no greater than 1 Å,
a 128-sample axis budget and 750,000 triangles. Gradient normals and interpolated
vertex shading remove the former flat-face lighting. These are still polygonal
approximations; larger scenes are automatically coarsened as a whole.
Very small features can disappear when this limit forces a coarse grid.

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
