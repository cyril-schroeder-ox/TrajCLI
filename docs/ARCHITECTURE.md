# Architecture and invariants

The main loop coordinates input, frame delivery and drawing. Feature-specific
state lives in modules so loading, rendering and menu code have distinct owners:

- `trajectory_reader.py`: original topology identities, selected-coordinate
  caches, bonded-fragment reconstruction, no-jump history, global alignment,
  periodic queries and contact metrics. Selection expressions are parsed as
  data by MDAnalysis; they are never executed as Python or shell commands.
- `trajectory.rs`: child-process ownership, typed frame/selection requests,
  NDJSON metadata plus exact-length float32 payloads, playback pacing and
  validation. A topology change changes the expected payload length before
  positions are read. Invalid selection requests leave the worker available.
- `scene_selection.rs`: asynchronous static-backend initialization and atomic
  selection commits. `selection_menu.rs` owns only the interaction and display
  state of that menu. Neither component changes camera framing.
- `data_menu.rs`: asynchronous input resolution, ordered review and transactional
  replacement loading. Candidate readers validate before committing; cancellation
  leaves the existing app/reader in place.
- `fuzzy.rs`: shared Unicode-aware, bounded-query subsequence matching and a
  modal finder; `trajcli_inputs.py` resolves ordered paths without MDAnalysis.
- `periodic.rs`: cell parsing/drawing and a shared minimum-image metric. The
  triclinic nearest-image search uses reciprocal-vector bounds rather than
  assuming that independently rounded fractional coordinates are always nearest.
- `model/interface.rs`: contact, pocket and interaction classification using
  that same metric. `App` owns one frozen frame's asynchronous analysis; changing
  coordinates drops its receiver so stale results cannot recolour a new frame.
- `appearance.rs`, `colour_picker.rs` and `colours.rs`: viewer-owned overrides,
  the shared RGB/HSV/named picker and validated static Matplotlib tables.
- `guide_content.rs` and `ui/help_overlay.rs`: one task catalogue for the guide
  and fuzzy search; current key bindings are supplied by `keybindings.rs`.
- `materials.rs` and `render/glow.rs`: validated per-material glow; visible
  emission masks feed bounded separable bloom without changing geometric depth.
- `recording.rs`: bounded capture queue, background GIF encoding, file naming
  and optional FFmpeg conversion. Recording reuses rendered cells/pixels.
- `screenshot.rs`: immutable current-scene capture, independent high-resolution
  rasterization, alpha/contrast conversion and non-overwriting PNG publication.
- `ui/viewport.rs`: geometry/appearance/camera-keyed render cache. Headers and
  hints do not cause another molecular rasterization while the scene is static.
- `terminal_title.rs`: interactive-only title lifetime, one-second presence
  updates and title-stack restoration. Updates do not invalidate raster caches.
- `scripts/install.py --terminal-only`: source-relative client setup without a
  local viewer build; remote SSH setup is rejected before writing files.
- `scripts/terminal_font.py`: opt-in local font installation using macOS or XDG
  Linux user directories. Fontconfig refresh is independent of distribution.
- `macos_terminal.py` contains the local appearance API shared by `trajcli-terminal` and the optional
  `font_companion.py` background process. The companion observes tab
  titles, scopes changes to window ID plus TTY, journals the original appearance
  and expires frozen signals. It has no network listener or MD dependencies.

- `settings.rs`: export settings, requesting local setup through a fixed title token.
- `scripts/download_setup.py`: local folder onboarding and SSH route discovery.
  Fixed completed-export counters launch a bounded, one-shot `trajcli_sync.py` child.
  There is no remote polling or transfer work in the renderer.

- `render/sphere.rs`: analytic, shaded sphere surfaces in the same projected
  depth coordinates as ribbons. Display radii are in angstroms, independent of
  output resolution; no sphere meshes are allocated.
- `exports.rs`: shared Yes/No confirmation and atomic completed-file commits.
- `coordinate_export.rs` / `coordinate_export.py`: an independently owned,
  cancellable streaming writer. Membership freezes in original topology order;
  source coordinates, cells and times bypass display alignment. A mapping sidecar
  records sampling and original indices. Companions publish before the main file,
  without overwriting existing paths.

## Startup and connectivity

Binary readers send positional atom records in the existing serde field order,
then immediately compute/send the initial frame while Rust constructs the model.
The public Python metadata method still defaults to named records. Secondary
structure is computed before any base or visible overlay needs it.

Connected components use MDAnalysis' compiled fragment finder, avoiding its
per-atom fragment-object index. A sorted CSR graph and directed super-root build
the same sorted-neighbour BFS parents as the scalar implementation. SciPy is an
existing MDAnalysis requirement. First-frame make_whole validation still checks
every required fragment at the existing tolerance. Runtime reconstruction keeps
the original arithmetic and bounded history/checkpoint budgets. At most two
canonical bond arrays and one universe's required-fragment list are cached;
temporary graph and MDAnalysis bond-lookup scratch are released after validation.

Cold binary-reader startup streams the original trajectory immediately. After
the initial frame, a background reader with an independent timestep may build the
same dependency-complete reduced cache. A one-entry result queue returns it to
the owner, which rechecks source fingerprints and coverage, prepares all rebound
groups, and switches between requests. Origin, fit reference, current images,
history, global frame numbers and original indices survive the handover. Warm
caches are reused before startup. Nonbinary diagnostics remain synchronous.
Every displayed frame still validates the full decoded coordinate array,
including hidden atoms. The background pass validates future frames before
publishing a cache; invalid future data cannot be adopted and still produce an
error when requested from the original stream. Startup no longer waits for
that future-frame pass before showing an already validated initial frame.
Cancellation signals both worker and cache builder; an owned workspace journals
uniquely named partials before creation so forced shutdown can remove its own
unfinished files without touching another session's cache.

## Coordinate contract

1. Topology indices always refer to the full original simulation topology.
2. Coordinates and distances enter the viewer in angstroms exactly once.
3. Whole/no-jump reconstruction uses full bonded fragments, including hidden
   atoms. Every skipped saved frame still contributes to no-jump history.
4. One initial origin and one rigid alignment transform apply to the entire
   scene, including box corners and added species. No chain is independently
   centred and no subsequent image is forced to remain near another molecule.
5. Camera centring is a projection target, not a molecular coordinate edit.
6. A selection commits only after topology and coordinates both validate.
7. A valid cell drives periodic analyses independently of box visibility.
   Missing/unsupported periodic geometry produces an explicit error.

## Verification

Meaningful regression checks cover index stability, cache expansion, empty and
invalid selections, retained images/alignment on reverse seeks, periodic `within`
queries and units, dynamic binary payload lengths, camera invariance, interface
and pocket distances, and transparent black geometry. A deterministic synthetic
fixture compares exact minimum images against MDAnalysis for orthorhombic,
triclinic and rigidly rotated cells. Interactive checks exercise the
menus, keyboard controls and actual export files on macOS and Linux.


## Rendering settings and molecular surfaces

`materials.rs` owns validated shading values and the versioned user library;
`material_menu.rs` edits that model and writes only on explicit save/copy.
`render/surface.rs` builds a bounded Gaussian isosurface from the same displayed
coordinates used by cartoons and spheres. `App` caches density triangles
separately from camera-dependent ribbon detail. Headless snapshots and panel
renders share `scene_mesh`, avoiding a second geometry implementation.

`Framebuffer` allocates reusable transparency scratch only when needed. Smooth
renders accumulate weighted colour and revealage behind the opaque depth buffer;
text renders use an ordered spatial mask. Sphere impostors use analytic
ray/sphere intersections with the same projection and depth convention as mesh
triangles. See [rendering controls and limits](RENDERING.md).


## Visual masks and input

`completion.rs` completes against bounded topology dictionaries; no query runs
while typing. `layer_menu.rs` edits visual recipes; `layers.rs` resolves wire-order
masks into model order and generates tagged triangles. The reader validates layer
expressions without changing loaded atoms and sends periodic spatial membership
with each displayed frame. Coordinates, origin and alignment stay shared.

The base and layer triangles share opaque depth and transparency accumulation.
Gradient normals are interpolated at surface crossings and shaded per vertex;
colour interpolation occurs only for smooth triangles. No per-pixel density or
normal query is needed. Surface and layer caches are independent of camera motion.

`mouse.rs` requests xterm button-motion (1002) and SGR (1006) reporting, not hover
motion. Input events are drained before drawing, so drag bursts coalesce into one
render. Mouse capture is disabled on exit and panic. Modal menus and chrome do
not rotate the camera; native pixel and text panning use their own pixel scales.

## Ordered trajectory sources

Each input carries its path, global start frame and frame count. MDAnalysis
ChainReader concatenates in the supplied order (`continuous=False`); timestamps
are not deduplicated. Source-local frame indices appear in the header and the
ordered paths persist in view files. PBC history resets between input files.
Append uses a candidate Reader and restores group/layer membership only after
validation; errors leave the old reader intact. Per-file reduced caches reuse
existing files rather than duplicating all previous frames. Stderr progress is
drained into a bounded tail and displayed by the TUI.

[MDAnalysis ChainReader contract](https://docs.mdanalysis.org/2.11.0/documentation_pages/coordinates/chain.html).


## Sugar/lipid geometry and startup tutorial

`render/molecules.rs` reads the shared `assets/molecule-names.json` recognition
table also embedded in the reader's group catalogue. It builds specialised
selection-layer geometry without editing the model or widening selections.
Supplied bonds take precedence; bounded intra-residue inference is a fallback.
Inter-residue symbol links require supplied bonds. Incomplete rings retain atoms.
Existing mesh caches, frame invalidation, depth, materials and budgets apply.

`tutorial.rs` owns a host-local opt-out file and a nine-page, active-binding
walkthrough. The guide hosts it, preserving its underlying topic/editor state.
Startup and manual reopening share the same implementation. The ordinary data
loader can continue while playback/spin hold. Headless entry points return before
constructing the tutorial or reading/writing its preference.

## Terminal startup and control placement (0.8.23)

The UI constructs a text picker immediately. Graphics queries are written on the
main thread before drawing so they cannot interleave a frame's escape sequences.
The sole input thread then polls replies for the existing one-second budget while
the main thread paints and accepts controls. It forwards ordinary, enhanced and
mouse input in order, preserves split reports, and stops promptly on shutdown.
It never changes descriptor flags: stdin and stdout can share an open file
description, making an asynchronous O_NONBLOCK change unsafe for rendering.
A requested pixel view is remembered and activated once the picker arrives;
unavailable terminals retain the existing text fallback. Snapshots do not probe.

`ui::layout::right_panel` supplies the same top/right bounds to control rendering
and mouse hit-testing, including nested finders and sliders. Contacts reserve a
right sidebar; Esc dismisses it or cancels a pending calculation, restoring the
previous colour scheme. A nested editor consumes Esc first. The full guide and
beginner tutorial remain reading pages.

## Potential cache, palettes and picking (0.8.24)

App owns one `Arc<OnceLock<Arc<Field>>>` for its current coordinate/topology
lifetime. `invalidate_trajectory_caches` replaces it, and mesh preparation
attaches it to the current colour scheme. Property changes/layer clones share
that frame's tree and bounded exact-coordinate sample maps. Standalone colour
schemes without this owner rebuild on prepare, so unrelated proteins cannot
accidentally share a field. Captured export scenes retain only their immutable
frame's Arc. Potential values are cached before RGB mapping, independently of
per-property palettes. Palette defaults are an explicit atomic host-local save;
ordinary palette selection only updates the current view/state.

`picking.rs` owns a bounded screen-cell index and original-index selection set.
It admits only a viewport whose complete paint stamp matches the current
camera/frame/geometry/material/font state. Molecular depth samples exclude PBC
context pixels. A missing atom anchor uses inverse orthographic/perspective
projection and nearest visible source-atom distance; the cell is memoised.
Named groups and layers go through existing reviewed selection transactions.
Mapping checks stream atom identities without a million-atom tuple allocation.
Optional hover input is rate-limited before entering the UI channel. No picking
index or hover stream is created in normal default viewing.

`resources.rs` reports conservative Linux memory refusals through a bounded
one-entry notice. `memory_recovery.rs` offers an explicit normal-state save.
Only a login-side `scripts/trajcli-md` supervisor may consume its fixed,
private JSON handoff and request a new allocation after the old srun ends.
The handoff accepts a bounded integer memory request, never a command. Login-side `--local` launches also retain a supervisor, which requests an
allocation only after explicit confirmation and a successful save. Existing
allocations and standalone binaries retain the viewer and offer a selectable
recovery command with an explicit OSC 52 clipboard request.
