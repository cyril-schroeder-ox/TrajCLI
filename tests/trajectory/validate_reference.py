"""Validate any trajectory against a GROMACS pair-contact reference CSV + NDX.
Runs entirely beside the input files; never exports coordinates.
"""

import argparse
import csv
import importlib.util
import json
from pathlib import Path
import time
import numpy as np

module = Path(__file__).resolve().parents[2] / "src/trajectory_reader.py"
spec = importlib.util.spec_from_file_location("reader", module)
reader = importlib.util.module_from_spec(spec)
spec.loader.exec_module(reader)


def ndx(path):
    groups = {}
    group = None
    for line in Path(path).read_text().splitlines():
        line = line.split(";")[0].strip()
        if line.startswith("["):
            group = line.strip("[] ").strip()
            groups[group] = []
        elif line and group is not None:
            groups[group].extend(int(i) - 1 for i in line.split())
    return groups


def check_reference_groups(universe, groups, names, heavy_selection="not name H*"):
    verified = []
    for name in names:
        atoms = universe.atoms[groups[name]]
        assert len(atoms) > 0, (name, "empty selection")
        assert len(set(atoms.segids)) == 1, (name, "mixed topology segments")
        segment = atoms[0].segment.atoms
        # HMR hydrogens have masses around 3 amu. Identity comes from the
        # configured topology selection, never a hydrogen mass threshold.
        expected_heavy = segment.select_atoms(heavy_selection)
        assert np.array_equal(atoms.indices, expected_heavy.indices), (
            name,
            "NDX differs from topology heavy atoms",
        )
        verified.append(
            dict(
                name=name,
                segid=str(atoms[0].segid),
                heavy_atoms=len(atoms),
                identity_rule=heavy_selection,
                full_segment_atoms=len(segment),
                first_index=int(segment.indices[0]) + 1,
                last_index=int(segment.indices[-1]) + 1,
            )
        )
    return verified


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("topology")
    p.add_argument("trajectory")
    p.add_argument("reference_csv")
    p.add_argument("ndx")
    p.add_argument("--group-a", default="heavy_A")
    p.add_argument("--group-b", default="heavy_B")
    p.add_argument("--out", required=True)
    p.add_argument("--heavy-selection", default="not name H*")
    args = p.parse_args()
    start = time.monotonic()
    groups = ndx(args.ndx)
    select = lambda name: "index " + " ".join(str(i) for i in groups[name])
    r = reader.Reader(
        args.topology,
        args.trajectory,
        group_a=select(args.group_a),
        group_b=select(args.group_b),
    )
    metadata = r.metadata()
    # Verify full original indices against topology heavy-atom identities, not
    # just a count. A wrong same-size XTC cannot self-identify; provenance matters.
    verified_groups = check_reference_groups(
        reader.mda.Universe(args.topology, to_guess=()),
        groups,
        (args.group_a, args.group_b),
        args.heavy_selection,
    )
    rows = list(csv.DictReader(Path(args.reference_csv).open()))
    results = []
    # Actual XTC timestamps, including a partial final trajectory.
    times = np.array([ts.time for ts in r.u.trajectory])
    for row in rows:
        desired = float(row["time_ns"]) * 1000
        index = int(np.argmin(abs(times - desired)))
        assert abs(times[index] - desired) < 0.05, (times[index], desired)
        f = r.frame(index)
        expected = int(row["heavy_atom_pairs_within_0.45nm"])
        delta = f["metrics"]["pairs"] - expected
        minimum_delta = f["metrics"]["minimum_angstrom"] / 10 - float(
            row["minimum_heavy_atom_distance_nm"]
        )
        assert abs(delta) <= 1, (index, f["metrics"], expected)
        assert abs(minimum_delta) < 0.0001, (index, minimum_delta)
        results.append(
            dict(
                frame=index,
                time_ns=f["time_ps"] / 1000,
                pairs=f["metrics"]["pairs"],
                reference_pairs=expected,
                delta=delta,
                minimum_delta_nm=minimum_delta,
            )
        )
    # Replay seeks in a different order and verify exact scene reproducibility.
    end = r.frame(results[-1]["frame"])
    r.frame(0)
    replay = r.frame(results[-1]["frame"])
    assert np.allclose(end["positions"], replay["positions"], atol=1e-5)
    # Whole-fragment bond geometry must remain chemically plausible after PBC.
    worst = 0
    for fragment in r.fragments:
        bonds = fragment.bonds
        if len(bonds):
            coords = r.u.atoms.positions
            lengths = np.linalg.norm(
                coords[bonds.indices[:, 0]] - coords[bonds.indices[:, 1]], axis=1
            )
            worst = max(worst, float(lengths.max()))
    assert worst < 3.0, ("split/invalid bonds", worst)
    summary = dict(
        status="passed",
        topology_atoms=metadata["atom_count"],
        rendered_atoms=len(metadata["atoms"]),
        frames=metadata["frames"],
        decoded_atoms=metadata["decoded_atoms"],
        water_cache=metadata["water_cache"],
        segments=metadata["segments"],
        verified_groups=verified_groups,
        samples=results,
        maximum_bond_angstrom=worst,
        seek_reproducible=True,
        elapsed_seconds=time.monotonic() - start,
    )
    Path(args.out).write_text(json.dumps(summary, indent=2) + "\n")
    print(
        json.dumps(
            {k: v for k, v in summary.items() if k not in ("samples", "segments")}
        ),
        flush=True,
    )


if __name__ == "__main__":
    main()
