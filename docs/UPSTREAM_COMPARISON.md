# TrajCLI compared with upstream ProteinView

Checked on 8 November 2026 against upstream `master`, commit
[`9b9a079`](https://github.com/001TMF/ProteinView/commit/9b9a0790bc78f1d2a7c0923905049d27c67c05e2).
TrajCLI is based on that fixed upstream snapshot and includes an MD reader,
session workflows and terminal styling. See the [current guide](README.md)
for usage.

| Feature | TrajCLI |
|---|---|
| Molecular representations | NewCartoon ribbons, Cartoon helix cylinders, Tube, backbone, wireframe and Gaussian surfaces; independent atom/sidechain layers |
| DNA/RNA and base-type colours | Use a selection containing `nucleic`; structure colouring shows base types |
| AlphaFold/pLDDT | Scores stored in PDB/mmCIF B factors; `--color plddt` or `c`; heuristic detection in the interactive native view |
| Static interfaces, pockets and interaction lines | `f` / `I`; uses a supplied periodic cell |
| Trajectory interfaces/interactions | Paused current-frame analysis; cell-aware background analysis; refreshed explicitly after frame/selection changes |
| Terminal rendering | Braille startup; FineDots, ASCII, Quadrant and Octant; automatically detected Kitty/Sixel/iTerm2 pixels |
| High-resolution headless PNG | `--snapshot`, dimensions and residue colours; live current-view PNG capture (`H`) and transparency/contrast controls |
| Public structure downloads | RCSB PDB and AlphaFold DB in the normal build through Python HTTPS; automatic chain / pLDDT colours |
| Colours and materials | Shared RGB / HSV / named-colour picker, Matplotlib maps, adjustable radii, silhouette outlines, flat shading and selective neon glow |
| Reusable sessions | Compressed complete views, apply-settings mode, material libraries and optional rolling backups |
| Discoverability | Searchable task guide, shared menu navigation, English / Swiss German keyboard profiles |
| Seamless movies | One-full-turn GIF/MP4 export with no duplicate endpoint and preserved camera |
| Persistent agent panel | `--panel-server`, bounded JSON protocol and atomic PNG updates |
| MD trajectories/PBC, species selections, playback and recording | Trajectory reader, PBC reconstruction, atom groups, playback and recording |

Both versions are viewers, not AlphaFold prediction software. Neither provides PAE/ipTM inference. TPR/XTC do
not supply AlphaFold confidence scores unless those are explicitly present in the
chosen structure/topology metadata. Interaction classifications remain geometric
heuristics rather than validated hydrogen-bond chemistry.

Static viewing uses the Rust binary. MD and advanced runtime selection use the
optional MDAnalysis environment; MP4 needs optional FFmpeg; native GIF and PNG
export do not. macOS Terminal lacks the pixel protocols needed for native pixel
terminal images, so text appearance depends on the installed font.
