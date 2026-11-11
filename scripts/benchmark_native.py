#!/usr/bin/env python3
"""Compare complete bonded PBC reconstruction, not terminal FPS or decoding.

Requires the built optional library, MDAnalysis/NumPy and allocated CPU capacity.
No trajectories are read or written. All coordinates are deterministic synthetic.
"""
import argparse, importlib.util, json, os, statistics, time
from pathlib import Path
import numpy as np
import MDAnalysis as mda

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--library',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--rounds',type=int,default=9);a=p.parse_args()
    if a.rounds<3:p.error('Use at least three rounds')
    os.environ['PROTEINVIEW_NATIVE_PBC']=str(a.library.resolve());os.environ.pop('PROTEINVIEW_DISABLE_NATIVE',None)
    root=Path(__file__).resolve().parents[1];spec=importlib.util.spec_from_file_location('reader',root/'src/trajectory_reader.py');module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
    results=[]
    for n in (8_000,80_000,1_000_002):
        u=mda.Universe.empty(n,trajectory=True);size=600;starts=np.arange(0,n,size);groups=[u.atoms[int(i):int(min(i+size,n))] for i in starts]
        forest=module.BondForest.__new__(module.BondForest);forest._setup(u,groups);forest._parents(np.maximum(np.arange(n)-1,forest.roots));native=forest.native_kernel
        if native is None:raise RuntimeError('Native library was not loaded')
        raw=np.random.default_rng(341).uniform(-90,90,(n,3)).astype(np.float32);box=np.array([60,61,62,75,83,99],np.float32)
        times={k:[] for k in ('numpy','rust')};cpus={k:[] for k in times};expected=None;centers=None
        for round in range(a.rounds+1):
            for kind in (('numpy','rust') if round%2==0 else ('rust','numpy')):
                forest.native_kernel=native if kind=='rust' else None;u.atoms.positions=raw
                begin=time.perf_counter();cpu=time.process_time();value=forest.whole(box);elapsed=time.perf_counter()-begin;cpu=time.process_time()-cpu
                if expected is None:expected=u.atoms.positions.copy();centers=value.copy()
                else:np.testing.assert_array_equal(expected,u.atoms.positions);np.testing.assert_array_equal(centers,value)
                if round:times[kind].append(elapsed*1000);cpus[kind].append(cpu*1000)
        results.append(dict(atoms=n,fragments=len(groups),exact_all_coordinates_and_centers=True,samples_ms=times,cpu_ms=cpus,median_ms={k:statistics.median(v) for k,v in times.items()}))
        u.trajectory.close()
    a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(dict(scope='Complete BondForest.whole: gathers/casts, MDAnalysis minimum image, accumulation, coordinate assignment and float64 centres. Synthetic triclinic inputs; excludes decoding, topology setup and rendering.',results=results),indent=2)+'\n')
    print(json.dumps([dict(atoms=r['atoms'],**r['median_ms']) for r in results]))
if __name__=='__main__':main()
