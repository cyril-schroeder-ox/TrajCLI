"""Cluster-local trajectory worker. stdout is strictly NDJSON; no network APIs.

Coordinates and boxes are converted by MDAnalysis from native XTC nm to A once.
The protocol carries only the selected coordinates over a local anonymous pipe.
"""

import argparse
import bisect
import time
import threading
import queue
from collections import OrderedDict
import contextlib
import fcntl
import hashlib
import os
import re
from pathlib import Path
import shutil
import subprocess
import tempfile
import json
import sys

# One bundled recognition table is shared with the Rust representations. The
# embedded worker receives it directly; standalone diagnostics read the asset.
MOLECULE_NAMES = globals().get("MOLECULE_NAMES") or json.loads(
    (Path(__file__).resolve().parents[1] / "assets/molecule-names.json").read_text()
)


def _native_forest_kernel():
    """Optional local Rust library; never import/build/install software."""
    if os.environ.get("TRAJCLI_DISABLE_NATIVE", os.environ.get("PROTEINVIEW_DISABLE_NATIVE")):
        return None
    library = os.environ.get("TRAJCLI_NATIVE_PBC", os.environ.get("PROTEINVIEW_NATIVE_PBC"))
    if not library:
        return None
    import ctypes as c
    try:
        loaded = c.CDLL(library)
        kernel = loaded.pv_forest_sum_v1
        pointer = c.POINTER(c.c_size_t)
        kernel.argtypes = [c.c_size_t, c.c_size_t, c.POINTER(c.c_double),
                           c.POINTER(pointer), c.POINTER(c.c_double), pointer,
                           c.POINTER(c.c_float)]
        kernel.restype = c.c_int
        kernel._library = loaded
        return kernel
    except (OSError, AttributeError) as error:
        print(f"TrajCLI: native PBC unavailable ({error}); using NumPy", file=sys.stderr, flush=True)
        return None

import MDAnalysis as mda
import numpy as np
from MDAnalysis.lib.distances import capped_distance, distance_array, minimize_vectors
from MDAnalysis.lib.mdamath import make_whole, find_fragments


try:
    from trajcli_inputs import resolve_trajectories, selection_expression
except ModuleNotFoundError:
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
    from trajcli_inputs import resolve_trajectories, selection_expression


def loading_progress(done, total, path=""):
    filled = 20 * done // max(1, total)
    print(f"TrajCLI: loading frames [{'#' * filled}{'.' * (20 - filled)}] {done}/{total} {path}", file=sys.stderr, flush=True)


def check_cancel(path):
    if path and (path.is_set() if hasattr(path, "is_set") else Path(path).exists()):
        raise InterruptedError("Trajectory loading cancelled")


def emit(value):
    print(json.dumps(value, allow_nan=False, separators=(",", ":")), flush=True)


def rotation(mobile, reference):
    """Proper row-vector Kabsch rotation; reject underdetermined fits."""
    x = mobile - mobile.mean(axis=0)
    y = reference - reference.mean(axis=0)
    if len(x) < 3 or np.linalg.matrix_rank(x, tol=1e-5) < 2:
        raise ValueError("Alignment needs at least three non-collinear atoms")
    u, _, vt = np.linalg.svd(x.T @ y)
    correction = np.eye(3)
    correction[2, 2] = np.linalg.det(u @ vt)
    return u @ correction @ vt


def pair_blocks(a, b, max_pairs=2_000_000):
    """Bound temporary dense/pair arrays independently of either group size."""
    columns = min(len(b), 16384)
    rows = max(1, min(len(a), max_pairs // max(1, columns)))
    for i in range(0, len(a), rows):
        for j in range(0, len(b), max(1, columns)):
            yield i, j, a[i : i + rows], b[j : j + columns]


def closest_pair(a, b, box):
    best = (float("inf"), 0, 0)
    # Search local periodic neighbours before considering an exhaustive matrix.
    # Any nonempty search contains the true global minimum inside that radius.
    limit = min(box[:3]) * 0.3 if box is not None else 20.0
    radius = min(4.5, limit)
    while radius > 0 and radius <= limit:
        for i, j, aa, bb in pair_blocks(a, b):
            pairs, distances = capped_distance(
                aa, bb, max_cutoff=radius, box=box, return_distances=True
            )
            if len(distances):
                k = int(distances.argmin())
                if distances[k] < best[0]:
                    best = (
                        float(distances[k]),
                        i + int(pairs[k, 0]),
                        j + int(pairs[k, 1]),
                    )
        if np.isfinite(best[0]):
            return best
        radius *= 2
    # Exact, bounded-memory fallback for widely separated/small systems.
    for start, column, aa, bb in pair_blocks(a, b):
        distances = distance_array(aa, bb, box=box)
        i, j = np.unravel_index(np.argmin(distances), distances.shape)
        if distances[i, j] < best[0]:
            best = (float(distances[i, j]), start + int(i), column + int(j))
    return best


class BondTree:
    """Cache connectivity once; unwrap via MIC bond vectors and pointer doubling.

    Root image equals the first topology atom's stored image, just as make_whole.
    A spanning tree is sufficient for a finite, connected bonded molecule.
    """

    def __init__(self, fragment):
        self.fragment = fragment
        self.bonds = fragment.bonds.indices
        local = {int(index): i for i, index in enumerate(fragment.indices)}
        adjacency = [[] for _ in range(len(fragment))]
        for a, b in self.bonds:
            i, j = local[int(a)], local[int(b)]
            adjacency[i].append(j)
            adjacency[j].append(i)
        parent = np.full(len(fragment), -1, dtype=np.intp)
        parent[0] = 0
        queue = [0]
        for i in queue:
            for j in adjacency[i]:
                if parent[j] == -1:
                    parent[j] = i
                    queue.append(j)
        if np.any(parent < 0):
            raise ValueError("Disconnected bonded fragment")
        self.parent = parent
        self.ancestors = []
        ancestor = parent
        while np.any(ancestor != 0):
            self.ancestors.append(ancestor)
            ancestor = ancestor[ancestor]

    def whole(self, dimensions):
        if len(self.fragment) == 1:
            return
        raw = self.fragment.positions.astype(np.float64)
        summed = minimize_vectors(raw - raw[self.parent], dimensions)
        for ancestor in self.ancestors:
            summed = summed + summed[ancestor]
        self.fragment.positions = summed + raw[0]


class BondForest:
    """Batch all fragments in one contiguous array: no per-molecule frame loop."""

    def __init__(self, universe, trees):
        # Retained scalar construction for independent diagnostics/oracles.
        self._setup(universe, [tree.fragment for tree in trees])
        self._parents(np.concatenate([tree.parent + start for tree, start in zip(trees, self.starts)]))

    def _setup(self, universe, fragments):
        self.counts = np.array([len(fragment) for fragment in fragments], dtype=np.intp)
        self.starts = np.cumsum(np.concatenate(([0], self.counts)))[:-1]
        self.bind_atoms(universe.atoms[np.concatenate([fragment.indices for fragment in fragments])])
        self.group = np.repeat(np.arange(len(fragments)), self.counts)
        self.roots = np.repeat(self.starts, self.counts)

    def _parents(self, parent):
        parent = np.ascontiguousarray(parent, dtype=np.intp)
        self.parent = parent
        self.ancestors = []
        while np.any(parent != self.roots):
            self.ancestors.append(parent)
            parent = parent[parent]
        self.native_kernel = _native_forest_kernel()
        self.native_calls = 0
        if self.native_kernel is not None:
            import ctypes as c
            pointer = c.POINTER(c.c_size_t)
            self.native_ancestors = (pointer * len(self.ancestors))(
                *(a.ctypes.data_as(pointer) for a in self.ancestors))

    def _sum(self, summed, raw):
        if self.native_kernel is not None and len(raw) <= 10_000_000:
            import ctypes as c
            # Distinct contiguous allocations; the Forest retains all pointer
            # targets while ctypes releases the GIL for this synchronous call.
            assert raw.dtype == summed.dtype == np.dtype(np.float64)
            assert raw.flags.c_contiguous and summed.flags.c_contiguous
            assert self.roots.dtype == np.dtype(np.intp) and self.roots.flags.c_contiguous
            coordinates = np.empty(raw.shape, dtype=np.float32)
            status = self.native_kernel(
                len(raw), len(self.ancestors), summed.ctypes.data_as(c.POINTER(c.c_double)),
                self.native_ancestors, raw.ctypes.data_as(c.POINTER(c.c_double)),
                self.roots.ctypes.data_as(c.POINTER(c.c_size_t)),
                coordinates.ctypes.data_as(c.POINTER(c.c_float)))
            if status == 0:
                self.native_calls += 1
                return coordinates
            # Native failures precede writes. Keep the same NumPy compatibility
            # path and arithmetic rather than weakening validation.
        for ancestor in self.ancestors:
            summed = summed + summed[ancestor]
        return (summed + raw[self.roots]).astype(np.float32)

    @classmethod
    def from_fragments(cls, universe, fragments, bonds):
        """Build the same sorted-neighbour BFS forest in compiled sparse code.

        MDAnalysis already requires SciPy. A directed super-root reaches each
        fragment root; disconnected components cannot affect one another's BFS
        parents. Sorted CSR rows match BondTree's lexicographic bond order.
        """
        from scipy.sparse import csr_matrix
        from scipy.sparse.csgraph import breadth_first_order
        forest = cls.__new__(cls)
        forest._setup(universe, fragments)
        n = len(forest.atoms)
        if n >= np.iinfo(np.int32).max:
            raise ValueError("Bonded forest exceeds the decoder's signed-index range")
        if forest.full_order:
            edges = bonds
        else:
            lookup = np.full(len(universe.atoms), -1, dtype=np.intp)
            lookup[forest.atoms.indices] = np.arange(n)
            mapped = lookup[bonds]
            inside = mapped >= 0
            if np.any(inside[:, 0] != inside[:, 1]):
                raise ValueError("Incomplete bonded fragment")
            edges = mapped[inside.all(axis=1)]
        rows = np.concatenate((edges[:, 0], edges[:, 1], np.full(len(forest.starts), n)))
        columns = np.concatenate((edges[:, 1], edges[:, 0], forest.starts))
        graph = csr_matrix((np.ones(len(rows), dtype=np.uint8), (rows, columns)), shape=(n+1, n+1))
        graph.sort_indices()
        order, parent = breadth_first_order(graph, n, directed=True, return_predecessors=True)
        if len(order) != n+1:
            raise ValueError("Disconnected bonded forest")
        parent = parent[:n].astype(np.intp)
        parent[forest.starts] = forest.starts
        forest._parents(parent)
        return forest

    def bind_atoms(self, atoms):
        self.atoms = atoms
        indices = atoms.indices
        self.full_order = len(atoms) == len(atoms.universe.atoms) and np.array_equal(
            indices, np.arange(len(atoms), dtype=indices.dtype))

    def whole(self, dimensions):
        # AtomGroup.positions uses advanced indexing and copies float32 data.
        # In full topology order, cast the timestep directly into the work array.
        source = self.atoms.universe.trajectory.ts.positions if self.full_order else self.atoms.positions
        raw = source.astype(np.float64, order="C")
        summed = minimize_vectors(raw - raw[self.parent], dimensions)
        # MDAnalysis stores coordinates as float32; COM accumulation stays float64.
        coordinates = self._sum(summed, raw)
        self.atoms.positions = coordinates
        return (
            np.add.reduceat(coordinates.astype(np.float64), self.starts, axis=0)
            / self.counts[:, None]
        )


# Sequence order is also the Rust TopAtom deserialization order. Compact rows
# remove repeated JSON field names; public metadata() keeps the object form.
if 'PROPERTY_CODE' not in globals():
    PROPERTY_CODE=Path(__file__).with_name('trajectory_properties.py').read_text()

ATOM_FIELDS = ("index", "name", "element", "chain", "residue", "resid", "resname",
               "kind", "b_factor", "charge", "insertion_code")


class Reader:
    def __init__(
        self,
        topology,
        trajectory,
        selection="protein or nucleic",
        fit=None,
        pbc="continuous",
        group_a=None,
        group_b=None,
        cutoff=4.5,
        image_reference=None,
        water_cache=True,
        ions_cutoff=None,
        ions_around=None,
        origin=None,
        reference=None,
        native_chains=False,
        static_scene=False,
        _source=None,
        _indices=None,
        _cancel=None,
        load_stride=1,
        trajectory_steps=None,
        defer_cache=False,
    ):
        self.cancel = _cancel
        topology_stat = Path(topology).stat() if _source is None else None
        check_cancel(_cancel)
        # No guessed bonds: bonded connectivity must come from the topology.
        if _source is not None and static_scene and Path(topology).suffix.lower() in (".cif", ".mmcif"):
            original = _source.original_u.trajectory[0]
            self.u = mda.Universe(_source.original_u._topology, original.positions[None].copy(),
                format=mda.coordinates.memory.MemoryReader, to_guess=())
            self.u.dimensions = original.dimensions
        elif _source is None and Path(topology).suffix.lower() in (".cif", ".mmcif"):
            from trajcli_cif import read_universe
            self.u = read_universe(topology, lambda: check_cancel(_cancel))
            if not static_scene:
                self.u = mda.Universe(self.u._topology, trajectory, convert_units=True, to_guess=())
        else:
            self.u = mda.Universe(
                topology if _source is None else _source.original_u._topology,
                trajectory, convert_units=True, to_guess=(),
            )
        if topology_stat is not None:
            after = Path(topology).stat()
            if (topology_stat.st_size, topology_stat.st_mtime_ns, topology_stat.st_ctime_ns) != (after.st_size, after.st_mtime_ns, after.st_ctime_ns):
                raise ValueError("Topology changed while loading")
        if self.u.atoms.n_atoms != self.u.trajectory.n_atoms:
            raise ValueError("Topology/trajectory atom counts differ")
        paths = trajectory if isinstance(trajectory, list) else [trajectory]
        readers = getattr(self.u.trajectory, "readers", [self.u.trajectory])
        self.parts = []
        start = 0
        for path, frames in zip(paths, [len(r) for r in readers]):
            self.parts.append(dict(path=str(Path(path).resolve()), start=start, frames=frames))
            start += frames
        self.part_starts = [p["start"] for p in self.parts]
        if type(load_stride) is not int or not 1 <= load_stride <= 2**32 - 1:
            raise ValueError("Load stride must be a positive integer")
        steps = [load_stride] * len(self.parts) if trajectory_steps is None else trajectory_steps
        if len(steps) != len(self.parts) or any(type(n) is not int or not 1 <= n <= 2**32 - 1 for n in steps):
            raise ValueError("Invalid trajectory sampling intervals")
        self.sampled_parts = []
        count = 0
        for part, step in zip(self.parts, steps):
            frames = (part["frames"] + step - 1) // step
            self.sampled_parts.append(dict(path=part["path"], start=count, frames=frames,
                                           raw_start=part["start"], raw_frames=part["frames"], load_stride=step))
            count += frames
        self.sampled_starts = [part["start"] for part in self.sampled_parts]
        self.frame_count = count
        self.logical_current = 0
        for path in paths:
            check_cancel(_cancel)
            if Path(path).suffix.lower() in (".pdb", ".gro"):
                if _source is None and Path(path).resolve() == Path(topology).resolve():
                    current_stat = Path(topology).stat()
                    if (topology_stat.st_size, topology_stat.st_mtime_ns, topology_stat.st_ctime_ns) != (current_stat.st_size, current_stat.st_mtime_ns, current_stat.st_ctime_ns):
                        raise ValueError("Topology changed while loading")
                    continue  # One parser supplied both topology and coordinates.
                candidate = mda.Universe(path, to_guess=())
                try:
                    for attr in ("names", "resnames", "resids"):
                        if not np.array_equal(getattr(candidate.atoms, attr), getattr(self.u.atoms, attr)):
                            raise ValueError(f"Trajectory atom identities/order differ: {path} ({attr})")
                finally:
                    candidate.trajectory.close()
        self.config = dict(
            topology=topology,
            trajectory=trajectory,
            fit=fit,
            pbc=pbc,
            group_a=group_a,
            group_b=group_b,
            cutoff=cutoff,
            image_reference=image_reference,
            water_cache=water_cache,
            ions_cutoff=ions_cutoff,
            ions_around=ions_around,
            native_chains=native_chains,
            static_scene=static_scene,
            load_stride=load_stride,
            trajectory_steps=list(steps),
        )
        self.native_chains = native_chains
        self.original_u = self.u
        self.selection_text = selection
        self.original_count = len(self.u.atoms)
        self.original_indices = np.arange(self.original_count)
        self.original_name = str(topology) if _source is None else _source.original_name
        self.original_segments = [
            dict(
                segid=s.segid,
                atoms=len(s.atoms),
                first_index=int(s.atoms.indices[0]) + 1,
                last_index=int(s.atoms.indices[-1]) + 1,
            )
            for s in self.u.segments
            if len(s.atoms)
        ]
        self._fragment_source = None
        self._fragment_indices = None
        self.cache_ready = queue.Queue(maxsize=1)
        self.pending_cache = None
        self.cache_path = None
        self.cache_paths = []
        if _indices is None:
            self._validate_spatial_query(selection)
            self.selected = self.u.select_atoms(selection_expression(selection), periodic=True)
        else:
            self.selected = self.u.atoms[np.asarray(_indices, dtype=np.intp)]
        if not len(self.selected):
            raise ValueError("Empty rendering selection")
        self.fit = self.u.select_atoms(fit) if fit else None
        if self.fit is not None and len(self.fit) < 3:
            raise ValueError("Empty/too small alignment selection")
        if bool(group_a) != bool(group_b):
            raise ValueError("Supply both contact selections")
        self.a = self.u.select_atoms(group_a) if group_a else None
        self.b = self.u.select_atoms(group_b) if group_b else None
        if self.a is not None:
            if not len(self.a) or not len(self.b):
                raise ValueError("Empty contact selection")
            if np.intersect1d(self.a.indices, self.b.indices).size:
                raise ValueError("Contact selections must be disjoint")
        if not np.isfinite(cutoff) or cutoff <= 0:
            raise ValueError("Contact cutoff must be positive (angstroms)")
        self.cutoff = cutoff
        self.pbc = pbc
        self.image = self.u.select_atoms(image_reference) if image_reference else None
        if self.image is not None and (not len(self.image) or pbc == "none"):
            raise ValueError("Initial image reference requires atoms and PBC")
        self.ions_cutoff = ions_cutoff
        self.ion_candidates = None
        self.ions = None
        self.ion_reference = None
        if ions_cutoff is not None:
            if not np.isfinite(ions_cutoff) or ions_cutoff <= 0:
                raise ValueError("Ion cutoff must be positive, in angstroms")
            candidates = self.u.select_atoms("not (protein or nucleic or water)")
            single = (
                np.bincount(self.u.atoms.resindices, minlength=len(self.u.residues))
                == 1
            )
            self.ion_candidates = candidates[single[candidates.resindices]]
            self.ions = self.ion_candidates - self.selected
            self.ion_reference = (
                self.u.select_atoms(ions_around) if ions_around else self.selected
            )
            if not len(self.ion_reference):
                raise ValueError("Empty nearby-ion reference")
        # Include full bonded fragments even if hydrogens/atoms are hidden.
        required = self.selected
        for group in (self.fit, self.a, self.b, self.image, self.ion_reference):
            if group is not None:
                required = required | group
        self.catalog = self._catalog() if _source is None else _source.catalog
        self.custom_groups = {}
        self.selection_steps = []
        self.query_u = None
        self.raw_target = None
        self.raw_positions = None
        self.raw_dimensions = None
        self.raw_time = None
        self.parsed_queries = {}
        self.wire_lookup = None
        self.wire_selection = None
        self.layer_wire_cache = {}
        self.selection_history_limit = 64 * 1024**2
        self._selection_mask = None
        self.hidden_indices = np.array([], dtype=np.uint32)
        self._display_cache = None
        self.layer_specs = []
        self.layer_static = {}
        self.completion_values = self._completion_values() if _source is None else _source.completion_values
        self.atom_records = self._atom_metadata(compact=True)
        if water_cache and all(step == 1 for step in steps):
            self._strip_water(topology, trajectory, required, build=not defer_cache)
            required = self.selected
            for group in (self.fit, self.a, self.b, self.image, self.ion_reference):
                if group is not None:
                    required = required | group
        if _source is not None and not water_cache:
            required = self.u.atoms  # Stream once; preserve image history for later expansion.
        self.fragments = self._required_fragments(required) if pbc != "none" else []
        self.forest = BondForest.from_fragments(self.u, self.fragments, self._bonds_for(self.u)) if self.fragments else None
        # Validate EVERY bonded fragment against MDAnalysis before publishing a
        # frame. Batch the cached reconstruction; keep the existing 0.02 Å gate.
        if self.forest and any(len(fragment)>1 for fragment in self.fragments):
            raw = self.forest.atoms.positions
            try:
                for fragment in self.fragments:
                    check_cancel(self.cancel)
                    if len(fragment)>1:
                        make_whole(fragment, inplace=True)
                whole_reference = self.forest.atoms.positions
                self.forest.atoms.positions = raw
                self.forest.whole(self.u.trajectory.ts.dimensions)
                if not np.allclose(self.forest.atoms.positions, whole_reference, atol=0.02, rtol=0):
                    raise ValueError("Cached whole-molecule reconstruction disagrees with reference")
            finally:
                self.forest.atoms.positions = raw
            del raw, whole_reference
        self._release_connectivity_scratch()
        self.previous = None
        self.current = -1
        self.checkpoints = {}  # Compact per-fragment fractional COMs, not frames.
        self.history = (
            OrderedDict()
        )  # Exact image states enable O(1)-frame reverse seeks.
        self.history_limit = 48 * 1024**2
        self.checkpoint_limit = 16 * 1024**2
        self.reference = (
            None
            if reference is None
            else np.asarray(reference, dtype=np.float64).copy()
        )
        self.origin = (
            None if origin is None else np.asarray(origin, dtype=np.float64).copy()
        )
        self.frame(0)

    def append_trajectories(self, patterns, target, aligned=True, cancel=None, load_stride=1):
        previous = [] if self.config["static_scene"] else [p["path"] for p in self.parts]
        extra = resolve_trajectories(patterns, exclude=previous + [self.config["topology"]])
        if not extra:
            raise ValueError("All matching trajectories are already loaded")
        check_cancel(cancel)
        candidate, frame = self.restore_state(self.capture_state(), target=target, aligned=aligned,
                                              trajectory_override=previous + extra, cancel=cancel,
                                              trajectory_steps=([p["load_stride"] for p in self.sampled_parts] if previous else []) + [load_stride] * len(extra))
        # Read and validate all added frames without retaining coordinate arrays.
        # Water-free caches already perform this pass while being written.
        total = candidate.frame_count
        added_start = sum(p["frames"] for p in candidate.sampled_parts[:len(previous)])
        last_progress = 0.0
        loading_progress(added_start, total)
        for i in range(added_start, total):
            check_cancel(cancel)
            ts = candidate.u.trajectory[candidate.raw_frame(i)]
            if not np.isfinite(ts.positions).all():
                raise ValueError(f"Non-finite coordinates in appended frame {i + 1}")
            if time.monotonic() - last_progress > .1 or i + 1 == total:
                loading_progress(i + 1, total)
                last_progress = time.monotonic()
        frame = candidate.frame(target, aligned, arrays=True)
        candidate.cancel = None
        return candidate, frame

    def _release_connectivity_scratch(self):
        # make_whole/Merge may build MDAnalysis's per-atom bond dictionary.
        # Runtime reconstruction/metadata use canonical arrays; a later MD query
        # can rebuild this derived cache from the unchanged topology if needed.
        for u in (self.original_u, self.u):
            bonds = getattr(u._topology, "bonds", None)
            if bonds is not None:
                bonds._cache.pop("bd", None)

    def _bonds_for(self, universe):
        """Bounded canonical arrays over immutable original/reduced topologies."""
        topology = universe._topology
        cached = getattr(self, "_bond_arrays", [])
        for source, bonds in cached:
            if source is topology:
                return bonds
        attribute = getattr(topology, "bonds", None)
        bonds = np.asarray(attribute.values if attribute is not None else [], dtype=np.int32).reshape(-1, 2)
        if len(bonds) and (np.any(bonds<0) or np.any(bonds>=len(universe.atoms))):
            raise ValueError("Invalid topology bond indices")
        # Matches TopologyGroup.indices: unique pairs in lexicographic order.
        bonds = np.unique(bonds, axis=0)
        self._bond_arrays = (cached + [(topology, bonds)])[-2:]
        return bonds

    def _required_fragments(self, required):
        """Same compiled connected components, without per-atom Python objects.

        The reader's topology is immutable. Replacement/reselection readers own
        a new Universe; switching to a reduced Universe invalidates this single
        index cache. Only whole fragments intersecting required atoms are built.
        """
        u = required.universe
        if self._fragment_source is not u:
            bonds = getattr(u._topology, "bonds", None)
            if bonds is None:
                raise mda.exceptions.NoDataError("PBC reconstruction requires explicit bonds; use --pbc none")
            # TopologyAttr.values is also the pinned decoder's canonical bond
            # data. Avoid constructing a second all-atom TopologyGroup first.
            components = find_fragments(u.atoms.indices, self._bonds_for(u))
            for indices in components:
                indices.sort()
            components.sort(key=lambda indices: int(indices[0]))
            self._fragment_indices = components
            self._fragment_source = u
        wanted = np.zeros(len(u.atoms), dtype=bool)
        wanted[required.indices] = True
        return [u.atoms[indices] for indices in self._fragment_indices if wanted[indices].any()]

    def _strip_water(self, topology, trajectory, required, build=True, prepare_only=False):
        # Resolve selections on the ORIGINAL topology. Never reinterpret an index
        # selection after stripping, and never remove explicitly requested waters.
        nonwater = self.u.select_atoms("not water")
        # Explicit solvent requests retain original streaming, never silently drop
        # requested atoms. Otherwise cache only selection dependencies, not every
        # hidden lipid/solute in a large simulation.
        water_mask = np.ones(len(self.u.atoms), dtype=bool)
        water_mask[nonwater.indices] = False
        if water_mask[required.indices].any():
            return
        dependencies = required.indices
        if self.pbc != "none":
            dependencies = np.concatenate([f.indices for f in self._required_fragments(required)])
        if self.ions is not None and len(self.ions):
            dependencies = np.concatenate([dependencies, self.ions.indices])
        dependencies = np.unique(dependencies)
        if water_mask[dependencies].any():
            return
        keep = self.u.atoms[dependencies]
        if len(keep) == len(self.u.atoms) or not len(keep):
            return
        lookup = np.full(len(self.u.atoms), -1, dtype=np.int64)
        lookup[keep.indices] = np.arange(len(keep))
        paths = trajectory if isinstance(trajectory, list) else [trajectory]
        frames = len(self.u.trajectory)
        caches = []
        try:
            for part, filename in zip(self.parts, paths):
                check_cancel(self.cancel)
                identity = []
                for source in (topology, filename):
                    path = Path(source).resolve()
                    stat = path.stat()
                    identity.append([str(path), stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns])
                key = hashlib.sha256(json.dumps(["pv-water-v1", mda.__version__, identity, keep.indices.tolist()]).encode()).hexdigest()
                directory = Path(filename).resolve().parent / ".proteinview-cache"
                cache = directory / (key + ".xtc")
                directory.mkdir(exist_ok=True)
                with (directory / (key + ".lock")).open("a") as lock:
                    while True:
                        check_cancel(self.cancel)
                        try:
                            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                            break
                        except BlockingIOError:
                            time.sleep(.1)
                    valid = False
                    if cache.is_file():
                        try:
                            with mda.coordinates.XTC.XTCReader(str(cache)) as check:
                                valid = check.n_atoms == len(keep) and len(check) == part["frames"]
                                if valid: check[-1]
                        except (OSError, ValueError, EOFError):
                            pass
                    if not valid and not build:
                        self.pending_cache = dependencies.copy()
                        self.cache_source_identity = []
                        for source in dict.fromkeys([topology, *paths]):
                            path = Path(source).resolve(); stat = path.stat()
                            self.cache_source_identity.append((str(path), stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns))
                        return
                    if not valid:
                        print(f"TrajCLI: preparing selection cache ({len(keep)}/{len(self.u.atoms)} atoms); original files preserved",file=sys.stderr,flush=True)
                        journal = getattr(self, "cache_journal", None)
                        prefix = (Path(journal).parent.name + "-") if journal else "trajcli-cache-"
                        if journal:
                            temporary = str(directory / (prefix + key + ".partial.xtc"))
                            # Register ownership before file creation, so forced
                            # shutdown cannot leave an untracked partial cache.
                            with open(journal, "w") as records:
                                records.write(json.dumps(temporary) + "\n")
                            fd = os.open(temporary, os.O_RDWR | os.O_CREAT | os.O_EXCL, 0o600)
                        else:
                            fd, temporary = tempfile.mkstemp(prefix=prefix, suffix=".xtc", dir=directory)
                        os.close(fd)
                        try:
                            last_progress = 0.0
                            loading_progress(part["start"], frames, str(filename))
                            with mda.Writer(temporary, len(keep), precision=6) as writer:
                                for i in range(part["start"], part["start"] + part["frames"]):
                                    check_cancel(self.cancel)
                                    ts = self.u.trajectory[i]
                                    if not np.isfinite(ts.positions).all(): raise ValueError(f"Non-finite coordinates in frame {i+1}")
                                    writer.write(keep)
                                    if time.monotonic() - last_progress > .1 or i + 1 == part["start"] + part["frames"]:
                                        loading_progress(i + 1, frames, str(filename)); last_progress = time.monotonic()
                            for path, size, mtime, ctime in identity:
                                stat = Path(path).stat()
                                if (stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns) != (size, mtime, ctime):
                                    raise ValueError("Source changed during water-cache creation")
                            os.replace(temporary, cache)
                        finally:
                            if os.path.exists(temporary): os.unlink(temporary)
                caches.append(str(cache))
            if prepare_only:
                self.cache_paths = caches
                return
            reduced = mda.Merge(keep)
            reduced.load_new(caches if len(caches)>1 else caches[0])
            # Rebind all groups through the original-to-cache lookup.
            for name in (
                "selected",
                "fit",
                "a",
                "b",
                "image",
                "ions",
                "ion_candidates",
                "ion_reference",
            ):
                group = getattr(self, name)
                if group is not None:
                    setattr(self, name, reduced.atoms[lookup[group.indices]])
            self.original_indices = keep.indices.copy()
            self.u = reduced
            self.cache_path = caches[0]
            self.cache_paths = caches
            print(
                f"TrajCLI: using selection cache ({len(keep)}/{self.original_count} atoms)",
                file=sys.stderr,
                flush=True,
            )
        except OSError as error:
            print(
                f"TrajCLI: cache unavailable ({error}); streaming original XTC",
                file=sys.stderr,
                flush=True,
            )
        finally:
            self.u.trajectory[0]

    def prepare_pending_cache(self, stop):
        """Independent coordinate reader shares immutable topology, never timesteps.

        Cold-cache creation starts after the first frame. The owner can activate
        the completed cache between requests without resetting image history.
        """
        if self.pending_cache is None or stop.is_set():
            return
        if not self._cache_sources_unchanged():
            return
        builder = object.__new__(Reader)
        builder.u = mda.Universe(self.original_u._topology, self.config["trajectory"],
                                 to_guess=(), convert_units=True)
        builder.cancel = stop
        builder.cache_journal = getattr(stop, "journal", None)
        builder.pbc = "none"  # Dependencies already include whole bonded fragments.
        builder.ions = None
        builder.parts = self.parts
        try:
            required = builder.u.atoms[self.pending_cache]
            builder._strip_water(self.config["topology"], self.config["trajectory"],
                                 required, prepare_only=True)
            if getattr(builder, "cache_paths", None) and not stop.is_set():
                self.cache_ready.put_nowait((self.pending_cache, builder.cache_paths))
        except InterruptedError:
            pass
        except Exception as error:
            print(f"TrajCLI: deferred cache unavailable ({error}); streaming original inputs", file=sys.stderr, flush=True)
        finally:
            builder.u.trajectory.close()

    def _cache_sources_unchanged(self):
        try:
            for path, size, mtime, ctime in self.cache_source_identity:
                stat = Path(path).stat()
                if (stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns) != (size, mtime, ctime):
                    return False
        except OSError:
            return False
        return True

    def activate_pending_cache(self):
        """Owner-thread handover: retain forest order, origin and image history."""
        try:
            dependencies, caches = self.cache_ready.get_nowait()
        except queue.Empty:
            return False
        if self.u is not self.original_u or self.cache_path is not None or not self._cache_sources_unchanged():
            return False
        lookup = np.full(self.original_count, -1, dtype=np.intp)
        lookup[dependencies] = np.arange(len(dependencies))
        names = ("selected", "fit", "a", "b", "image", "ions", "ion_candidates", "ion_reference")
        groups = {name: getattr(self, name) for name in names}
        required = [g.indices for g in groups.values() if g is not None]
        if self.forest is not None:
            required.append(self.forest.atoms.indices)
        if any(np.any(lookup[indices] < 0) for indices in required):
            return False  # A new selection needs atoms outside this cache.
        reduced = mda.Merge(self.original_u.atoms[dependencies])
        try:
            reduced.load_new(caches if len(caches)>1 else caches[0])
            rebound = {name: None if group is None else reduced.atoms[lookup[group.indices]]
                       for name, group in groups.items()}
            fragments = [reduced.atoms[lookup[f.indices]] for f in self.fragments]
            forest_atoms = reduced.atoms[lookup[self.forest.atoms.indices]] if self.forest is not None else None
        except Exception:
            reduced.trajectory.close()
            raise
        # All validation/allocation succeeded. No coordinate request can observe
        # a partly rebound scene; all image/checkpoint arrays keep their indices.
        for name, group in rebound.items():
            setattr(self, name, group)
        self.fragments = fragments
        if self.forest is not None:
            self.forest.bind_atoms(forest_atoms)
        self.original_indices = dependencies.copy()
        self.u = reduced
        self.cache_paths = caches
        self.cache_path = caches[0]
        self._fragment_source = None
        self._fragment_indices = None
        self._release_connectivity_scratch()
        print(f"TrajCLI: using selection cache ({len(dependencies)}/{self.original_count} atoms)", file=sys.stderr, flush=True)
        return True

    def _atom_metadata(self, group=None, original=False, compact=False):
        group = self.selected if group is None else group
        universe = group.universe
        kind = np.zeros(len(universe.atoms), dtype=np.uint8)
        kind[universe.select_atoms("protein").indices] = 1
        kind[universe.select_atoms("nucleic").indices] = 2
        # Bulk topology access preserves AtomGroup order (including duplicates)
        # without constructing an Atom and resolving every attribute per field.
        # Missing-attribute fallbacks match the scalar metadata contract.
        from itertools import repeat
        size = len(group)
        names = group.names
        elements = getattr(group, "elements", None)
        masses = getattr(group, "masses", None) if elements is None or any(not e for e in elements) else None
        chain_ids = getattr(group, "chainIDs", repeat("", size))
        molecules = getattr(group, "molnums", group.segindices)
        b_factors = getattr(group, "tempfactors", repeat(0.0, size))
        charges = getattr(group, "charges", repeat(None, size))
        icodes = getattr(group, "icodes", repeat("", size))
        rows = [
            (
                int(index if original else self.original_indices[index]),
                name,
                str(element or ("H" if mass < 2.1 else name[0])),
                chain if self.native_chains else f"{chain}:{int(molecule)}",
                int(residue), int(resid), resname,
                "nucleic" if kind[index] == 2 else "protein" if kind[index] == 1 else "ligand",
                float(b_factor),
                float(charge) if charge is not None and np.isfinite(charge) else None,
                str(icode).strip() or None,
            )
            for index, name, element, mass, chain, molecule, b_factor, charge, icode, residue, resid, resname in zip(
                group.indices, names,
                elements if elements is not None else repeat("", size),
                masses if masses is not None else repeat(float("inf"), size),
                (str(chain or segid or "system") for chain, segid in zip(chain_ids, group.segids)),
                molecules, b_factors, charges, icodes, group.resindices, group.resids, group.resnames,
            )
        ]

        return rows if compact else [dict(zip(ATOM_FIELDS, row)) for row in rows]

    def _validate_spatial_query(self, expression, universe=None):
        """MD distance selections must never silently fall back to Cartesian."""
        spatial = re.search(
            r"\b(within|around|sphzone|sphlayer|cyzone|cylayer|point)\b", expression
        )
        if not spatial:
            return
        ts = (self.original_u if universe is None else universe).trajectory.ts
        dimensions = ts.dimensions
        if dimensions is None:
            if not self.config["static_scene"]:
                raise ValueError(
                    "Spatial trajectory selections require a valid periodic cell"
                )
            return
        lattice = ts.triclinic_dimensions
        if (
            not np.isfinite(dimensions).all()
            or np.any(dimensions[:3] <= 0)
            or lattice is None
            or not np.isfinite(lattice).all()
            or np.linalg.det(lattice) <= 1e-6
        ):
            raise ValueError("Spatial selections require a valid periodic cell")

    def _catalog(self):
        u = self.original_u
        groups = []

        def add(label, expression, indices=None):
            if indices is None:
                indices = u.select_atoms(expression, periodic=True).indices.astype(np.uint32)
            if len(indices):
                groups.append((label, expression, indices))

        # Definitions follow the GROMACS using-groups reference. Classification
        # uses recognized residue names, not inferred bonds or force-field data.
        # Retain Protein first for existing keyboard workflows.
        protein = u.select_atoms("protein")
        protein_indices = protein.indices.astype(np.uint32)
        add("Protein", "protein", protein_indices)
        add("System", "all", np.arange(len(u.atoms), dtype=np.uint32))
        names = sorted(set(str(n) for n in u.atoms.names))
        def protein_names(wanted, complement=False):
            actual = [n for n in names if n.lstrip("0123456789").upper() in wanted]
            expression = "name " + " ".join(actual) if actual else "not all"
            return "protein and " + ("not (" + expression + ")" if complement else "(" + expression + ")")
        hydrogen_names = [n for n in names if n.lstrip("0123456789").upper().startswith(("H", "D", "T"))]
        hydrogen = "name " + " ".join(hydrogen_names) if hydrogen_names else "not all"
        main = {"N", "CA", "C", "O", "O1", "O2", "OC1", "OC2", "OT", "OT1", "OT2", "OXT"}
        main_h = main | {"H", "HN", "H1", "H2", "H3", "HT1", "HT2", "HT3"}
        dummy = {"MN1", "MN2", "MCB1", "MCB2", "MCG1", "MCG2", "MCD1", "MCD2", "MCE1", "MCE2", "MNZ1", "MNZ2"}
        classes = [{"CA"}, {"N", "CA", "C"}, main, main | {"CB"}, main_h, dummy]
        class_bits = {frozenset(group): 1 << i for i, group in enumerate(classes)}
        hydrogen_bit = 1 << len(classes)
        codes = {}
        for name in names:
            normalized = name.lstrip("0123456789").upper()
            codes[name] = sum(1 << i for i, group in enumerate(classes) if normalized in group)
            if normalized.startswith(("H", "D", "T")):
                codes[name] |= hydrogen_bit
        flags = np.fromiter((codes[name] for name in protein.names), dtype=np.uint16, count=len(protein))
        def members(wanted, complement=False):
            mask = (flags & class_bits[frozenset(wanted)]) != 0
            return protein_indices[~mask if complement else mask]
        add("Protein-H", "protein and not (" + hydrogen + ")", protein_indices[(flags & hydrogen_bit) == 0])
        for label, wanted in [("C-alpha", {"CA"}), ("Backbone", {"N", "CA", "C"}),
                ("MainChain", main), ("MainChain+Cb", main | {"CB"}), ("MainChain+H", main_h)]:
            add(label, protein_names(wanted), members(wanted))
        sidechain = protein_names(main_h, True)
        side_mask = (flags & class_bits[frozenset(main_h)]) == 0
        add("SideChain", sidechain, protein_indices[side_mask])
        add("SideChain-H", "(" + sidechain + ") and not (" + hydrogen + ")", protein_indices[side_mask & ((flags & hydrogen_bit) == 0)])
        if np.any(flags & class_bits[frozenset(dummy)]):
            add("Prot-Masses", protein_names(dummy, True), members(dummy, True))
        add("Non-Protein", "not protein")
        dna = "resname DA DC DG DT DI T DA5 DC5 DG5 DT5 DA3 DC3 DG3 DT3 DAN DCN DGN DTN"
        rna = "resname A C G U I RA RC RG RU RA5 RC5 RG5 RU5 RT5 RA3 RC3 RG3 RU3 RT3 RAN RCN RGN RUN RTN AMP CMP GMP UMP"
        add("DNA", dna)
        add("RNA", rna)
        add("non-Water", "not water")
        ions = "resname ZN MG CA FE MN CO CU CU1 NI CD NA NA+ K CL CL- BR I F HG PT AU AG PB SOD POT CLA CAL Cal CES LI CS RB SR BA OH IB+"
        add("Ion", ions)
        add("Water_and_Ions", "water or (" + ions + ")")
        add("Other", "not (protein or nucleic or (" + dna + "))")

        for label, expr in [
            ("Nucleic acids", "nucleic"),
            ("Sugars", "resname " + " ".join(MOLECULE_NAMES["glycans"])),
            ("Lipids", "resname " + " ".join(MOLECULE_NAMES["lipids"])),
            ("Water", "water"),
        ]:
            add(label, expr)
        for attribute, label in [
            ("chainIDs", "Chain"),
            ("segids", "Segment"),
            ("moltypes", "Molecule type"),
        ]:
            values = getattr(u.atoms, attribute, None)
            if values is None:
                continue
            keyword = {"chainIDs": "chainID", "segids": "segid", "moltypes": "moltype"}[
                attribute
            ]
            for value in sorted(set(str(v) for v in values if str(v).strip())):
                # Selection strings are data parsed by MDAnalysis, never shell/code.
                if all(c.isalnum() or c in "_.:+-*" for c in value):
                    add(f"{label} {value}", f"{keyword} {value}")
        nonpolymer = u.select_atoms("not (protein or nucleic or (" + dna + ") or (" + rna + "))")
        for value in sorted(set(str(v) for v in nonpolymer.resnames)):
            if all(c.isalnum() or c in "_.:+-*" for c in value):
                add(f"Species {value}", f"resname {value}")
                # Keep existing Species labels while exposing the standard
                # molecule-name spelling without a second membership array.
                groups.append((value, groups[-1][1], groups[-1][2]))
        return groups

    def _completion_values(self):
        """Small topology dictionaries, computed once; no trajectory reads."""
        result = {}
        for keyword, attribute in [
            ("chainID", "chainIDs"),
            ("segid", "segids"),
            ("resname", "resnames"),
            ("name", "names"),
            ("element", "elements"),
            ("moltype", "moltypes"),
            ("type", "types"),
            ("resid", "resids"),
            ("resnum", "resnums"),
        ]:
            try:
                values = sorted(
                    {str(v) for v in set(getattr(self.original_u.atoms, attribute))}
                )
            except (AttributeError, mda.exceptions.NoDataError):
                continue
            result[keyword] = [
                v
                for v in values
                if v and len(v) <= 128 and all(c.isalnum() or c in "_.:+-*" for c in v)
            ][:4096]
        result["resnr"] = result.get("resnum", [])
        return result

    def displayed(self):
        """Visible loaded atoms; hiding never changes analysis or selection membership."""
        key = (self.selected, self.hidden_indices)
        if self._display_cache is None or any(a is not b for a, b in zip(key, self._display_cache[:2])):
            flags = ~np.isin(self.original_indices[self.selected.indices], self.hidden_indices)
            self._display_cache = (*key, self.selected[flags], flags)
        return self._display_cache[2]

    def set_visibility(self, expression, visible, target, aligned=True):
        if type(visible) is not bool or not isinstance(expression, str) or not expression.strip() or len(expression)>65536:
            raise ValueError("Use show/hide GROUP_OR_SELECTION")
        group = self.custom_groups.get(expression.removeprefix("Custom: "))
        builtin = next((g for g in self.catalog if g[0] == expression), None)
        matched = group["indices"] if group is not None else builtin[2] if builtin else self._query(expression, target)
        previous = self.hidden_indices
        self.hidden_indices = (np.setdiff1d(previous, matched) if visible else np.union1d(previous, matched)).astype(np.uint32)
        try:
            return self, self.frame(target, aligned, arrays=True)
        except Exception:
            self.hidden_indices = previous
            raise

    def _wire_map(self):
        displayed = self.displayed()
        if self.wire_selection is not displayed:
            self.wire_lookup = np.full(self.original_count, -1, dtype=np.int32)
            self.wire_lookup[self.original_indices[displayed.indices]] = np.arange(len(displayed))
            self.wire_selection = displayed
            self.layer_wire_cache.clear()
        return self.wire_lookup

    def layer_memberships(self, target):
        if not self.layer_specs:
            return []
        lookup = self._wire_map()
        result = []
        for spec in self.layer_specs:
            identifier = spec["id"]
            if not spec.get("visible", True):
                indices = []
            elif spec.get("group") in self.custom_groups:
                matched = self.custom_groups[spec["group"]]["indices"]
                wire = lookup[matched]
                indices = wire[wire >= 0].tolist()
            elif identifier in self.layer_static:
                if identifier not in self.layer_wire_cache:
                    wire = lookup[self.layer_static[identifier]]
                    self.layer_wire_cache[identifier] = wire[wire >= 0].tolist()
                indices = self.layer_wire_cache[identifier]
            else:
                matched = self._query(spec["expression"], target)
                wire = lookup[matched]
                indices = wire[wire >= 0].tolist()
            result.append(dict(id=identifier, indices=indices))
        return result

    def set_layers(self, specs, target, aligned=True):
        """Validate visual subsets transactionally, preserving loaded atoms and fit.

        Static memberships are cached; spatial expressions are evaluated for each
        displayed frame using its full original topology and periodic cell.
        """
        if not isinstance(specs, list) or len(specs) > 16:
            raise ValueError("At most 16 representation layers")
        identifiers = set()
        static = {}
        for spec in specs:
            identifier, expression = spec["id"], spec["expression"]
            if (
                not isinstance(identifier, int)
                or identifier < 1
                or identifier in identifiers
            ):
                raise ValueError("Invalid layer identifier")
            if (
                not isinstance(expression, str)
                or not expression.strip()
                or len(expression) > 65536
            ):
                raise ValueError("Use a nonempty selection up to 65536 characters")
            identifiers.add(identifier)
            if type(spec.get("visible", True)) is not bool:
                raise ValueError("Layer visibility must be on or off")
            if spec.get("group") is not None and spec["group"] not in self.custom_groups:
                raise ValueError("Material assignment references an unknown custom group")
            indices = self.custom_groups[spec["group"]]["indices"] if spec.get("group") else self._query(expression, target)
            if not re.search(
                r"\b(within|around|sphzone|sphlayer|cyzone|cylayer|point|prop)\b",
                expression,
            ):
                static[identifier] = indices
        old_specs, old_static = self.layer_specs, self.layer_static
        try:
            self.layer_specs = [
                dict(s) for s in specs
            ]
            self.layer_static = static
            self.layer_wire_cache.clear()
            frame = self.frame(target, aligned, arrays=True)
            return self, frame
        except Exception:
            self.layer_specs, self.layer_static = old_specs, old_static
            raise

    def _remember_raw(self, ts):
        if self.raw_target != ts.frame:
            self.raw_positions = ts.positions.copy()
            self.raw_dimensions = None if ts.dimensions is None else ts.dimensions.copy()
            self.raw_time = float(ts.time)
            self.raw_target = ts.frame

    def _query(self, expression, target):
        # One full decode per requested raw frame; query and display coordinates
        # have separate ownership so no-jump/alignment never leaks into prop queries.
        target = self.raw_frame(int(target))
        self._validate_spatial_query(expression)
        if self.raw_target != target:
            self._remember_raw(self.original_u.trajectory[target])
        if self.query_u is None:
            self.query_u = mda.Universe(self.original_u._topology,
                self.raw_positions[None], format=mda.coordinates.memory.MemoryReader, to_guess=())
        self.query_u.atoms.positions = self.raw_positions
        self.query_u.dimensions = self.raw_dimensions
        self._validate_spatial_query(expression, self.query_u)
        text = selection_expression(expression)
        if text not in self.parsed_queries:
            if len(self.parsed_queries) >= 256:
                self.parsed_queries.pop(next(iter(self.parsed_queries)))
            self.parsed_queries[text] = mda.core.selection.Parser.parse(text, {}, periodic=True)
        return self.parsed_queries[text].apply(self.query_u.atoms).indices.astype(np.uint32)

    def _combine(self, current, matched, mode):
        if mode == "replace":
            return matched
        if len(current) + len(matched) > self.original_count // 8 and self.original_count <= 32_000_000:
            if self._selection_mask is None:
                self._selection_mask = np.zeros(self.original_count, dtype=bool)
            self._selection_mask.fill(False)
            self._selection_mask[current] = True
            self._selection_mask[matched] = mode == "add"
            return np.flatnonzero(self._selection_mask).astype(np.uint32)
        return (np.union1d(current, matched) if mode == "add" else np.setdiff1d(current, matched)).astype(np.uint32)

    def _check_history(self, steps, groups):
        arrays = {id(g["indices"]): g["indices"] for g in groups.values()}
        arrays.update({id(step["indices"]): step["indices"] for step in steps if step.get("indices") is not None})
        size = sum(a.nbytes for a in arrays.values()) + sum(256 + len(s.get("expression", "").encode()) for s in steps)
        if len(steps) > 16384 or size > self.selection_history_limit:
            raise ValueError("Selection history exceeds its 64 MiB budget; replace the selection or reduce groups")

    @staticmethod
    def _compact_steps(steps):
        out = []
        for step in steps:
            if (out and step.get("group") is not None and out[-1].get("group") == step["group"]
                    and step["mode"] != "replace" and out[-1]["mode"] != "replace"):
                out[-1] = step
            else:
                out.append(step)
        return out

    def update_frame(self, target, aligned=True, arrays=False):
        """Replay selection operations with only opted-in group memberships updated."""
        groups = {name: dict(group) for name, group in self.custom_groups.items()}
        changed = False
        for group in groups.values():
            if group["recompute"]:
                indices = self._query(group["expression"], target)
                changed |= not np.array_equal(indices, group["indices"])
                group["indices"] = indices
        if not changed:
            return self, self.frame(target, aligned, arrays=arrays), False
        self._check_history(self.selection_steps, groups)
        indices = np.array([], dtype=np.uint32)
        for step in self.selection_steps:
            matched = (groups[step["group"]]["indices"]
                       if step.get("group") is not None else step["indices"])
            indices = self._combine(indices, matched, step["mode"])
        current = self.original_indices[self.selected.indices]
        if not np.array_equal(indices, current):
            text = self.selection_text
            candidate, frame = self.reselect(text, "replace", target, aligned, _record=False, _indices=indices)
            candidate.selection_text = text
        else:
            candidate, frame = self, self.frame(target, aligned, arrays=arrays)
        candidate.custom_groups = groups
        return candidate, frame, True

    def edit_group(self, expression, name, source, duplicate, recompute, target, aligned=True):
        if not isinstance(expression,str) or not expression.strip() or len(expression)>65536:
            raise ValueError("Enter a selection expression up to 65536 characters")
        if not isinstance(name,str) or not name.strip() or len(name.encode())>256 or any(ord(c)<32 for c in name):
            raise ValueError("Enter a group name up to 256 bytes")
        name=name.strip()
        if source is not None and source not in self.custom_groups:
            raise ValueError("Source group no longer exists")
        if not duplicate and source is None:
            raise ValueError("Built-in groups are fixed; duplicate one to edit it")
        if name in self.custom_groups and (duplicate or name!=source):
            raise ValueError("A custom group with this name already exists")
        if duplicate and len(self.custom_groups)>=128:
            raise ValueError("At most 128 custom groups per session")
        if type(recompute) is not bool:
            raise ValueError("Recompute must be on or off")
        old=self.custom_groups.get(source)
        # Preserve a frozen snapshot exactly when copying or renaming without expression changes.
        matched=old["indices"] if old is not None and expression==old["expression"] else self._query(expression,target)
        groups=self.custom_groups.copy()
        if not duplicate: del groups[source]
        groups[name]=dict(expression=expression,indices=matched,recompute=recompute)
        steps=[dict(step) for step in self.selection_steps]
        if not duplicate:
            for step in steps:
                if step.get("group")==source:
                    step["group"]=name
                    step["expression"]=expression
        self._check_history(steps,groups)
        candidate=self
        if not duplicate and any(step.get("group")==name for step in steps):
            indices=np.array([],dtype=np.uint32)
            for step in steps:
                indices=self._combine(indices,groups[step["group"]]["indices"] if step.get("group") is not None else step["indices"],step["mode"])
            candidate,frame=self.reselect(self.selection_text,"replace",target,aligned,_record=False,_indices=indices)
        else:
            frame=self.frame(target,aligned,arrays=True)
        candidate.custom_groups=groups
        candidate.selection_steps=steps
        return candidate,frame

    def reselect(self, expression, mode, target, aligned=True, name=None,
                 recompute=None, _record=True, _indices=None):
        if recompute is not None and not isinstance(recompute, bool):
            raise ValueError("Recompute must be on or off")
        if mode == "recompute":
            if name not in self.custom_groups or recompute is None:
                raise ValueError("Choose a custom group to change recomputation")
            previous = self.custom_groups
            self.custom_groups = {key: dict(value) for key, value in previous.items()}
            self.custom_groups[name]["recompute"] = recompute
            try:
                candidate, frame, _ = self.update_frame(target, aligned, arrays=True)
                return candidate, frame
            except Exception:
                self.custom_groups = previous
                raise
        if mode not in ("replace", "add", "remove", "toggle"):
            raise ValueError("Unknown selection mode")
        if _indices is None and len(expression) > 65536:
            raise ValueError("Selection is too long")
        if name is not None:
            if (
                not isinstance(name, str)
                or len(name.encode()) > 256
                or any(ord(c) < 32 for c in name)
            ):
                raise ValueError(
                    "Use a group name up to 256 bytes, without control characters"
                )
            name = name.strip() or expression.strip()
            if name not in self.custom_groups and len(self.custom_groups) >= 128:
                raise ValueError("At most 128 custom groups per session")
        u = self.original_u
        existing = name is not None and name in self.custom_groups and mode == "toggle"
        matched = (np.asarray(_indices, dtype=np.uint32) if _indices is not None else
                   self.custom_groups[name]["indices"] if existing else self._query(expression, target))
        current = self.original_indices[self.selected.indices]
        if mode == "toggle":
            mode = "remove" if np.isin(matched, current).all() else "add"
        indices = self._combine(current, matched, mode)
        indices = np.asarray(indices, dtype=np.intp)
        groups = self.custom_groups.copy()
        if name is not None and not existing:
            groups[name] = dict(expression=expression, indices=matched.copy(),
                                recompute=bool(recompute))
        steps = self.selection_steps.copy() or [dict(mode="replace", group=None, indices=current.copy(), expression=self.selection_text)]
        if _record:
            if mode == "replace":
                steps = []
            steps.append(dict(mode=mode, group=name, indices=None if name is not None else matched.astype(np.uint32), expression=expression))
            steps = self._compact_steps(steps)
            self._check_history(steps, groups)
        lookup = np.full(self.original_count, -1, dtype=np.int32)
        lookup[self.original_indices] = np.arange(len(self.original_indices))
        reconstructed = np.ones(self.original_count, dtype=bool)
        if self.pbc != "none":
            reconstructed.fill(False)
            for fragment in self.fragments:
                reconstructed[self.original_indices[fragment.indices]] = True
        if np.all(lookup[indices] >= 0) and np.all(reconstructed[indices]):
            old = (
                self.selected,
                self.atom_records,
                self.selection_text,
                self.ions,
                self.ion_reference,
            )
            try:
                self.selected = self.u.atoms[lookup[indices]]
                self.atom_records = self._atom_metadata(u.atoms[indices], original=True, compact=True)
                self.selection_text = expression
                if self.ion_candidates is not None:
                    self.ions = self.ion_candidates - self.selected
                if (
                    self.config["ions_around"] is None
                    and self.ion_reference is not None
                ):
                    self.ion_reference = self.selected
                frame = self.frame(target, aligned, arrays=True)
                if _record:
                    self.custom_groups = groups
                    self.selection_steps = steps
                return self, frame
            except Exception:
                (
                    self.selected,
                    self.atom_records,
                    self.selection_text,
                    self.ions,
                    self.ion_reference,
                ) = old
                raise
        # Expanding beyond a cached subset is transactional: reconstruct from
        # frame zero with the SAME origin, fit reference and initial image anchor.
        # Once runtime selection expands, share immutable topology and stream
        # the full input. Never build a new whole-trajectory cache per expansion.
        config = dict(self.config, water_cache=False)
        candidate = Reader(selection=expression, origin=self.origin,
                           reference=self.reference, _source=self, _indices=indices, **config)
        candidate.selection_text = expression
        candidate.hidden_indices = self.hidden_indices.copy()
        candidate.layer_specs = self.layer_specs.copy()
        candidate.layer_static = self.layer_static.copy()
        candidate.completion_values = self.completion_values
        frame = candidate.frame(target, aligned, arrays=True)
        candidate.custom_groups = groups if _record else self.custom_groups.copy()
        candidate.selection_steps = steps if _record else self.selection_steps.copy()
        return candidate, frame

    def topology_identity(self):
        """Identity/order gate; paths and display subsets are not identities."""
        u = self.original_u
        fields = [u.atoms.names.tolist(), u.atoms.resnames.tolist(),
                  u.atoms.resids.tolist(), u.atoms.segids.tolist()]
        for attribute in ("chainIDs", "molnums"):
            try:
                fields.append(getattr(u.atoms, attribute).tolist())
            except (AttributeError, mda.exceptions.NoDataError):
                fields.append(None)
        try:
            fields.append(u.bonds.indices.tolist())
        except (AttributeError, mda.exceptions.NoDataError):
            fields.append([])
        return hashlib.sha256(json.dumps(fields, separators=(",", ":")).encode()).hexdigest()

    def capture_state(self):
        # Check a conservative serialized bound before converting shared arrays
        # into independent Python lists (copies of large groups can otherwise
        # multiply the transient object graph even with a small runtime history).
        arrays = [self.original_indices[self.selected.indices], self.hidden_indices]
        arrays += [g["indices"] for g in self.custom_groups.values()]
        arrays += [s["indices"] for s in self.selection_steps if s.get("indices") is not None]
        arrays += list(self.layer_static.values())
        estimate = sum(a.size for a in arrays) * (len(str(max(0, self.original_count - 1))) + 2)
        estimate += (0 if self.reference is None else self.reference.size * 26)
        estimate += sum(len(g["expression"].encode()) + len(name.encode()) + 256 for name,g in self.custom_groups.items())
        estimate += sum(len(s.get("expression", "").encode()) + 256 for s in self.selection_steps)
        estimate += sum(len(s["expression"].encode()) + 256 for s in self.layer_specs) + 4096
        if estimate > 64 * 1024 * 1024:
            raise ValueError("View state exceeds its 64 MiB serialization budget; reduce groups or selections")
        return dict(
            hidden_indices=self.hidden_indices.tolist(),
            version=1, identity=self.topology_identity(), config=dict(self.config, topology=None, trajectory=None),
            frame=self.logical_current, selection_text=self.selection_text,
            indices=self.original_indices[self.selected.indices].tolist(),
            origin=None if self.origin is None else self.origin.tolist(),
            reference=None if self.reference is None else self.reference.tolist(),
            custom_groups={name: dict(group, indices=group["indices"].tolist())
                           for name, group in self.custom_groups.items()},
            selection_steps=[dict(step, indices=None if step["indices"] is None else step["indices"].tolist())
                             for step in self.selection_steps],
            layer_specs=self.layer_specs,
            layer_static={str(key): value.tolist() for key, value in self.layer_static.items()},
        )

    atom_fields=ATOM_FIELDS

    def configure(self, updates, target, aligned=True):
        types = dict(pbc=str, fit=(str,type(None)), image_reference=(str,type(None)),
                     group_a=(str,type(None)), group_b=(str,type(None)), cutoff=(int,float),
                     ions_cutoff=(int,float,type(None)), ions_around=(str,type(None)),
                     water_cache=bool, load_stride=int)
        if not isinstance(updates,dict) or not updates or set(updates)-set(types):
            raise ValueError("Unknown or empty reader configuration")
        for key,value in updates.items():
            if not isinstance(value,types[key]) or (type(value) is bool and key!='water_cache'):
                raise ValueError(f"Invalid type for {key}")
        for key in ('fit','image_reference','group_a','group_b','ions_around'):
            if key in updates and isinstance(updates[key],str) and (not updates[key].strip() or len(updates[key])>65536):
                raise ValueError(f"{key} requires a nonempty expression up to 65536 characters, or null")
        if updates.get('pbc',self.pbc) not in ('none','whole','continuous'):
            raise ValueError("PBC must be none, whole or continuous")
        if updates.get('load_stride',1)<1:
            raise ValueError("Load stride must be positive")
        state=self.capture_state()
        state['config'].update(updates)
        if 'load_stride' in updates:
            state['config']['trajectory_steps']=[updates['load_stride']]*len(self.parts)
        if any(k in updates for k in ('fit','pbc','image_reference')):
            state['reference']=None
            state['origin']=None
        return self.restore_state(state,target=target,aligned=aligned)

    def restore_state(self, state, settings=False, target=None, aligned=True, trajectory_override=None, cancel=None, trajectory_steps=None):
        """Construct a replacement before committing; state files contain data only."""
        if state.get("version") != 1:
            raise ValueError("Unsupported reader state version")
        if not settings and state.get("identity") != self.topology_identity():
            raise ValueError("Topology atom identities/order differ; use Apply settings to re-evaluate expressions")
        target = int(self.logical_current if settings else state["frame"]) if target is None else int(target)
        if target < 0:
            raise ValueError("Saved frame is outside this trajectory")
        config = self.config.copy() if settings else dict(state["config"])
        config.setdefault("load_stride", 1)
        config.setdefault("trajectory_steps", None)
        # Never follow a saved worker path when applying to an already loaded scene.
        config["topology"] = self.config["topology"]
        config["trajectory"] = self.config["trajectory"] if trajectory_override is None else trajectory_override
        if trajectory_override is not None:
            config["static_scene"] = False
            config["trajectory_steps"] = trajectory_steps
        if set(config) != set(self.config):
            raise ValueError("Invalid saved trajectory configuration")
        def indices(value):
            if not isinstance(value, list) or any(type(i) is not int or i < 0 or i >= self.original_count for i in value):
                raise ValueError("Saved atom index outside topology")
            result = np.asarray(value, dtype=np.intp)
            if len(np.unique(result)) != len(result):
                raise ValueError("Duplicate saved atom indices")
            return result
        groups = {}
        if len(state["custom_groups"]) > 128 or len(state["selection_steps"]) > 16384:
            raise ValueError("Saved selection state exceeds limits")
        for name, group in state["custom_groups"].items():
            expression = group["expression"]
            if not isinstance(name, str) or len(name.encode()) > 256 or any(ord(c) < 32 for c in name):
                raise ValueError("Invalid saved group name")
            if not isinstance(expression, str) or not expression.strip() or len(expression) > 65536:
                raise ValueError("Invalid saved group expression")
            if type(group["recompute"]) is not bool:
                raise ValueError("Invalid saved recompute flag")
            groups[name] = dict(expression=expression, recompute=group["recompute"],
                                indices=self._query(expression, target) if settings else indices(group["indices"]))
        steps = []
        for step in state["selection_steps"]:
            if step["mode"] not in ("replace", "add", "remove"):
                raise ValueError("Invalid saved selection operation")
            group = step.get("group")
            if group is not None and group not in groups:
                raise ValueError("Unknown saved selection group")
            expression = step.get("expression")
            # Version-1 files with redundant named-group snapshots stay readable.
            if group is not None:
                if step.get("indices") is not None:
                    indices(step["indices"])
                matched = None
            else:
                matched = self._query(expression, target) if settings else indices(step["indices"]).astype(np.uint32)
            steps.append(dict(mode=step["mode"], group=group, expression=expression, indices=matched))
        steps = self._compact_steps(steps)
        self._check_history(steps, groups)
        selected = indices(state["indices"]) if not settings else np.array([], dtype=np.intp)
        if settings:
            if not steps:
                selected = self._query(state["selection_text"], target)
            for step in steps:
                matched = groups[step["group"]]["indices"] if step["group"] is not None else step["indices"]
                selected = self._combine(selected, matched, step["mode"])
        selection = state["selection_text"]
        if not isinstance(selection,str) or len(selection)>65536:
            raise ValueError("Invalid saved selection expression")
        origin = self.origin if settings else state["origin"]
        reference = self.reference if settings else state["reference"]
        origin = None if origin is None else np.asarray(origin, dtype=np.float64)
        reference = None if reference is None else np.asarray(reference, dtype=np.float64)
        if origin is not None and (origin.shape != (3,) or not np.isfinite(origin).all()):
            raise ValueError("Invalid saved origin")
        if reference is not None and (reference.ndim != 2 or reference.shape[1] != 3 or not np.isfinite(reference).all()):
            raise ValueError("Invalid saved alignment reference")
        candidate = Reader(selection=selection if len(selected) else "all", origin=origin, reference=reference, _source=self, _indices=selected if len(selected) else None, _cancel=cancel, **config)
        if candidate.fit is not None and reference is not None and reference.shape != (len(candidate.fit), 3):
            raise ValueError("Saved alignment reference does not match fit atoms")
        if not len(selected):
            candidate, _ = candidate.reselect("not all", "replace", target, aligned)
        candidate.hidden_indices = indices(state.get("hidden_indices", [])) if not settings else np.array([], dtype=np.uint32)
        candidate.custom_groups = groups
        candidate.selection_steps = steps
        candidate.selection_text = state["selection_text"]
        candidate, frame = candidate.set_layers(state["layer_specs"], target, aligned)
        if not settings:
            candidate.layer_static = {int(key): indices(value) for key, value in state["layer_static"].items()}
            frame = candidate.frame(target, aligned, arrays=True)
        return candidate, frame

    def _selected_bonds(self):
        bonds = self._bonds_for(self.original_u)
        if not len(bonds):
            return []
        lookup = np.full(self.original_count, -1, dtype=np.intp)
        displayed = self.displayed()
        lookup[self.original_indices[displayed.indices]] = np.arange(len(displayed))
        mapped = lookup[bonds]
        return mapped[(mapped>=0).all(axis=1)].tolist()

    def metadata(self, compact=False):
        selected_mask = np.zeros(self.original_count, dtype=bool)
        selected_mask[self.original_indices[self.selected.indices]] = True
        visible_mask = np.zeros(self.original_count, dtype=bool)
        visible_mask[self.original_indices[self.displayed().indices]] = True
        records = self.atom_records if not len(self.hidden_indices) else [row for row, keep in zip(self.atom_records, self._display_cache[3]) if keep]
        custom = [
            (
                f"Custom: {name}",
                group["expression"],
                group["indices"],
            )
            for name, group in self.custom_groups.items()
        ]
        return dict(
            type="topology",
            protocol=1,
            config={k:v for k,v in self.config.items() if k not in ('topology','trajectory')},
            units="angstrom",
            time_units="ps",
            name=self.original_name,
            atom_count=self.original_count,
            loaded_atoms=len(self.selected),
            hidden_atoms=len(self.selected)-len(self.displayed()),
            decoded_atoms=len(self.u.atoms),
            pbc_kernel=("rust" if self.forest.native_calls else "numpy") if self.forest is not None else "none",
            water_cache=self.cache_path,
            water_cache_files=self.cache_paths,
            frames=self.frame_count,
            trajectories=[] if self.config["static_scene"] else self.sampled_parts,
            atoms=records if compact else [dict(zip(ATOM_FIELDS, row)) for row in records],
            pbc=self.pbc,
            alignment=self.fit is not None,
            mapping="XTC order equals supplied full topology order; XTC has no atom identities",
            segments=self.original_segments,
            selection=self.selection_text,
            completion_values=self.completion_values,
            bonds=self._selected_bonds(),
            catalog=[
                dict(
                    label=g[0],
                    expression=g[1],
                    custom=g[0].startswith("Custom: "),
                    recompute=self.custom_groups[g[0][8:]]["recompute"] if g[0].startswith("Custom: ") else False,
                    visible=int(visible_mask[g[2]].sum()),
                    count=len(g[2]),
                    selected=int(selected_mask[g[2]].sum()),
                )
                for g in custom + self.catalog
            ],
        )

    def _whole(self, ts):
        if ts.dimensions is None or not np.isfinite(ts.dimensions).all():
            raise ValueError(
                "Missing or invalid periodic box; use --pbc none explicitly"
            )
        box = ts.triclinic_dimensions.astype(np.float64)
        if np.linalg.det(box) <= 1e-6:
            raise ValueError("Singular periodic box")
        inverse = np.linalg.inv(box)
        centers = (
            self.forest.whole(ts.dimensions) @ inverse
            if self.forest
            else np.empty((0, 3))
        )
        if self.pbc == "continuous" and self.previous is not None:
            # Fractional-coordinate no-jump (triclinic and variable boxes).
            # Evaluate EVERY saved frame, including frames skipped by the UI.
            shifts = -np.round(centers - self.previous)
            if self.forest:
                self.forest.atoms.positions += (shifts @ box)[self.forest.group]
            centers += shifts
        elif ts.frame == 0 and self.image is not None:
            image_indices = set(self.image.indices.tolist())
            anchor = self.image.positions.copy()
            for k, fragment in enumerate(self.fragments):
                if image_indices.intersection(fragment.indices.tolist()):
                    continue
                _, i, j = closest_pair(fragment.positions, anchor, ts.dimensions)
                delta = fragment.positions[i] - anchor[j]
                shift = minimize_vectors(delta[None, :], ts.dimensions)[0] - delta
                fragment.positions += shift
                centers[k] += shift @ inverse
        self.previous = centers

    def raw_frame(self, target):
        if not 0 <= target < self.frame_count:
            raise ValueError("Frame out of range")
        part = self.sampled_parts[bisect.bisect_right(self.sampled_starts, target) - 1]
        return part["raw_start"] + (target - part["start"]) * part["load_stride"]

    def frame(self, target, aligned=True, arrays=False):
        logical_target = int(target)
        target = self.raw_frame(logical_target)

        if self.pbc == "continuous":
            # Restore a preceding checkpoint on backward/repeated seeks, then
            # replay. Results are independent of seek order; coordinates remain
            # bounded to one frame in memory. Re-reading strips old transforms.
            start = self.part_starts[max(0, bisect.bisect_right(self.part_starts, target)-1)]
            if self.current < start:
                self.current = start - 1
                self.previous = None
            known = self.history.get(target)
            if known is not None:
                # Reconstruct this raw frame directly into its recorded periodic
                # image; no replay of the previous 100-frame checkpoint block.
                self.previous = known.copy()
                self.current = target - 1
            elif target <= self.current:
                available = [i for i in self.checkpoints if i < target]
                base = max(available, default=-1)
                self.previous = self.checkpoints[base].copy() if base >= 0 else None
                self.current = base
            for index in range(self.current + 1, target + 1):
                ts = self.u.trajectory[index]
                if self.u is self.original_u and self.query_u is not None and index == target:
                    self._remember_raw(ts)
                if index in self.part_starts[1:]:
                    self.previous = None  # Each file starts its own continuous-PBC history.
                self._whole(ts)
                self.current = index
                # Count entry overhead too: zero-fragment states have nbytes=0.
                state_bytes = self.previous.nbytes + 256
                if state_bytes <= self.history_limit:
                    self.history[index] = self.previous.copy()
                    self.history.move_to_end(index)
                while len(self.history) * state_bytes > self.history_limit:
                    self.history.popitem(last=False)
                if index % 100 == 0:
                    # Bound index memory even for millions of fragments/frames.
                    if state_bytes <= self.checkpoint_limit:
                        self.checkpoints[index] = self.previous.copy()
                        while (
                            len(self.checkpoints) * state_bytes > self.checkpoint_limit
                        ):
                            candidates = [
                                k for k in self.checkpoints if k != 0
                            ] or list(self.checkpoints)
                            del self.checkpoints[min(candidates)]
        else:
            ts = self.u.trajectory[target]
            if self.u is self.original_u and self.query_u is not None:
                self._remember_raw(ts)
            self.previous = None
            if self.pbc == "whole":
                self._whole(ts)
            self.current = target
        ts = self.u.trajectory.ts
        if not np.isfinite(ts.positions).all():
            raise ValueError("Non-finite trajectory coordinates")
        coords = self.displayed().positions.astype(np.float64)
        if self.origin is None:
            self.origin = self.selected.positions.astype(np.float64).mean(axis=0)
        if self.fit is not None and self.reference is None:
            self.reference = self.fit.positions.astype(np.float64) - self.origin
            rotation(self.reference, self.reference)
        coords -= self.origin
        transform = None
        if self.fit is not None and aligned:
            mobile = self.fit.positions.astype(np.float64) - self.origin
            transform = (
                mobile.mean(axis=0),
                rotation(mobile, self.reference),
                self.reference.mean(axis=0),
            )
            coords = (coords - transform[0]) @ transform[1] + transform[2]
        display_box = None
        if ts.dimensions is not None:
            lattice = ts.triclinic_dimensions
            if (
                lattice is not None
                and np.isfinite(lattice).all()
                and np.linalg.det(lattice) > 1e-6
            ):
                corners = np.array(
                    [[i, j, k] for i in (0, 1) for j in (0, 1) for k in (0, 1)],
                    dtype=np.float64,
                ) @ lattice.astype(np.float64)
                corners -= self.origin
                if transform is not None:
                    corners = (corners - transform[0]) @ transform[1] + transform[2]
                display_box = corners.tolist()
        nearby_ions = []
        if self.ions is not None and len(self.ions):
            reference = self.ion_reference.positions
            box = ts.dimensions
            nearest = {}
            for start, column, ions, refs in pair_blocks(
                self.ions.positions, reference
            ):
                pairs, distances = capped_distance(
                    ions,
                    refs,
                    max_cutoff=self.ions_cutoff,
                    box=box,
                    return_distances=True,
                )
                if not len(distances):
                    continue
                minima = np.full(len(ions), np.inf)
                np.minimum.at(minima, pairs[:, 0], distances)
                candidates = np.flatnonzero(distances == minima[pairs[:, 0]])
                _, first = np.unique(pairs[candidates, 0], return_index=True)
                for pair in candidates[first]:
                    i, j = int(pairs[pair, 0]) + start, int(pairs[pair, 1]) + column
                    value = (float(distances[pair]), j)
                    if i not in nearest or value < nearest[i]:
                        nearest[i] = value
            for i, (_, j) in sorted(nearest.items()):
                atom = self.ions[i]
                if self.original_indices[atom.index] in self.hidden_indices:
                    continue
                delta = atom.position - reference[j]
                if box is not None:
                    delta = minimize_vectors(delta[None, :], box)[0]
                position = (reference[j] + delta).astype(np.float64) - self.origin
                if transform is not None:
                    position = (position - transform[0]) @ transform[1] + transform[2]
                nearby_ions.append(
                    dict(
                        index=int(self.original_indices[atom.index]),
                        name=atom.name,
                        element=str(getattr(atom, "element", "") or atom.name),
                        resname=atom.resname,
                        resid=int(atom.resid),
                        position=position.tolist(),
                    )
                )
        metrics = None
        if self.a is not None:
            box = ts.dimensions
            if box is None:
                raise ValueError("Contact metrics require a periodic box")
            a, b = self.a.positions, self.b.positions
            count, minimum = 0, float("inf")
            # Bound returned pair arrays for very large groups. Nearby-pair
            # distances already contain the global minimum whenever contacts
            # exist, so never compute a second full pair-distance matrix.
            for _, _, aa, bb in pair_blocks(a, b):
                pairs, distances = capped_distance(
                    aa, bb, max_cutoff=self.cutoff, box=box, return_distances=True
                )
                count += len(pairs)
                if len(distances):
                    minimum = min(minimum, float(distances.min()))
            if not count:
                minimum, _, _ = closest_pair(a, b, box)
            metrics = dict(
                pairs=int(count), cutoff_angstrom=self.cutoff, minimum_angstrom=minimum
            )
        self.logical_current = logical_target
        part = self.parts[max(0, bisect.bisect_right(self.part_starts, target) - 1)]
        return dict(
            type="frame",
            source=part["path"], source_frame=target - part["start"],
            frame=logical_target,
            time_ps=float(ts.time),
            box=ts.dimensions.tolist() if ts.dimensions is not None else None,
            positions=coords if arrays else coords.tolist(),
            metrics=metrics,
            ions=nearby_ions,
            display_box=display_box,
            layer_masks=self.layer_memberships(logical_target),
            aligned=self.fit is not None and aligned,
        )


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("topology")
    parser.add_argument("trajectory")
    parser.add_argument("--append-trajectory", action="append", default=[])
    parser.add_argument("--load-stride", type=int, default=1)
    parser.add_argument("--trajectory-steps", type=json.loads)
    parser.add_argument("--cancel-file")
    parser.add_argument("--validate-all", action="store_true")
    parser.add_argument("--binary", action="store_true")
    parser.add_argument("--origin", type=json.loads)
    parser.add_argument("--native-chains", action="store_true")
    parser.add_argument("--cache-workspace")
    parser.add_argument("--initial-frame", type=int)
    parser.add_argument("--ions-cutoff", type=float)
    parser.add_argument("--ions-around")
    parser.add_argument("--no-water-cache", action="store_true")
    parser.add_argument("--select", default="protein or nucleic")
    parser.add_argument("--fit")
    parser.add_argument(
        "--pbc", choices=("continuous", "whole", "none"), default="continuous"
    )
    parser.add_argument("--group-a")
    parser.add_argument("--group-b")
    parser.add_argument("--cutoff", type=float, default=4.5)
    parser.add_argument("--image-reference")
    args = parser.parse_args()
    with contextlib.ExitStack() as resources:
        trajectory = args.trajectory
        if trajectory == "-" and Path(args.topology).suffix.lower() != ".tpr":
            trajectory = args.topology
        elif trajectory == "-":
            directory = resources.enter_context(
                tempfile.TemporaryDirectory(prefix="trajcli-tpr-")
            )
            trajectory = str(Path(directory) / "topology.pdb")
            gmx = os.environ.get("TRAJCLI_GMX", os.environ.get("PROTEINVIEW_GMX")) or shutil.which("gmx")
            if not gmx:
                candidate = Path.home() / "software/gromacs-2026.3/bin/gmx"
                if candidate.is_file():
                    gmx = str(candidate)
            if not gmx:
                raise ValueError(
                    "Static TPR requires GROMACS: activate it or set TRAJCLI_GMX"
                )
            subprocess.run(
                [gmx, "editconf", "-f", args.topology, "-o", trajectory],
                stdin=subprocess.DEVNULL,
                stdout=sys.stderr,
                check=True,
            )
        paths = resolve_trajectories([trajectory, *args.append_trajectory]) if args.trajectory != "-" else [trajectory]
        reader = Reader(
            args.topology,
            paths if len(paths) > 1 else paths[0],
            args.select,
            args.fit,
            args.pbc,
            args.group_a,
            args.group_b,
            args.cutoff,
            args.image_reference,
            water_cache=not args.no_water_cache,
            ions_cutoff=args.ions_cutoff,
            ions_around=args.ions_around,
            origin=args.origin,
            native_chains=args.native_chains,
            static_scene=args.trajectory == "-",
            _cancel=args.cancel_file,
            load_stride=args.load_stride,
            trajectory_steps=args.trajectory_steps,
            defer_cache=args.binary and not args.validate_all,
        )
        if args.validate_all:
            total=reader.frame_count;last_progress=0.0
            loading_progress(0,total)
            for i in range(total):
                ts = reader.u.trajectory[reader.raw_frame(i)]
                check_cancel(args.cancel_file)
                if not np.isfinite(ts.positions).all():raise ValueError(f"Non-finite coordinates in frame {i+1}")
                if time.monotonic()-last_progress>.1 or i+1==total:
                    loading_progress(i+1,total);last_progress=time.monotonic()
        reader.cancel=None
        serve(reader, args.binary, args.initial_frame, args.cache_workspace)


class CacheCancellation:
    def __init__(self, workspace):
        self.event = threading.Event()
        self.path = Path(workspace) / "cancel" if workspace else None
        self.journal = str(Path(workspace) / "partials.jsonl") if workspace else None
    def is_set(self):
        return self.event.is_set() or bool(self.path and self.path.exists())
    def set(self):
        self.event.set()


def serve(reader, binary=False, initial=None, workspace=None):
    stop = CacheCancellation(workspace)
    try:
        _serve(reader, binary, initial, stop)
    finally:
        stop.set()
        # The writer checks cancellation between frames and while acquiring locks.
        for thread in threading.enumerate():
            if thread.name == "trajcli-cache":
                thread.join()


def _serve(reader, binary, initial, stop):
    emit(reader.metadata(compact=binary))
    last_masks = None
    cache_started = False
    import itertools
    lines = sys.stdin if initial is None else itertools.chain([json.dumps({"frame": initial})], sys.stdin)
    for line in lines:
        request = json.loads(line)
        if request.get("shutdown"):
            break
        try:
            cache_activated = reader.activate_pending_cache()
            history_before = None
            history_error = None
            history_change = any(key in request for key in ("selection", "visibility", "layers", "restore_state", "configure"))
            if history_change:
                try:
                    history_before = reader.capture_state()
                except ValueError as error:
                    history_error = str(error)
            if "append_trajectories" in request:
                try:
                    reader, frame = reader.append_trajectories(request["append_trajectories"], request["frame"], request.get("aligned", True), request.get("cancel"), request.get("load_stride", 1))
                except InterruptedError:
                    frame = reader.frame(request["frame"], request.get("aligned", True), arrays=binary)
                frame["membership_update"] = True
                emit(reader.metadata(compact=binary))
            elif "capture_state" in request:
                frame = reader.frame(request["frame"], request.get("aligned", True), arrays=binary)
                frame["reader_state"] = reader.capture_state()
            elif "property" in request:
                namespace={}
                exec(PROPERTY_CODE,namespace)
                result=namespace['calculate'](reader,request['property'],request['frame'])
                frame=reader.frame(request['frame'],request.get('aligned',True),arrays=binary)
                frame['property']=result
            elif "configure" in request:
                reader,frame=reader.configure(request["configure"],request["frame"],request.get("aligned",True))
                frame["membership_update"]=True
                emit(reader.metadata(compact=binary))
            elif "restore_state" in request:
                reader, frame = reader.restore_state(request["restore_state"], request.get("settings", False),
                                                      request["frame"], request.get("aligned", True))
                frame["restored_state"] = True
                frame["membership_update"] = True
                emit(reader.metadata(compact=binary))
            elif "layers" in request:
                reader, frame = reader.set_layers(request["layers"], request["frame"], request.get("aligned", True))
                emit(reader.metadata(compact=binary))
            elif "visibility" in request:
                reader, frame = reader.set_visibility(request["visibility"], request["visible"], request["frame"], request.get("aligned", True))
                frame["membership_update"] = True
                emit(reader.metadata(compact=binary))
            elif "selection" in request:
                if request.get("mode") in ("duplicate","edit"):
                    updated,frame=reader.edit_group(request["selection"],request.get("name"),request.get("source"),request["mode"]=="duplicate",request.get("recompute",False),request["frame"],request.get("aligned",True))
                else:
                    updated, frame = reader.reselect(
                    request["selection"],
                    request.get("mode", "replace"),
                    request["frame"],
                    request.get("aligned", True),
                    request.get("name"),
                    request.get("recompute"),
                )
                reader = updated
                emit(reader.metadata(compact=binary))
            else:
                reader, frame, changed = reader.update_frame(
                    request["frame"], request.get("aligned", True), arrays=binary
                )
                if changed:
                    frame["membership_update"] = True
                    emit(reader.metadata(compact=binary))
            if history_change:
                try:
                    history_after = reader.capture_state()
                    if history_error is None:
                        frame["history_before"] = history_before
                        frame["history_after"] = history_after
                except ValueError as error:
                    history_error = str(error)
                if history_error is not None:
                    frame["history_error"] = history_error
            frame["aligned"]=bool(request.get("aligned",True) and reader.fit is not None)
            if cache_activated:
                frame["cache_update"] = dict(decoded_atoms=len(reader.u.atoms), water_cache=reader.cache_path)
            masks = frame["layer_masks"]
            frame["layer_masks_changed"] = masks != last_masks or request.get("restore_state") is not None or "selection" in request or "visibility" in request or "layers" in request
            if not frame["layer_masks_changed"]:
                frame["layer_masks"] = []
            last_masks = masks
            if binary:
                positions = np.ascontiguousarray(frame.pop("positions"), dtype="<f4")
                frame.update(type="frame_binary", count=len(positions))
                emit(frame)
                if positions.size:
                    sys.stdout.buffer.write(memoryview(positions).cast("B"))
                sys.stdout.buffer.flush()
            else:
                if isinstance(frame["positions"], np.ndarray):
                    frame["positions"] = frame["positions"].tolist()
                emit(frame)
            if not cache_started and reader.pending_cache is not None:
                cache_started = True
                threading.Thread(target=reader.prepare_pending_cache, args=(stop,),
                                 name="trajcli-cache", daemon=True).start()
        except Exception as error:
            emit(dict(type="error", error=str(error)))


if __name__ == "__main__":
    try:
        main()
    except BrokenPipeError:
        pass
    except Exception as error:
        emit(dict(type="error", error=str(error)))
        sys.exit(1)
