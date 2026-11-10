# Performance and memory

The changes apply to arbitrary compatible simulations and selections. There are
no campaign, atom-range, chain-name or two-protein shortcuts in the algorithms.

## Design and implemented changes

The useful architecture is a streaming pipeline with bounded memory: load topology
once, retain a stable mapping, decode only a dependency-complete selection cache,
reconstruct periodic molecules in batches, transfer contiguous numeric arrays, and
redraw only changed geometry. Local reader/renderer overlap avoids blocking input.
The terminal receives characters and colours; simulation files remain remote.

Implemented:

1. **Sparse secondary structure:** a 3D donor grid and sparse bridge graph replace
   quadratic residue matrices/scans. The original dense algorithm remains a
   test-only equivalence oracle. Assignments are recomputed when cartoon/structure
   colouring requires them; backbone/chain-colour views avoid that work.
2. **Packed coordinates and reused buffers:** little-endian float32 triples replace
   coordinate JSON. A two-buffer pool, reusable read storage and reused ribbon
   triangle capacity avoid recurring large allocations. Metrics are evaluated
   before the display-only float32 conversion.
3. **Batched molecule reconstruction:** one NumPy bond forest handles all required
   fragments, replacing per-molecule frame loops. Continuous PBC still processes
   every intervening frame. Recent image states have a 48 MiB budget and
   checkpoints a 16 MiB budget; seeks replay history if a state was evicted.
4. **Selection-dependent caches:** include all atoms needed by rendering, bonded
   reconstruction, fitting, measurements and optional ions; omit unrelated water,
   lipids and solutes. Original atom indices/topologies/files remain intact.
5. **Bounded pair calculations:** temporary blocks are limited; contact distances
   also provide the minimum when contacts exist. Sparse searches precede an exact
   blocked fallback for widely separated groups. Ions use nearest periodic
   reference images and the same global alignment as the proteins.
6. **Render scheduling:** unchanged paused views do not rasterize or write terminal
   output. All primitive renderers reuse cached camera trigonometry. Large
   structures retain the existing reduced mesh detail/backbone default.

A full native Rust XTC/TPR decoder plus a flat topology store could remove more
Python/topology overhead. That would require a new parser/dependency review and
format/mapping validation. The changes here focus on proven hot-path improvements
while retaining the tested decoding and scientific handling. Terminal bandwidth,
mesh generation and shared-storage speed still limit some workloads; a requested
240 fps is not a guarantee of that displayed rate.

## Local component measurements

Apple Silicon host, release Rust; synthetic test inputs, no scientific coordinates
exported. Timings measure components rather than end-to-end playback.

| Secondary-structure residues | Dense original | Sparse update | Speedup |
|---|---:|---:|---:|
| 608 | 1.85 ms | 1.22 ms | 1.51x |
| 2,432 | 25.45 ms | 5.27 ms | 4.83x |
| 9,728 | 442.08 ms | 17.36 ms | 25.47x |

Assignments matched the original algorithm. Independent bridge-pattern tests also
cover all four sheet-bridge expressions.

| Batched PBC atoms / fragments | Per-fragment loop | Batch | Speedup |
|---|---:|---:|---:|
| 8,192 / 128 | 1.75 ms | 0.66 ms | 2.66x |
| 65,536 / 1,024 | 13.63 ms | 4.92 ms | 2.77x |

Reconstructed coordinates matched within 1e-5 A. For 100,000 synthetic atom
coordinates, JSON used 6,089,930 bytes versus 1,200,000 packed bytes (5.07x fewer).
Encoding alone took 70.67 ms versus 0.064 ms; this excludes pipe reads, rendering,
trajectory decoding, and terminal transport.

Reproduce with the two benchmark commands in the repository's `TRAJECTORY.md`.
Scalar benchmark output is saved in [general-core-performance.json](benchmarks-local.json).

## Optional glow

[Neon glow](GLOW.md) adds one emission byte per framebuffer pixel when enabled.
Its blur grid is bounded to 640 samples on the longest axis; scratch is reused.
The geometry depth buffer stays separate. Default materials have zero glow and
allocate no glow mask or blur buffers. These are implementation bounds, not a
claim of a measured end-to-end speedup.

## Version 0.8.21

Large meshes now project and shade triangles in parallel using the existing
bounded Rayon pool. Indexed writes into one reused buffer and stable compaction
preserve batch order, depth ties and transparency accumulation order. Small
meshes and single-worker runs retain serial projection. Smooth surfaces skip the
unused face shade while retaining all three vertex shades. No mesh, pixel or
quality setting changes.

The Python reader fetches topology attributes in bulk while preserving selected
atom order, duplicates, original indices and optional-field fallbacks. Full-frame
finite-coordinate validation reads the timestep directly instead of first
copying the entire AtomGroup coordinate array. PBC reconstruction, fitting,
contacts, selections and the wire protocol are unchanged. No dependencies or
persistent caches were added.

Reproducible component/scaling benchmarks are opt-in:

```sh
PV_BENCH_COPIES=2,16,160 PV_BENCH_THREADS=1,2,4 PV_BENCH_SAMPLES=13 \
PV_BENCH_OUTPUT=/tmp/pv-scaling.json \
cargo test --release --locked benchmark_synthetic_scaling -- --ignored --nocapture

RAYON_NUM_THREADS=2 cargo test --release --locked benchmark_surface_components -- --ignored --nocapture

git show 878928591232648307ce5d12ada410187ab975ff:src/trajectory_reader.py > /tmp/pv-reader-before.py
python scripts/benchmark_reader.py --baseline-reader /tmp/pv-reader-before.py \
  --topology /remote/input.tpr --trajectory /remote/input.xtc \
  --frames 40 --output /tmp/pv-reader-comparison.json
```

Scaling uses replicated public ubiquitin molecules, fixed cameras and mesh
quality, one/two/four workers, three rounds and warmup frames. It checks identical
RGB rasters and ANSI byte counts across worker counts. It measures rasterization and
text/ANSI encoding, excluding trajectory decoding, SSH transport and terminal
painting. The reader comparison checks exact metadata, coordinates and frame
metrics on forward, reverse and strided seeks; it reports wall/CPU latency and
traced temporary allocations separately. Run it next to trajectories, never by
copying simulation inputs to a client.

To compare scaling against 0.8.20, copy only the test-only
`src/performance_benchmark.rs` harness and its `#[cfg(test)]` module registration
into an archive of commit `8789285`, then run the same command there. Keep the
same compiler, thread budget, fixture, cameras and quality. Let Cargo select the
current test executable; selecting the first matching file in a shared build
directory can pick an older build.

Release measurements and resource trade-offs are recorded in
[benchmarks-0.8.21.json](benchmarks-0.8.21.json). On the tested Tokyo allocation,
large synthetic cartoon rasterisation improved by 1.3–1.6x with two workers.
Real-data topology metadata construction fell from 84.2 to 16.5 ms; full-input
reader frame latency fell from about 4.8 to 4.0 ms. These component timings are
not displayed playback FPS. Full-input streaming differs from the default
reduced-coordinate cache, whose warm startup/frame timings changed little.
Bulk metadata uses extra short-lived attribute arrays (about 3 MiB for 38,528
selected atoms); copy-free full-frame validation reduces transient allocations.
The Linux release retains the previous glibc 2.35 target.

In three paired 40-frame runs on the real 80,280-atom trajectory (7,751 rendered
atoms), the median of the per-run mean CPU-pipeline latencies fell from 8.47 to
7.91 ms for NewCartoon at stride 1, and from 30.38 to 29.02 ms at stride 10.
Every intervening PBC state was still processed. Backbone was essentially
unchanged (3.51 to 3.46 ms). These exclude actual terminal/SSH I/O; the JSON
retains each stage and run rather than presenting these as displayed frame rates.

Profile records named `Cartoon` refer to Rust's `VizMode::Cartoon` (the CLI
`newcartoon` style); CLI `cartoon` remains the distinct helix-cylinder style.
