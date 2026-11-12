> TrajCLI was formerly ProteinView-light. The historical names, versions and measurements below are retained as recorded. Current commands and installation instructions use `trajcli`.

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

## Version 0.8.22

Startup overlaps the initial validated frame with Rust model construction and
defers cold reduced-cache construction until after that frame is available.
An independent background timestep avoids races with playback. Completed caches
are adopted between requests after validating unchanged sources and dependency
coverage. Warm caches retain the previous fast path. Backbone views defer unused
secondary structure, including headless snapshots; visible cartoon/structure
overlays still trigger it before rendering.

Compact positional atom records remove repeated JSON field names while retaining
every metadata value. Compiled connected components and sorted CSR breadth-first
traversal replace Python fragment bookkeeping and per-fragment graph setup.
Parents, fragment membership and reconstructed float32 coordinates are checked
exactly against the scalar implementation. The full initial make_whole check and
its tolerance are unchanged. No rendering quality or trajectory work is dropped.

Reproduce the synthetic million-atom bonded/PBC benchmark next to its fixtures:

```sh
python scripts/benchmark_million.py --fixtures /allocated/path/pv-million --generate
git show v0.8.21:src/trajectory_reader.py > /tmp/pv-reader-0821.py
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 python scripts/benchmark_million.py \
  --fixtures /allocated/path/pv-million --baseline-reader /tmp/pv-reader-0821.py \
  --rounds 3 --output /tmp/pv-million.json
```

This creates 1,000,002 atoms in 1,667 short bonded fragments, four saved frames,
and periodic boundary crossings. Separate interleaved processes report startup
wall/CPU time, peak RSS and forward/reverse/strided coordinate hashes. It does
not measure a production million-atom simulation, terminal transport or displayed
FPS. Use allocated compute resources on HPC; leave generated inputs remote.

The background cache uses the existing precision-6 XTC encoding. Raw streaming
before adoption can differ from cached coordinates by its quantisation and
float32 unit-conversion rounding; origin, fit reference and PBC history are
retained exactly. Warm cached coordinates remain bitwise identical to 0.8.21.
Cold startup temporarily retains a second input timestep and uses full-input
decoding until the reduced cache is complete. Coordinate export likewise owns
an independent topology/decoder and streams one frame at a time; its memory
cost scales with topology size, not trajectory length.

An Euler-tour prefix-sum unwrapping experiment was rejected: its modest frame
gain needed a costly traversal setup and substantially more temporary memory,
and changed arithmetic order. Narrow pointer arrays were slower on the measured
host. Neither experiment is used in the release.

Final paired measurements (three rounds, Tokyo allocated CPUs; 0.8.21 baseline):

| Workload | 0.8.21 | 0.8.22 |
|---|---:|---:|
| Synthetic 1,000,002-atom bonded reader startup | 32.67 s | 11.47 s |
| Reader peak memory, median | 1.83 GiB | 1.21 GiB |
| Million-atom topology JSON | 169,999,619 bytes | 64,999,409 bytes |
| Real 80,280-atom cold first PTY view | 12.32 s | 4.45 s |
| Real warm first PTY view | 5.46 s | 3.24 s |

The actual final Linux executable displayed all million bonded atoms in a
120x36 PTY in 16.78 s and passed last-frame/return seeks. The
previous executable rejected its million-atom topology response at the unchanged
128 MiB guard. Cold cache publication completed at 6.40 s,
after the first view was available. All million-atom metadata values and sampled
forward/reverse/strided coordinates matched exactly. On real data, cache
adoption differed from original streaming by at most
0.00001526 A, below the bound derived from source float32
spacing and the existing cache quantisation; warm cached output remained exact.

There is no claimed new rasterisation speedup in this release. The legacy
dictionary-returning metadata diagnostic costs about 20.2 ms versus 17.9 ms;
production keeps compact rows and avoids that expansion. Normal real-data frame
latencies changed little. Raw per-run timings, CPU and traced allocations are in
[benchmarks-0.8.22.json](benchmarks-0.8.22.json). Million-atom trajectories and
raster workloads are synthetic, and these results exclude physical terminal
painting/SSH. Rust allocation counts and cache-adoption latency were not
separately instrumented.


## Native PBC accumulation (0.8.23)

Release installers bundle `libproteinview_native.so` (Linux) or
`libproteinview_native.dylib` (macOS) beside the executable. `cargo build --release`
builds both. Packaging refuses a missing library; installer checksums cover both.
The viewer supplies its exact adjacent library path to the Python reader, with no
Python ABI extension or new runtime dependency. `--trajectory-info` reports
`pbc_kernel: rust` only after the native kernel has actually run. Release and
post-deployment checks require that result on bonded periodic fixtures.

The kernel replaces NumPy pointer-doubling gathers/additions and the final
float32 coordinate cast. MDAnalysis decoding and minimum-image calculation,
fragment/root/ancestor order, addition order, float64 centres, finite-coordinate
checks, make_whole validation and no-jump history stay unchanged. Inputs and
outputs are compared bit-for-bit; no tolerances are relaxed. Scratch is bounded
by three float64 values per forest atom (24 MB at one million atoms), released
on return. ctypes shares existing array buffers and adds no coordinate IPC.
Each forest retains its pointer targets and owns its mutable arrays; independent
background readers do not share them.

Standalone Python diagnostics can explicitly set `PROTEINVIEW_NATIVE_PBC` to the
built library. `PROTEINVIEW_DISABLE_NATIVE=1` selects the NumPy oracle. That
compatibility path also handles a separately copied bare executable, unsupported
library loading, allocation failure before writes, or forests above ten million
atoms. Complete supported release installations are checked for native use;
that fallback is not accepted as a passing deployment.

Run `scripts/benchmark_native.py --library /path/to/libproteinview_native.so
--output /path/to/result.json` beside the source on allocated CPUs. It measures
complete bonded PBC reconstruction on deterministic 8k/80k/million-atom triclinic
inputs, alternating NumPy/Rust, with exact all-atom and centre checks. It excludes
decoding, topology setup and rendering. Full reader measurements use
`scripts/benchmark_million.py` and `scripts/benchmark_reader.py` against v0.8.22.

## First usable terminal frame (0.8.23)

Silent SSH/text terminals previously delayed the complete first paint by the
one-second graphics reply budget, even for native PDB input. Detection now runs
on the sole input thread while the viewer paints and accepts controls. The same
protocols, reply budget and native image quality are retained; a requested pixel
view starts as text and switches when capabilities arrive. Cancellation joins
the input thread promptly. This removes fixed latency rather than speeding up
trajectory decoding; first-frame validation still completes before molecular
coordinates appear. No added dependency or persistent cache is required.

Reproduce on an allocated HPC CPU node, beside the input files:

```sh
python scripts/benchmark_startup.py --baseline /path/to/v0.8.22/proteinview \
  --binary /path/to/v0.8.23/proteinview --topology examples/1UBQ.pdb \
  --rounds 7 --output startup-static.json
# Add --trajectory PATH for real trajectories, or --mode kitty-replies for
# emulated responding graphics terminals. A PTY does not verify native Kitty.
```

The benchmark measures complete first paint (including the chosen geometry),
then opens settings to confirm the screen accepts input. It alternates binaries,
isolates preferences and records CPU, wait4 maximum RSS, hashes and all samples.
The wait4 maximum can include descendants/pre-exec memory; concurrent viewer/worker
memory is measured separately by sampling the owned process tree.
These PTY timings exclude local terminal font switching and macOS Automation.
In particular, **40 ms is a server-side first-paint measurement inside an existing
CPU allocation, not the complete experience of launching from a Mac terminal**.
The optional font companion samples tabs every 0.5 s and requires an advancing
one-second viewer clock before acquiring a tab. Polling, Terminal API calls,
font switching, SSH setup and scheduler queues can add latency. Do not interpret
these results as measurements of those stages.

The first process launch is separate from subsequent launches. OS/shared-storage
page caches are not flushed; these are not claims of storage-cold boot times.

### Validated 0.8.22 → 0.8.23 measurements

Interleaved paired runs on allocated Tokyo CPUs, two render threads, 120×36
Braille. Startup means the complete first molecular frame, followed by a settings
interaction. Trajectory comparisons disable the reduced-coordinate cache; OS
page caches are not flushed. Small cases use seven measured pairs; real/million
startup cases use three, with first process launches recorded separately.

| Workload | 0.8.22 | 0.8.23 |
| --- | ---: | ---: |
| Small PDB, normal `pv` launcher, existing allocation | 1.042 s | 0.040 s |
| Small PDB, direct executable, silent terminal | 1.015 s | 0.013 s |
| Real 80,280 atoms / 7,751 selected, first view | 3.490 s | 2.753 s |
| Synthetic million atoms, all selected, Backbone first view | 26.850 s | 22.947 s |
| Million-atom reader, median mixed seek/frame request | 1,230 ms | 653 ms |
| Real reader, forward request median | 6.52 ms | 5.40 ms |
| Complete synthetic triclinic bonded reconstruction, million atoms | 1,913 ms | 1,107 ms |

The small-launcher test includes Python planning and exec; it excludes Slurm
queue wait and actual SSH/network paint. Million-atom data comprise four
synthetic frames and 1,667 bonded fragments, not a production million-atom MD run.
The last row includes the minimum-image calculation and coordinate/centre output;
it is not terminal FPS. All coordinate and centre comparisons are exact.

Shared-cluster absolute times vary substantially across allocations. Core/reader
benchmarks ran on `cpu-1`; launcher and million startup completed on `cpu-3`.
Each comparison keeps both versions on the same allocation. Real startup CPU
was 2.37 → 2.52 s in this run: the wall-time improvement does not imply less CPU
for every workload. Million startup CPU was 26.55 → 23.47 s; reader setup memory
was essentially unchanged, about 1.22 GiB for that synthetic system.

Sampled simultaneous viewer-plus-worker RSS was 9.4 MiB for small default
NewCartoon, 181 MiB for the real default NewCartoon case, and 1.89 GiB for the
all-selected million-atom Backbone case. These sum 50 ms RSS samples, may count
shared pages twice and can miss brief peaks; they exclude the harness/page cache.
Complex surfaces, large pixel exports and more concurrent processes need more
memory. The additional native library is about 290 KiB on Linux / 279 KiB on Mac;
its scratch is 24 MB per million-atom call, released on return. No new package or
GPU is required. Full samples, CPU times, memory definitions and hashes:
[benchmarks-0.8.23.json](benchmarks-0.8.23.json).

## Current-frame potential reuse (0.8.24)

Potential field construction and exact sample values are shared across colour
changes, representation layers and captured exports of the same immutable frame.
Every coordinate/topology/loaded-membership invalidation replaces the cache. It
keeps one current field, not a trajectory-sized history. Export workers retain
only their captured frame until completion. The numerical method, charges,
opening criterion, dielectric and normalisation are unchanged. Samples use exact
float64 coordinate bit patterns and store the original float64 result before
mapping to RGB. Each of sixteen shards admits at most 16,384 samples (262,144
sites total, about 16 MiB including table capacity). After a shard fills, missing
sites are calculated normally. No quality or work is dropped.

The optional mouse picker builds a screen index only on mouse activity; its
camera/frame stamp must match a completed viewport paint. Retained cells are
bounded by the viewport (at most one million), with a transient loaded-atom
visibility mask. Normal viewing keeps hover reporting off and allocates no
picking index. Selecting Hover enables a rate-limited stream (20 updates/s);
frame/camera changes invalidate the index.

Reproduce complete potential re-entry painting with the actual release binaries:

```sh
python scripts/benchmark_colour_cycles.py --baseline /path/to/0.8.23/proteinview \
  --binary /path/to/0.8.24/proteinview --topology /remote/input.tpr \
  --trajectory /remote/input.xtc --output colour-cycles.json
PV_BENCH_ATOMS=1000000 cargo test --release --locked potential_benchmark -- --ignored --nocapture
PV_BENCH_ATOMS=1000000 cargo test --release --locked picking_index_benchmark -- --ignored --nocapture
```

The field test uses synthetic alternating charges and reports 2,000 repeated
queries by default, not a million-query or production-million-atom trajectory.
`PV_BENCH_QUERIES` changes that query count. The picking benchmark measures a
synthetic million-atom screen index. Surface pixels without a direct atom anchor
fall back to the nearest visible source atom in world space and memoise that
cell; a first such query scans the loaded atoms, later queries reuse the cell.
Very small/empty charge fields bypass memoisation to avoid slower lookups and
unnecessary cache allocation.

Static mmCIF selections use a bundled two-pass streaming reader: one row of
text at a time followed by compact coordinate/identity arrays. Default group
memberships use 32-bit indices; selected counts reuse one boolean membership
mask instead of repeating full index intersections for every group.

On Linux, expensive structure loads, cartoon mesh construction and image/video
exports check available host memory and enclosing cgroup limits, with 10% headroom
(minimum 64 MiB). A refusal explains how to request a larger allocation (for example
`pv --mem 2G`); it does not lower the requested quality. An existing Slurm
allocation cannot grow when a larger structure is opened through Ctrl+O.
Checks are conservative estimates, not reservations, and cannot guarantee
against another process consuming memory after the check. Systems without
readable Linux memory accounting retain existing allocation behaviour.

## Recovering from a memory refusal

Linux preflights compare estimated additional memory with host and enclosing
Slurm cgroup availability, retaining 10% headroom (minimum 64 MiB). These checks prevent
known oversized operations; they cannot reserve memory or guarantee against all
OOM kills, particularly when other processes grow concurrently.

The right-hand recovery menu defaults to Continue. Up/Down chooses a row;
Left/Right adjusts the requested GiB. When started by `trajcli` from a login shell (including `--local`),
Save session and restart writes the complete saved view before releasing this
allocation. The login-side launcher then requests a new allocation with the
same CPU, partition and time settings and restores the saved view. Retry the
refused operation afterwards. Scheduling may take time; other viewer sessions
are unaffected. A save failure leaves the current session open. If allocation
or startup fails, the recovery file and a quoted retry command are retained.
Successful completion cleans the private handoff directory.

Inside an existing allocation, on a machine without Slurm, or with a directly invoked binary,
the menu saves a recovery view and displays a command for a fresh login shell.
It keeps the current viewer open and never requests a nested allocation. Recovery
files are separate from the rolling autosave and do not change its preference.
The recovery menu releases mouse capture, so its text can be selected normally;
closing the menu restores the previous mouse-capture setting. After saving, `c`
requests clipboard copy through the terminal's OSC 52 protocol. Some terminals
block this over SSH; mouse selection remains available and copy is never automatic.
For login-side `--local`, the first viewer stays local until the user confirms
Save session and request more memory; only then is a Slurm allocation requested.

A session must have a loaded source to save; initial CLI load failures report
the estimate and a larger-memory retry suggestion.

Standard protein groups now reuse one packed classification of atom names.
An interleaved synthetic 1,000,002-atom test reduced group construction median
CPU time from 2.95 to 2.40 seconds, with every group expression and original
index array checked for exact equivalence. This measures group construction,
not full trajectory startup, and adds no dependency.

The [0.8.24 measurement record](benchmarks-0.8.24.json) separates repeat-query
gains from full startup, records the million-atom overhead of the expanded
group catalogue, and states the unmeasured font/SSH/real-Kitty limits.
The reader comparison uses `--allow-added-groups` only for this intentional
catalogue expansion: all retained group entries and their order must match,
and every current group is reselected to verify its exact original indices.
Atom metadata, coordinates, frame metrics and PNG comparisons remain exact.


## Version 0.9.6: interaction and paused views

Terminal input wakes the UI rather than waiting for a polling sleep. Input has a
256-event backpressure bound and at most 4 ms per UI turn; typed characters,
shortcuts, clicks, drag steps and wheel amounts retain their order. Consecutive
hover positions can supersede earlier hover positions, and the final position is
retained. A click, key or resize flushes pending hover first. Immediate shutdown
can cancel a producer waiting on a full queue.

Paused interaction sends at most 60 frames/s, including rapid mouse input. A
fresh input after idle can draw immediately. Unchanged static and trajectory
views wait without drawing; playback and recording retain their existing timing.
Reader completion and input both wake the UI, including readers transferred from
background loading threads.

Short reads can split an arrow or SGR mouse sequence after Escape. A bounded
20 ms assembly window repairs these sequences instead of dispatching their tails
as shortcuts. Standalone Escape and unrelated text remain ordered. Explicit key
release events do not repeat press actions; repeat events still apply.

On Linux, crossterm uses its level-triggered polling backend. Its default epoll
backend could leave input unread after a 1 KiB parser batch, stalling the actions
following a large burst. The actual-binary regression supplies 1,024 mixed arrow
actions followed by a screenshot command and an exact filename; none may vanish.

Pixel views reuse their framebuffer and cache encoded terminal cells with the
same scene invalidation used for text, plus protocol, font metrics and image
scale. Coordinates, frame/membership, camera, colours, materials, representation,
quality, nucleotide style, periodic images and axes invalidate the relevant
cache. Recording can capture a previously cached view. This does not change
molecular geometry, scientific colours or image quality.

Developer diagnostics (off by default):

```bash
TRAJCLI_TRACE=/absolute/path/interaction.jsonl trajcli topology.tpr --trajectory production.xtc
python scripts/benchmark_interaction.py --baseline /path/before --binary /path/after --topology examples/4HHB.pdb --rounds 3 --output interaction.json
python scripts/benchmark_graphics.py --binary /path/after --topology examples/4HHB.pdb --output graphics.json
python scripts/check_interaction.py --binary /path/after
```

The buffered trace records receipt/queue delay, dispatch, coordinate updates,
secondary structure, mesh preparation and terminal draw completion. Pixel-view
subtimings separate rasterization, image encoding and cached-cell copying.
Navigation directions and camera state are recorded; typed text and molecular
coordinates are omitted. These are application and PTY measurements, not physical
keyboard-repeat or terminal-display paint measurements. SSH transport must be
measured separately. No operating-system cache flush is implied by a first run.


The Linux idle wait uses native readiness polling before draining parsed events;
this avoids spinning through sub-millisecond timeout remainders. A first-paint
regression check also ensures a silent terminal does not wait for the graphics
probe timeout before showing its text view.

An optional [local drawing trial](../experiments/local_render/README.md) keeps the
trajectory reader in an owned Slurm allocation and runs the unchanged renderer on
the client. It compresses the existing byte stream without changing coordinates
or atom order. This is experimental; remote-only paths currently prevent saved
views/backups and need more work for interactive file operations.
