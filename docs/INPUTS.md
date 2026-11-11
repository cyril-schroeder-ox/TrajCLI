# Open molecules and append trajectories

[Guide index](README.md) · [Public downloads](DOWNLOADS.md) · [Trajectory/PBC guide](../TRAJECTORY.md)

## Start empty or with a topology only

`trajcli --local` opens an empty viewer. **Ctrl+O** loads a molecule when ready.
`trajcli structure.pdb --local` (also mmCIF/XYZ/TPR) loads a static topology without
requiring a trajectory. Static TPR coordinates require GROMACS.

## While viewing

Press **Ctrl+O** from the viewport. Up/Down selects a field; Left/Right changes
Operation. Ctrl+W deletes back to the previous separator; Ctrl+U clears a field.
Ctrl+F finds local files in its directory.

**D → Search wildcards** controls all search/filter fields (files, groups, layers,
materials, colours, saved views, settings and guide). It is on by default and
remembered on the viewer host. With it on, `*` matches zero or more characters
and `?` one Unicode character, case-insensitively, within the displayed name.
For example, `traj?.xtc` finds `traj1.xtc` but not `traj12.xtc`. Ordinary queries
retain fuzzy matching. With it off, `*` and `?` are literal search characters.
Search results show the active setting; Enter chooses one result. Search
filtering never traverses directories, expands a shell command or loads files.

This search preference does **not** rewrite molecular selection expressions or
the trajectory/pattern input. They retain their existing MDAnalysis and file-glob
syntax, respectively; `name CA*` still selects atom names using MDAnalysis rules.

- **Replace system:** enter a topology/structure path, RCSB ID (`1UBQ`) or
  AlphaFold accession (`P69905`). Trajectory/pattern is optional. Successful
  loading starts a fresh view with fresh selections. After file review, choose
  **Save latest session backup**, **Discard**, or **Cancel**. Save writes the
  complete compressed session before loading; a save failure keeps the current
  session. The rolling backup is overwritten rather than accumulating files.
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
trajcli topology.tpr traj1.xtc traj2.xtc --local
trajcli topology.tpr 'replicate_*/production?.xtc' --local
trajcli topology.tpr '**/*.xtc' --local
trajcli topology.tpr '**/**' --local
```

Quote patterns so **trajcli** expands them; an unquoted shell-expanded list keeps the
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

## Load only every Nth frame

```sh
trajcli topology.tpr trajectory.xtc --load-stride 5 --local
```

In **Ctrl+O**, set **Load every Nth frame** before reviewing the files. The
review states the sampling interval. Each input contributes source frames
**1, 1+N, 1+2N, …**. Appending can use a different interval without changing
already loaded frames. Saved views and backups preserve each file's interval.
The ordinary playback stride is separate: it skips between available frames.

Sampling does not build a full-frame water-free cache. Frames stream on demand;
continuous PBC still decodes intermediate source frames when necessary to retain
correct no-jump reconstruction. Sampling reduces the available coordinate frames,
but is not a promise of an N-fold speedup for continuous PBC. Whole/none modes
can seek directly to selected source frames.

## Frames, checks and memory

Selected frames are appended in file order, including overlapping timestamps;
with the default sampling interval 1, every source frame remains available. Seek (`t`) uses the combined **1-based** frame number.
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
built per input file for unsampled input, and existing caches are reused when appending. This uses
extra disk space but avoids rewriting the first trajectory for each addition.
The full ordered source list persists in saved views and rolling backups.

## Coordinate formats

PDB and GRO can be opened alone. XTC, TRR and DCD need a matching full topology
(`.tpr`, `.pdb` or `.gro`); pass it explicitly before the trajectory. The launcher
can also find a unique neighbouring TPR for XTC/TRR/DCD. Atom counts must agree;
PDB/GRO coordinate inputs additionally check names, residue names and residue IDs
against the topology. Binary trajectories do not carry enough identities to prove
that a same-sized topology has the correct order. Whole/continuous PBC require
explicit bonds; use `--pbc none` with a bondless GRO/PDB topology.

See [molecular coordinate export](EXPORTS.md#molecular-coordinates) for selected
frames and trajectories.
