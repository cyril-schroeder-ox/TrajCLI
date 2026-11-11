#!/usr/bin/env python3
"""Compare reader CPU, latency and transient allocation beside trajectory data.

Developer diagnostic: needs the viewer's MDAnalysis/NumPy environment. No
coordinates are written. The baseline is a saved trajectory_reader.py; input
helpers are imported from this checkout. No source files or caches are removed.
"""
import argparse
import importlib.util
import json
from pathlib import Path
import statistics
import sys
import time
import tracemalloc

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def measure(function, iterations):
    wall, cpu = [], []
    for _ in range(iterations):
        start, cpu_start = time.perf_counter(), time.process_time()
        function()
        cpu.append((time.process_time() - cpu_start) * 1000)
        wall.append((time.perf_counter() - start) * 1000)
    tracemalloc.start()
    function()
    peak = tracemalloc.get_traced_memory()[1]
    tracemalloc.stop()
    return dict(median_ms=statistics.median(wall), median_cpu_ms=statistics.median(cpu),
                peak_traced_bytes=peak, samples_ms=wall)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline-reader", type=Path, required=True)
    parser.add_argument("--topology", required=True)
    parser.add_argument("--trajectory", required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--iterations", type=int, default=21)
    parser.add_argument("--frames", type=int, default=40)
    parser.add_argument("--allow-added-groups", action="store_true",
                        help="Verify unchanged existing groups and exact expression memberships for intentionally added groups")
    args = parser.parse_args()
    if args.iterations < 5 or args.frames < 2:
        parser.error("Use at least five component iterations and two frames")
    modules = [load("baseline_reader", args.baseline_reader),
               load("candidate_reader", ROOT / "src/trajectory_reader.py")]
    readers, setup = [], []
    for module in modules:
        start = time.perf_counter()
        readers.append(module.Reader(args.topology, args.trajectory, water_cache=False))
        setup.append((time.perf_counter() - start) * 1000)
    reference, candidate = readers
    old_metadata, new_metadata = reference.metadata(), candidate.metadata()
    # Execution-backend diagnostics do not describe atom identity or science.
    old_metadata.pop("pbc_kernel", None); new_metadata.pop("pbc_kernel", None)
    additions = []
    if args.allow_added_groups:
        old_catalog = old_metadata.pop("catalog")
        new_catalog = new_metadata.pop("catalog")
        old_by_label = {g["label"]: g for g in old_catalog}
        new_by_label = {g["label"]: g for g in new_catalog}
        assert len(old_by_label) == len(old_catalog) and len(new_by_label) == len(new_catalog)
        assert all(new_by_label.get(label) == group for label, group in old_by_label.items()), "Existing group changed"
        assert [g["label"] for g in new_catalog if g["label"] in old_by_label] == list(old_by_label), "Existing group order changed"
        for label, expression, indices in candidate.catalog:
            np.testing.assert_array_equal(indices, candidate.original_u.select_atoms(expression).indices,
                                          err_msg="Catalogue expression membership: " + label)
        additions = [g["label"] for g in new_catalog if g["label"] not in old_by_label]
    assert old_metadata == new_metadata, "Topology metadata changed"
    components = {}
    for name, functions in (
        ("metadata", [lambda r=r, m=m: m.Reader._atom_metadata(r) for r, m in zip(readers, modules)]),
        ("finite_validation", [lambda: np.isfinite(reference.u.atoms.positions).all(),
                               lambda: np.isfinite(candidate.u.trajectory.ts.positions).all()]),
    ):
        # Alternate short batches to reduce drift without timing comparisons.
        results = [[], []]
        for round_number in range(3):
            for i in ((0, 1) if round_number % 2 == 0 else (1, 0)):
                results[i].append(measure(functions[i], args.iterations))
        components[name] = results
        assert functions[0]() == functions[1](), name + " changed"
    frame_cases = []
    last = min(reference.frame_count - 1, args.frames - 1)
    for label, indices in (("forward", range(1, last + 1)),
                           ("reverse_warm_history", range(last, -1, -1)),
                           ("stride", range(0, last + 1, 8))):
        times, cpu = [[], []], [[], []]
        for index in indices:
            values = [None, None]
            for i in ((0, 1) if index % 2 == 0 else (1, 0)):
                start, cpu_start = time.perf_counter(), time.process_time()
                values[i] = readers[i].frame(index, arrays=True)
                cpu[i].append((time.process_time() - cpu_start) * 1000)
                times[i].append((time.perf_counter() - start) * 1000)
            np.testing.assert_array_equal(values[0].pop("positions"), values[1].pop("positions"))
            assert values[0] == values[1], "Frame metadata or metrics changed"
        frame_cases.append(dict(case=label, samples_ms=times,
                                median_ms=[statistics.median(v) for v in times],
                                median_cpu_ms=[statistics.median(v) for v in cpu]))
    result = dict(scope="reader components, no pipe/Rust/terminal; original input streaming, no reduced-cache creation",
                  order=["baseline", "candidate"], atoms=len(reference.u.atoms),
                  selected_atoms=len(reference.selected), setup_ms=setup,
                  components=components, frames=frame_cases, exact_equivalence=True)
    result["intentional_catalogue_additions_exact_memberships_checked"] = additions
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(result, indent=2) + "\n")
    for reader in readers:
        reader.u.trajectory.close()
    print(json.dumps(dict(status="passed", output=str(args.output))))


if __name__ == "__main__":
    main()
