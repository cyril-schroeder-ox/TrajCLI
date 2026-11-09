# Open molecules and append trajectories

[Guide index](README.md) · [Public downloads](DOWNLOADS.md) · [Trajectory/PBC guide](../TRAJECTORY.md)

## While viewing

Press **Ctrl+O** from the viewport. Up/Down selects a field; Left/Right changes
Operation. Ctrl+U clears a field and Ctrl+F finds local files in its directory.

- **Replace system:** enter a topology/structure path, RCSB ID (`1UBQ`) or
  AlphaFold accession (`P69905`). Trajectory/pattern is optional. Successful
  loading starts a fresh view of that molecule; the previous system is released.
- **Append trajectories:** retain the current topology, camera, groups, layers,
  colours and materials. Enter the next trajectory path or a wildcard pattern.

**Enter first shows the exact numbered file order.** Up/Down scrolls through
that review; Enter confirms, Esc returns to the inputs. Coordinate loading and
validation then run in the background with a frame-count progress bar. Esc
cancels; failures leave the previous system usable. Duplicate paths and files
already loaded are skipped. Files on the HPC remain on the HPC.

![Open local files or a public model from the viewer](../assets/showcase/open-inputs.png)

## From the shell

Supply a topology followed by one or more trajectory files or patterns:

```sh
pv topology.tpr traj1.xtc traj2.xtc --local
pv topology.tpr 'replicate_*/production?.xtc' --local
pv topology.tpr '**/*.xtc' --local
pv topology.tpr '**/**' --local
```

Quote patterns so **pv** expands them; an unquoted shell-expanded list keeps the
shell's order. `?` matches one character, `*` matches within a path component,
and `**` recurses into directories. Repeated recursive components are accepted.
Broad wildcard matches keep supported trajectory extensions and skip directories
and the topology file. Hidden directories follow Python glob defaults.

Explicit arguments keep their order. Each pattern's matches use natural numeric
order (`traj1`, `traj2`, `traj10`), then canonical paths are deduplicated. Change
the arguments/patterns if the displayed order is unsuitable. Filenames do not
establish scientific chronology.

Batches and wildcard loads print the topology and complete ordered list and ask
for confirmation **before opening coordinates**. Declining exits cleanly.
Non-interactive loading requires explicit `--yes`; `--plan` prints an ordered
launch plan without loading frames. XTC atom counts come from small headers;
other formats use a labelled sizing estimate until full validation. Repeated `--append-trajectory FILE` is also
accepted. A single explicit trajectory retains the usual direct start.

## Frames, checks and memory

All frames are appended in file order, including overlapping timestamps; none
are silently dropped. Seek (`t`) uses the combined **1-based** frame number.
The header also shows the active trajectory filename and its local 1-based frame.
Each file retains its own time values, so time can reset at a file boundary.
Continuous PBC history restarts at each input boundary, allowing independent
replicates to share a timeline without imposing continuity between simulations.

The trajectory atom count must match the full topology. PDB/GRO trajectory
inputs additionally check atom names, residue names and residue IDs/order.
Coordinate-only formats such as XTC cannot prove chemical identity or ordering:
use files produced from the same topology and atom order. Mismatches, unreadable
frames and non-finite coordinates reject the pending load.

Frames stream on demand rather than all residing in RAM. Water-free caches are
built per input file and existing caches are reused when appending. This uses
extra disk space but avoids rewriting the first trajectory for each addition.
The full ordered source list persists in saved views and rolling backups.
