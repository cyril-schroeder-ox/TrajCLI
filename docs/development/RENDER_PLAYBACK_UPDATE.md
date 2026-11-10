# Rendering and bidirectional playback update

Historical implementation note. For current controls and workflows, use the
[guide index](../README.md) and [keyboard reference](../KEYBOARD.md).

## Controls and solid rendering

Playback loops by default, in either direction. `R` reverses direction and starts
playing; `F` starts forward playback; `L` toggles looping. `--reverse` selects the
initial direction and `--no-loop` stops at the endpoint. Startup is still paused.
With any stride, endpoints are displayed before wrapping. Manual step/seek pauses
and clamps. The actions can be remapped in `keys.json` or with `--bind`.

Use `--render quadrant` for solid quadrants without Braille dot gaps. The camera,
shading, z-buffer and depth-based surface selection stay the same. The framebuffer
still uses 2×4 samples per cell; pairs of vertical samples map to 2×2 quadrants.
This trades vertical detail for solid coverage. It does not delete empty image
rows, which would distort geometry and cause animation jitter. Extra terminal
line spacing or font padding can still leave seams.

Ratatui's [0.30 release notes](https://ratatui.rs/highlights/v030/)
describe the same reason to use dense quadrants or octants. Octants preserve
2×4 resolution but need newer font support. This update uses established quadrant
characters and retains Ratatui 0.29 and the existing lockfile.

## Implemented optimizations

- Direct terminal-cell conversion replaces per-color strings, styled spans and
  Paragraph layout. The complete buffer still goes through Ratatui's normal diff
  and terminal backend; terminal output is not manually bypassed.
- Cached viewport cells are reused when only status/help/control text changes.
  The key covers geometry generation, camera, dimensions, representation, colors,
  interface state, ligand visibility and output palette. Cached cells are copied
  row-wise; the key uses a fixed array rather than a new allocation per draw.
- Pixel/depth arrays and terminal-cell buffers reuse capacity across frames.
  Cleared buffers prevent stale geometry after moves or empty scenes.
- Empty cartoon tiles are skipped; disjoint tile rows are copied in bulk without
  redundant per-pixel depth comparisons against an empty framebuffer.
- ANSI cube lookup uses exact integer thresholds instead of three six-element
  nearest-color searches per RGB conversion. Palette choices are unchanged.
- Continuous-PBC image history lets recorded reverse/repeat frames be reconstructed
  once instead of replaying a checkpoint block. Only per-fragment image states
  are cached, not whole trajectory frames. The 48/16 MiB budgets include a per-entry
  bookkeeping allowance. Eviction falls back to deterministic replay.
- Background interface colors are absorbed before generating and caching a mesh.

## Verification and measurements

- 193 Rust checks passed: 188 unit tests and 5 CLI integration tests. Two explicit
  component benchmarks remain ignored during the ordinary suite.
- All 29 Python reader/launcher tests passed. These include triclinic/changing
  boxes, deterministic seeking, preserved atom mapping, alignment, nearby ions,
  metrics and cache eviction. A recorded 16-frame reverse traversal performs
  16 reconstructions and matches the reference coordinates.
- A pseudoterminal integration check passed forward/reverse wrapping, direction
  switching, loop-off endpoints, CLI flags, block glyphs, configured help, renderer
  cycling and clean exit. These are synthetic trajectory checks; this update did
  not replace independent validation against the trajectory tools used to generate your data.
- Braille/ASCII buffers match the original converter for all 256 Braille patterns,
  including varied colors, depth windows, odd dimensions and nonzero offsets.
- Sparse multi-tile rendering matches a scalar rasterization reference exactly.
  Viewport tests check reuse and invalidation, including camera, frame generation,
  palette, render mode and resizing.
- Release build, formatting and production Clippy with warnings denied passed.
  The broader all-targets Clippy invocation encounters 12 pre-existing test-only
  style lints in secondary structure, PDB parsing, camera and framebuffer tests.

Release-mode synthetic conversion benchmark, Apple Silicon, 160×40 cells,
500 iterations, no trajectory decode, geometry rasterization or terminal I/O:

| Conversion | Time per frame |
|---|---:|
| Original Paragraph/span path | 633.976 µs |
| Direct terminal cells | 124.143 µs |

This is a **5.11× component speedup**, not an end-to-end playback FPS claim.
Reproduce with:

```sh
cargo test --release --locked benchmark_text_conversion -- --ignored --nocapture
```

## Further work to profile

Measure trajectory decoding, reconstruction, mesh generation, conversion and
terminal writes independently on the actual workload before larger changes.
Candidate follow-ups are a flat topology/atom store for wireframe projection,
retained per-tile scratch space, a native indexed XTC reader, and decoupling data
preparation from display pacing with a bounded prefetch queue. Continuous PBC
still needs intermediate image history; frame skipping must not skip that work.

Ratatui [0.30.1 removes a per-draw diff allocation](https://ratatui.rs/highlights/v0301/).
An upgrade is a separate change because the graphics adapter must remain
compatible. A [custom widget writes to a Buffer](https://ratatui.rs/recipes/widgets/custom/),
while [Terminal handles diffing](https://docs.rs/ratatui/latest/ratatui/struct.Terminal.html).
For cross-platform releases, keep CPU-specific compiler flags in local builds;
do not publish a binary built with `target-cpu=native` as a portable binary.
