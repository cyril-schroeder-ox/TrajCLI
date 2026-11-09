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
