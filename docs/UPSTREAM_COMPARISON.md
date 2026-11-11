# TrajCLI compared with upstream ProteinView

Checked on 8 November 2026 against upstream `master`, commit
[`9b9a079`](https://github.com/001TMF/ProteinView/commit/9b9a0790bc78f1d2a7c0923905049d27c67c05e2).
That is also this adaptation's upstream foundation. The comparison uses that fixed upstream snapshot. The original static-viewer
features remain; the adaptation now adds the MD reader, session workflows and
terminal styling described in the [current guide](README.md).

| Feature | TrajCLI |
|---|---|
| Molecular representations | NewCartoon ribbons, Cartoon helix cylinders, Tube, backbone, wireframe and Gaussian surfaces; independent atom/sidechain layers |
| DNA/RNA and base-type colours | Retained; use a selection containing `nucleic`; structure colouring shows base types |
| AlphaFold/pLDDT | Retained for scores stored in PDB/mmCIF B factors; `--color plddt` or `c`; heuristic detection in the interactive native view |
| Static interfaces, pockets and interaction lines | Retained; `f` / `I`; now uses a supplied periodic cell |
| Trajectory interfaces/interactions | Added for a paused current frame; cell-aware background analysis; refreshed explicitly after frame/selection changes |
| Terminal rendering | Braille startup; FineDots, ASCII, Quadrant and Octant; automatically detected Kitty/Sixel/iTerm2 pixels |
| High-resolution headless PNG | Retained `--snapshot`, dimensions and exact residue colours; added live current-view PNG capture (`H`) and transparency/contrast controls |
| Public structure downloads | RCSB PDB and AlphaFold DB in the normal build through Python HTTPS; automatic chain / pLDDT colours |
| Colours and materials | Shared RGB / HSV / named-colour picker, Matplotlib maps, adjustable radii, silhouette outlines, flat shading and selective neon glow |
| Reusable sessions | Compressed complete views, apply-settings mode, material libraries and optional rolling backups |
| Discoverability | Searchable task guide, shared menu navigation, English / Swiss German keyboard profiles |
| Seamless movies | One-full-turn GIF/MP4 export with no duplicate endpoint and preserved camera |
| Persistent agent panel | Retained `--panel-server`, bounded JSON protocol and atomic PNG updates |
| MD trajectories/PBC, species selections, playback and recording | Added by this adaptation |

Both versions are viewers, not AlphaFold prediction software. Neither the inherited
pLDDT viewer nor the new trajectory reader provides PAE/ipTM inference. TPR/XTC do
not supply AlphaFold confidence scores unless those are explicitly present in the
chosen structure/topology metadata. Interaction classifications remain geometric
heuristics rather than validated hydrogen-bond chemistry.

Static viewing remains a Rust binary. MD and advanced runtime selection use the
optional MDAnalysis environment; MP4 needs optional FFmpeg; native GIF and PNG
export do not. macOS Terminal lacks the pixel protocols needed for actual FullHD
terminal images, so its text fallback remains subject to the installed font.
