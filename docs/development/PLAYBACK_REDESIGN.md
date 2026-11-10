# Playback performance and a larger redesign

Historical implementation note. For current controls and workflows, use the
[guide index](../README.md) and [keyboard reference](../KEYBOARD.md).

## Measured bottlenecks

Playback cost depends on decoding, periodic reconstruction, mesh generation,
rasterization and terminal transport. Component measurements are useful for
profiling, but they do not establish an end-to-end terminal refresh rate.

Ratatui already [diffs terminal cells](https://ratatui.rs/concepts/rendering/under-the-hood/).
Unchanged labels are not retransmitted. Fixed-width counters also keep the labels
from moving when the frame number grows. Brief worker-loading transitions are
suppressed. Completed frame writes do not measure the Mac's
actual screen refresh or paint rate.

## Implemented changes

- `--speed 0..10`: bounded playback control; 0 stops, 10 is fastest available.
  `1`/`2` adjust by one step; legacy `--fps` maps to the nearest level.
- Reader-ready waits replace fixed sleeps that could delay an already-decoded
  frame. Pacing accounts for the complete iteration, including preparation.
- `--stride N` selects every Nth frame; `S` sets N exactly; `3`/`4` halve/double it.
  The footer exposes these controls. Step/seek, both playback directions and
  endpoint wrapping keep their existing semantics.
- Text cartoons select spline/tube detail according to camera zoom and text-cell
  resolution. Zooming increases detail. `--detail full` restores the original
  mesh density; FullHD and snapshot exports retain full detail.
- `--render octant` uses solid 2×4 subcells. The `m` cycle includes it after FineDots,
  followed by Quadrant (2×2), shaded text and ASCII. Octants require a font
  supporting those newer characters; the bundled Geometry font includes them.
- **ProteinView Geometry** is built entirely from geometry: circles for Braille,
  rectangles for octants, an original 5×7 text grid and rectangular UI borders.
  No source font is loaded. All advances are equal and all 256 Braille and octant
  patterns are covered. The font specimen shows uniform spacing, but the final
  appearance must be checked after selecting it in the user's Terminal profile.

## Why stride is not a free decoding speedup

Frame stride traverses simulation time faster, but does not necessarily make
each displayed frame cheaper on a first pass.
Continuous no-jump reconstruction needs intervening image history. A normal
wrapped XTC alone cannot recover that history from an arbitrary isolated frame.
[MDAnalysis documents this sequential requirement](https://docs.mdanalysis.org/stable/documentation_pages/transformations/nojump.html).
The existing bounded image history accelerates revisiting recorded frames.

## How I would restructure the project

1. **Separate topology from coordinates.** Parse names, bonds and chain/residue
   mappings once. Keep coordinates in packed arrays and precompute atom/bond
   render indices. Update positions rather than walking strings and nested objects.
2. **Make playback preparation reusable.** Build a compact per-fragment no-jump
   image index in one sequential pass, keyed to exact input identities and
   reconstruction settings. Persist it under a bounded cache budget. This makes
   subsequent stride/reverse requests independent of replay length without
   changing the scientific coordinate convention.
3. **Use a native indexed trajectory reader.** Read selected display frames into
   reusable buffers beside the data. Preserve [XTC units and precision](https://manual.gromacs.org/current/reference-manual/file-formats.html#xtc),
   topology order, triclinic/variable boxes, and measurement validation. Python can
   remain an import/validation layer while the continuous playback loop is native.
4. **Retain mesh connectivity.** Cache spline sample locations, cross-section
   connectivity and per-residue colors. Update vertices; rebuild connectivity only
   when topology, secondary-structure classification or requested detail changes.
   Retain tile bins/scratch storage where measurements justify it.
5. **Use a bounded producer/consumer pipeline.** Decode/reconstruct ahead into a
   small queue while rendering. Generation IDs invalidate prefetched frames after
   seeks, direction/alignment changes or new selections. Separate UI refresh,
   simulation-frame selection and output pacing; avoid silent frame dropping.
6. **Keep terminal output cheap and measurable.** Retain complete cell buffers,
   send diffs, batch output, and report actual bytes/writes. A custom font fixes
   glyph geometry; it does not accelerate macOS Terminal painting. A graphics-capable
   terminal is a separate presentation option when pixel output is desired.

The next priorities are the persistent image index and native/flat coordinate
pipeline: reading is now comparable to rasterization, and dominates at large
stride. These are proposed follow-up architecture changes, not claimed completed
work or promised speedups.

## Reproducibility

The explicit `benchmark_real_pipeline` test reads `PV_BENCH_TOPOLOGY`,
`PV_BENCH_XTC`, `PV_BENCH_PYTHON` and optionally `PV_BENCH_OUTPUT`.
It never exports trajectory coordinates. `PV_BENCH_DETAIL=full` profiles the
original mesh; the new default profiles text detail. Run under a compute allocation:

```sh
cargo test --release --locked benchmark_real_pipeline -- --ignored --nocapture
```

Generate the font locally with `python scripts/build_cell_font.py` (FontTools).
Install its TTF via Font Book and select ProteinView Geometry in Terminal's
profile text/font settings. The font is drawn on the Mac, not on the remote host.
