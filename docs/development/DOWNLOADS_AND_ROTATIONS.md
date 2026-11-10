# Public structures and seamless rotation

Historical implementation note. For current workflows, use these task guides:

- [Download from AlphaFold DB / RCSB PDB](../DOWNLOADS.md)
- [Make a seamless rotation GIF / MP4](../ROTATIONS.md)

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
