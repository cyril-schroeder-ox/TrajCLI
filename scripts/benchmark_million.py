#!/usr/bin/env python3
"""Opt-in synthetic million-atom reader benchmark; run on allocated CPUs.

Generate once, then alternate independent reader processes to separate RSS and
startup costs. Never needs a scientific input or changes application defaults.
"""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import resource
import subprocess
import sys
import time


def generate(folder):
    import MDAnalysis as mda
    import numpy as np
    folder.mkdir(parents=True, exist_ok=True)
    n, size = 1_000_002, 600
    top, xtc = folder / 'million-bonded.psf', folder / 'million-bonded.xtc'
    if top.exists() or xtc.exists():
        raise FileExistsError('Generate in an empty fixture directory')
    names = ('N', 'H', 'CA', 'C', 'O', 'CB')
    masses = (14.007, 1.008, 12.011, 12.011, 15.999, 12.011)
    with top.open('w') as out:
        out.write(f'PSF NAMD\n\n       1 !NTITLE\n REMARKS synthetic million-atom benchmark\n\n{n:8d} !NATOM\n')
        for i in range(n):
            r, j = divmod(i, 6)
            out.write(f'{i+1:8d} A {r+1} ALA {names[j]} {names[j]} 0.000000 {masses[j]:.6f} 0\n')
        count = n - (n + size - 1) // size
        out.write(f'\n{count:8d} !NBOND: bonds\n')
        row = []
        for i in range(1, n):
            if i % size:
                row.append(f'{i:8d}{i+1:8d}')
                if len(row) == 4:
                    out.write(''.join(row) + '\n'); row.clear()
        if row: out.write(''.join(row) + '\n')
        for label in ('NTHETA: angles', 'NPHI: dihedrals', 'NIMPHI: impropers', 'NDON: donors', 'NACC: acceptors', 'NNB'):
            out.write(f'\n       0 !{label}\n')
        out.write('\n       0       0 !NGRP NST2\n')
    u = mda.Universe(str(top), to_guess=())
    u.load_new(np.zeros((n, 3), dtype=np.float32), format=mda.coordinates.memory.MemoryReader)
    indices = np.arange(n); fragment = indices // size; j = indices % size
    center = np.column_stack((fragment % 12, (fragment // 12) % 12, fragment // 144)) * 50. + 25.
    center[fragment == 0, 0] = 649.95; center[fragment == 1, 0] = 641.95
    coordinates = center + np.column_stack((8 * np.cos(j * .2), 8 * np.sin(j * .2), j * .02))
    with mda.Writer(str(xtc), n_atoms=n, precision=6) as writer:
        for i in range(4):
            u.atoms.positions = ((coordinates + i * .125) % 650).astype(np.float32)
            u.dimensions = [650, 650, 650, 90, 90, 90]
            u.trajectory.ts.time = i * 2.
            writer.write(u.atoms)
    u.trajectory.close()


def probe(script, folder):
    import numpy as np
    # Permit archived reader modules to resolve their matching shared helper.
    sys.path.insert(0, str(script.parent.parent / 'scripts'))
    spec = importlib.util.spec_from_file_location('bench_reader', script)
    module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
    start, cpu = time.perf_counter(), time.process_time()
    reader = module.Reader(str(folder / 'million-bonded.psf'), str(folder / 'million-bonded.xtc'),
                           selection='all', pbc='continuous', water_cache=False)
    result = dict(setup_s=time.perf_counter()-start, setup_cpu_s=time.process_time()-cpu,
                  atoms=len(reader.selected), fragments=len(reader.fragments), frames=[], hashes=[],
                  pbc_kernel='rust' if reader.forest is not None and getattr(reader.forest, 'native_calls', 0) else 'numpy')
    for i in (0, 3, 1, 0, 2, 3, 0):
        start, cpu = time.perf_counter(), time.process_time()
        frame = reader.frame(i, arrays=True)
        result['frames'].append(dict(frame=i, ms=(time.perf_counter()-start)*1000,
                                     cpu_ms=(time.process_time()-cpu)*1000))
        result['hashes'].append(hashlib.sha256(np.asarray(frame['positions'], dtype='<f4').tobytes()).hexdigest())
    rss = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    result['peak_rss_bytes'] = rss if sys.platform == 'darwin' else rss * 1024
    reader.u.trajectory.close()
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--fixtures', type=Path, required=True)
    p.add_argument('--generate', action='store_true')
    p.add_argument('--baseline-reader', type=Path)
    p.add_argument('--reader', type=Path, default=Path(__file__).resolve().parents[1] / 'src/trajectory_reader.py')
    p.add_argument('--rounds', type=int, default=3)
    p.add_argument('--output', type=Path)
    p.add_argument('--probe', action='store_true', help=argparse.SUPPRESS)
    args = p.parse_args()
    if args.generate:
        generate(args.fixtures.resolve()); return
    if args.probe:
        print(json.dumps(probe(args.reader.resolve(), args.fixtures.resolve()))); return
    if not args.output or args.rounds < 1:
        p.error('--output and a positive --rounds are required')
    versions = {'candidate': args.reader}
    if args.baseline_reader: versions = {'baseline': args.baseline_reader, **versions}
    records = []; reference = None
    env = dict(os.environ, OPENBLAS_NUM_THREADS='1', OMP_NUM_THREADS='1', PYTHONWARNINGS='ignore')
    for repeat in range(args.rounds):
        order = list(versions) if repeat % 2 == 0 else list(reversed(versions))
        for label in order:
            output = subprocess.check_output([sys.executable, __file__, '--probe', '--reader', str(versions[label].resolve()),
                                              '--fixtures', str(args.fixtures.resolve())], env=env, text=True)
            result = json.loads(output)
            if reference is None: reference = result['hashes']
            if result['hashes'] != reference: raise AssertionError('Coordinate hashes differ')
            records.append(dict(version=label, round=repeat+1, **result))
            print(label, repeat+1, f"{result['setup_s']:.3f}s", flush=True)
    args.output.write_text(json.dumps(dict(synthetic=True, atoms=1_000_002, exact_coordinate_equivalence=True,
        description='1667 short bonded helical fragments; periodic crossings; forward/reverse/strided history',
        scope='Independent reader processes, application cache disabled; OS/shared-storage cache not flushed; no terminal transport',
        versions={k:str(v.resolve()) for k,v in versions.items()}, measurements=records), indent=2) + '\n')


if __name__ == '__main__': main()
