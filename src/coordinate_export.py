"""Streaming, source-coordinate exports. Invoked on the machine holding inputs.

Membership is fixed in original topology order. No camera/PBC/alignment edits
are baked into scientific output. The mapping sidecar records source identities,
frame sampling and exact timestamps where a format cannot store them.
"""
import bisect
import json
import math
import os
from pathlib import Path
import tempfile
import sys
import re

import MDAnalysis as mda
import numpy as np


def cancelled(request):
    token = request.get('cancel')
    if token and Path(token).exists():
        raise InterruptedError('Coordinate export cancelled')


def export(request):
    destination = Path(request['path']).expanduser().resolve()
    suffix = destination.suffix.lower()
    if suffix not in ('.pdb', '.gro', '.xtc', '.trr', '.dcd'):
        raise ValueError('Choose a .pdb, .gro, .xtc, .trr or .dcd destination')
    topology = str(Path(request['topology']).expanduser().resolve())
    paths = [str(Path(p).expanduser().resolve()) for p in request.get('trajectories', [])]
    sources = list(dict.fromkeys([topology, *paths]))
    fingerprints = [(p, os.stat(p)) for p in sources]
    cancelled(request)
    u = mda.Universe(topology, paths if len(paths) > 1 else paths[0] if paths else topology,
                     to_guess=(), convert_units=True)
    try:
        for path in paths:
            if Path(path).suffix.lower() in ('.pdb', '.gro') and path != topology:
                candidate=mda.Universe(path,to_guess=())
                try:
                    for attr in ('names','resnames','resids'):
                        if not np.array_equal(getattr(candidate.atoms,attr),getattr(u.atoms,attr)):
                            raise ValueError(f'Trajectory atom identities/order differ: {path} ({attr})')
                finally: candidate.trajectory.close()
        readers = getattr(u.trajectory, 'readers', [u.trajectory])
        steps = request.get('trajectory_steps') or [request.get('load_stride', 1)] * len(readers)
        if len(steps) != len(readers) or any(type(s) is not int or s < 1 for s in steps):
            raise ValueError('Invalid input sampling intervals')
        parts = []; logical = raw = 0
        for reader, step in zip(readers, steps):
            count = (len(reader) + step - 1) // step
            parts.append((logical, raw, count, step))
            logical += count; raw += len(reader)
        def source_frame(index):
            part = parts[bisect.bisect_right([p[0] for p in parts], index) - 1]
            return part[1] + (index - part[0]) * part[3]
        first = request.get('first', request.get('frame', 0))
        last = request.get('last', first)
        stride = request.get('stride', 1)
        if any(type(n) is not int for n in (first, last, stride)) or not 0 <= first <= last < logical or stride < 1:
            raise ValueError(f'Invalid inclusive frame range/stride (available: 1–{logical})')
        count = (last - first) // stride + 1
        if suffix in ('.pdb', '.gro') and count != 1:
            raise ValueError('PDB/GRO output holds one frame; use XTC, TRR or DCD for a trajectory')
        u.trajectory[source_frame(request.get('frame', first))]
        indices = request.get('indices')
        if indices is None:
            expression = request.get('selection', 'protein or nucleic')
            if not isinstance(expression, str) or len(expression) > 65536:
                raise ValueError('Invalid export selection')
            # Reuse the viewer selection syntax without importing the reader.
            from proteinview_inputs import selection_expression
            if paths and re.search(r'\b(within|around|sphzone|sphlayer|cyzone|cylayer|point)\b',expression):
                box=u.trajectory.ts.triclinic_dimensions
                if box is None or not np.isfinite(box).all() or np.linalg.det(box)<=1e-6:
                    raise ValueError('Spatial trajectory selections require a valid periodic cell')
            indices = u.select_atoms(selection_expression(expression), periodic=True).indices
        else:
            if any(type(i) is not int or not 0 <= i < len(u.atoms) for i in indices):
                raise ValueError('Invalid original atom indices')
            indices = np.asarray(indices, dtype=np.intp)
            if len(np.unique(indices)) != len(indices):
                raise ValueError('Duplicate original atom indices')
        indices = np.sort(indices)
        atoms = u.atoms[indices]
        if not len(atoms):
            raise ValueError('Empty export selection')
        if suffix == '.pdb':
            # PDBWriter otherwise silently wraps serial/residue fields.
            if len(atoms) > 99999 or np.any(atoms.resids > 9999) or np.any(atoms.resids < -999):
                raise ValueError('PDB field limits exceeded (99999 atoms, residue IDs -999..9999); use GRO/TRR/XTC')
            if any(len(str(v)) > 4 for v in atoms.names) or any(len(str(v)) > 4 for v in atoms.resnames):
                raise ValueError('PDB atom/residue name field limits exceeded')
        mapping = destination.with_name(destination.name + '.mapping.json')
        companion = destination.with_name(destination.name + '.atoms.gro') if suffix in ('.xtc', '.trr', '.dcd') else None
        targets = [mapping, *([companion] if companion else []), destination]
        if any(p.exists() or p.is_symlink() for p in targets):
            raise FileExistsError('Export destination or companion already exists; choose a new filename')
        output_dir = destination.parent
        output_dir.mkdir(parents=True, exist_ok=True)
        directory = request.get('temporary_directory')
        with tempfile.TemporaryDirectory(prefix='.proteinview-coordinates-', dir=directory or output_dir) as temporary:
            temporary = Path(temporary)
            staged = temporary / destination.name
            start_ts = u.trajectory[source_frame(first)]
            t0 = float(start_ts.time)
            kwargs = {}
            if suffix == '.xtc': kwargs['precision'] = 6
            if suffix == '.pdb': kwargs.update(multiframe=count > 1, bonds=None, reindex=True)
            if suffix == '.gro': kwargs['reindex'] = True
            if suffix == '.dcd':
                from fractions import Fraction
                from math import gcd, lcm
                interval = float(u.trajectory[source_frame(first + stride)].time) - t0 if count > 1 else float(u.trajectory.dt) * stride
                if not math.isfinite(interval) or interval <= 0 or not math.isfinite(t0) or t0 < 0:
                    raise ValueError('DCD requires increasing, nonnegative uniform times; use TRR or XTC')
                a, b = Fraction(t0).limit_denominator(1_000_000), Fraction(interval).limit_denominator(1_000_000)
                den = lcm(a.denominator, b.denominator)
                base = Fraction(gcd(int(a * den), int(b * den)), den)
                nsavc, istart = int(b / base), int(a / base)
                if max(nsavc, istart) > 2**31 - 1 or abs(float(b) - interval) > 1e-6 or abs(float(a) - t0) > 1e-6:
                    raise ValueError('DCD cannot represent these time values accurately; use TRR or XTC')
                kwargs.update(dt=float(b), nsavc=nsavc, istart=istart)
            created = []
            try:
                with (temporary / mapping.name).open('w') as manifest:
                    header = dict(version=1, coordinate_space='source (angstrom)',
                                  topology=topology, trajectories=paths,
                                  topology_companion=companion.name if companion else None,
                                  atom_indices_zero_based=indices.tolist(), atom_count=len(atoms),
                                  atom_order='original topology order; output serials reindexed',
                                  gro_ids='GRO serial/residue fields wrap at 100000; original identities are in topology plus atom_indices_zero_based',
                                  first_frame_one_based=first+1, last_frame_one_based=last+1, stride=stride,
                                  frame_count=count, sources=[dict(path=p, bytes=s.st_size, mtime_ns=s.st_mtime_ns) for p,s in fingerprints])
                    manifest.write(json.dumps(header, allow_nan=False)[:-1] + ',"frames":[')
                    with mda.Writer(str(staged), n_atoms=len(atoms), **kwargs) as writer:
                        for number, frame in enumerate(range(first, last + 1, stride)):
                            cancelled(request)
                            ts = u.trajectory[source_frame(frame)]
                            if not np.isfinite(ts.positions).all() or not math.isfinite(float(ts.time)):
                                raise ValueError(f'Non-finite coordinates/time in frame {frame+1}')
                            if ts.dimensions is not None and (not np.isfinite(ts.dimensions).all() or np.any(ts.dimensions[:3] <= 0)):
                                raise ValueError(f'Invalid cell in frame {frame+1}')
                            if suffix == '.trr':
                                for field in ('velocities', 'forces'):
                                    if getattr(ts, 'has_' + field) and not np.isfinite(getattr(ts, field)).all():
                                        raise ValueError(f'Non-finite {field} in frame {frame+1}')
                            if suffix == '.dcd' and abs(float(ts.time) - (t0 + number * kwargs['dt'])) > 1e-5:
                                raise ValueError('DCD cannot store nonuniform times; use TRR or XTC')
                            if number == 0 and companion:
                                with mda.Writer(str(temporary / companion.name), reindex=True) as top_writer: top_writer.write(atoms)
                            writer.write(atoms)
                            if number: manifest.write(',')
                            manifest.write(json.dumps(dict(frame_one_based=frame+1, source_frame_zero_based=source_frame(frame), time_ps=float(ts.time)), allow_nan=False))
                            print(f'Exporting coordinates: {number+1}/{count}', file=sys.stderr, flush=True)
                    manifest.write(']}\n')
                for p, stat in fingerprints:
                    current = os.stat(p)
                    if (stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns) != (current.st_size, current.st_mtime_ns, current.st_ctime_ns):
                        raise ValueError('Source changed during coordinate export')
                cancelled(request)
                # Publish companions first, completed main output last. No clobber,
                # even if another exporter races after the initial path check.
                for target in targets:
                    os.link(temporary / target.name, target)
                    created.append(target)
            except BaseException:
                for p in created: p.unlink()
                raise
        return dict(path=str(destination), atoms=len(atoms), frames=count, mapping=str(mapping),
                    topology=str(companion) if companion else str(destination))
    finally:
        u.trajectory.close()


def main():
    import sys
    try:
        result = export(json.load(sys.stdin))
        print(json.dumps(dict(ok=True, result=result)), flush=True)
    except Exception as error:
        print(json.dumps(dict(ok=False, error=str(error))), flush=True)
        sys.exit(1)


if __name__ == '__main__': main()
