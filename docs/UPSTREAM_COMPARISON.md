# Comparison with ProteinView

Checked on 8 November 2026 against upstream `master`, commit
[`9b9a079`](https://github.com/001TMF/ProteinView/commit/9b9a0790bc78f1d2a7c0923905049d27c67c05e2).
That is also this adaptation's upstream foundation. The original static-viewer
features remain in the source; this project adds an MD reader and terminal controls.

| Feature | ProteinView-light |
|---|---|
| Cartoon, backbone, wireframe | Retained; `v` cycles, or `--mode cartoon/backbone/wireframe` |
| DNA/RNA and base-type colours | Retained; use a selection containing `nucleic`; structure colouring shows base types |
| AlphaFold/pLDDT | Retained for scores stored in PDB/mmCIF B factors; `--color plddt` or `c`; heuristic detection in the interactive native view |
| Static interfaces, pockets and interaction lines | Retained; `f` / `I`; now uses a supplied periodic cell |
| Trajectory interfaces/interactions | Added for a paused current frame; cell-aware background analysis; refreshed explicitly after frame/selection changes |
| Braille, shaded text, Kitty/Sixel FullHD | Retained; also ASCII, solid blocks and octants |
| High-resolution headless PNG | Retained `--snapshot`, dimensions and exact residue colours; added live current-view PNG capture (`H`) and transparency/contrast controls |
| RCSB fetch | Source retains the optional `fetch` feature; the default build does not enable it |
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
