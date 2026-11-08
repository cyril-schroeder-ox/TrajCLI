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
- `periodic.rs`: cell parsing/drawing and a shared minimum-image metric. The
  triclinic nearest-image search uses reciprocal-vector bounds rather than
  assuming that independently rounded fractional coordinates are always nearest.
- `model/interface.rs`: contact, pocket and interaction classification using
  that same metric. `App` owns one frozen frame's asynchronous analysis; changing
  coordinates drops its receiver so stale results cannot recolour a new frame.
- `appearance.rs`: viewer-owned colour overrides and hex-editor state.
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
- `macos_terminal.py` contains the local appearance API shared by `pv-terminal` and the optional
  `font_companion.py` background process. The companion observes tab
  titles, scopes changes to window ID plus TTY, journals the original appearance
  and expires frozen signals. It has no network listener or MD dependencies.

- `settings.rs`: export settings, requesting local setup through a fixed title token.
- `scripts/download_setup.py`: local folder onboarding and SSH route discovery.
  Fixed completed-export counters launch a bounded, one-shot `pv_sync.py` child.
  There is no remote polling or transfer work in the renderer.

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
