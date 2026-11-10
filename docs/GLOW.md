# Neon glow

[Guide index](README.md) · [Colours](COLOURS.md) · [Materials](RENDERING.md)

Glow adds a soft coloured halo around emitting molecular shapes. Its visual
reference is the bright core and layered shadows of
[SynthWave ’84](https://marketplace.visualstudio.com/items?itemName=RobbOwen.synthwave-vscode).
ProteinView implements its own bloom in the molecular renderer.

![Ubiquitin in cyan: Matte and Neon glow, rendered by ProteinView](../assets/showcase/glow.png)

Same structure, camera and colour; the right panel adds the Neon material.
[Render settings and provenance](../assets/showcase/glow.json).

## Turn it on

1. Open **M**; it starts on **Protein representations**. Change the target for ligands, ions or surface.
2. Select the **Neon** preset, or adjust **Glow strength** on any material.
3. Use **E** to choose the emitted colour. Saturated cyan, magenta and pink work
   particularly well against a dark background.

Glow strength ranges from **0 to 1**; zero disables it. Neon combines a softly lit, brightened core with a strength of 0.7. Glow can also be added
to a shaded material. It is independent of atom radii, mesh quality and colours.

For a selected part of the molecule, create or edit an **L** layer and choose
Neon as its material preset. Other layers retain their own materials. Ctrl+D
copies a material for adjustment; Ctrl+S in M saves material choices for future
sessions. Saved views and automatic backups preserve glow as well.

## Live view and exports

Native pixel graphics and smooth PNG / GIF / MP4 exports show the soft halo.
Braille, FineDots, Octant, Quadrant and ASCII approximate it with dim coloured
samples around the bright shape. A text cell's colour limits and the terminal's
palette still apply; `--truecolor` preserves more colour levels. Pixel output
provides the smoothest result.

Transparent PNGs retain a partially transparent halo, so they can be composited
onto another background. Silhouettes remain black when enabled. Glow does not
change molecular coordinates, geometric depth tests, selection membership or
analysis results.

## Cost

The normal path allocates no glow buffers. When enabled, a one-byte emission
mask per framebuffer pixel records visible emitting geometry. Bloom runs on a
downsampled grid bounded to 640 samples on the longest axis, using two separable
blur stages and bilinear upsampling. The scratch buffers are reused between
frames. The effect is computed only for the current viewport/export, not stored
as an image in saved states.
