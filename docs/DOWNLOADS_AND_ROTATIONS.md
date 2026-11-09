# Public structures and seamless rotation

Public structure downloads work in the normal build using Python's standard
library and HTTPS certificate verification. No optional Rust HTTP runtime is
needed.

```sh
pv --fetch 1UBQ --local
pv --fetch P69905 --local
pv --fetch AF-P69905-F1 --color plddt --local
```

Four-character IDs use RCSB PDB. UniProt accessions use AlphaFold DB's API to
resolve its current model URL; model-version numbers are not hardcoded.
If several fragments exist, specify the exact AF entry. AlphaFold downloads
start with pLDDT colours; RCSB downloads start with chain colours. An explicit
`--color` overrides this choice. pLDDT is prediction confidence, not an
experimental temperature factor or proof of accuracy.

Downloads are bounded to 64 MiB and retained as content-addressed mmCIF files
in `$XDG_CACHE_HOME/proteinview/structures` (normally
`~/.cache/proteinview/structures`). Saved visualizations refer to that persistent
snapshot. Deleting the cache breaks those references. Network errors leave
previously downloaded models intact. Launcher `--plan` does not download;
its atom count for an unfetched model is explicitly labelled as an estimate.

In **V recording**, choose **Capture: One full turn**, then an axis, frame
count and frame rate. Select **Terminal view** for the current dot/block style
or **Smooth render** for pixels. Enter renders the turn and opens the ordinary
GIF/MP4 naming window. Esc cancels. The live camera and trajectory are unchanged.

The exporter freezes the current scene, builds its meshes once and streams
frames through the existing GIF encoder. Angles are `2π i/N`, `i=0..N−1`, so
there is no duplicated end frame or pause at the seam. Timing is independent
of render throughput; GIF loops indefinitely. GIF needs no external encoder;
MP4 uses the existing optional FFmpeg integration.

# What ascii-fold contributed

[ascii-fold's engine](https://github.com/mitsenkov/ascii-fold/blob/main/src/engine.js)
uses a compact sphere-splat approximation for text rendering rather than a
depth-tested ribbon triangle mesh. Its timing cannot establish a speedup for
ProteinView's different geometry and depth handling. ProteinView already uses
packed coordinates, reusable framebuffers and cached geometry. Replacing the
current renderer would trade appearance and occlusion accuracy for speed and
requires a separate benchmark and an explicit fast-preview option.

Its exact angular sampling and shared GIF palette are useful design ideas;
the full-turn exporter implements those ideas independently with ProteinView's
existing renderer. No ascii-fold source code or new runtime package was added.

Primary service documentation:
[RCSB downloads](https://www.rcsb.org/docs/programmatic-access/file-download-services),
[AlphaFold DB API](https://alphafold.ebi.ac.uk/api-docs).
