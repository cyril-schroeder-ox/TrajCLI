"""Reproducible synthetic diagnostics. No simulation inputs or coordinates exported."""
import importlib.util
import json
from pathlib import Path
import statistics
import time
import MDAnalysis as mda
import numpy as np

spec=importlib.util.spec_from_file_location('reader',Path(__file__).resolve().parents[1]/'src/trajectory_reader.py')
r=importlib.util.module_from_spec(spec);spec.loader.exec_module(r)
results={'scope':'synthetic component benchmarks, not end-to-end terminal fps','forest':[],'coordinate_encoding':[]}
for fragments in (128,1024):
    size=64;n=fragments*size
    u=mda.Universe.empty(n,trajectory=True)
    bonds=[(i,i+1) for i in range(n-1) if (i+1)%size]
    u.add_TopologyAttr('bonds',bonds)
    curve=np.column_stack((np.arange(size)*0.7,np.sin(np.arange(size)),np.cos(np.arange(size))))
    coordinates=np.concatenate([curve+[0,(i%32)*4,(i//32)*4] for i in range(fragments)]).astype(np.float32)
    u.atoms.positions=coordinates%200;u.dimensions=[200,200,200,90,90,90]
    raw=u.atoms.positions.copy()
    trees=[r.BondTree(f) for f in u.atoms.fragments];forest=r.BondForest(u,trees)
    old=[];new=[]
    for _ in range(5):
        u.atoms.positions=raw;start=time.perf_counter()
        for t in trees:t.whole(u.dimensions)
        old.append(time.perf_counter()-start);expected=u.atoms.positions.copy()
        u.atoms.positions=raw;start=time.perf_counter();forest.whole(u.dimensions);new.append(time.perf_counter()-start)
        np.testing.assert_allclose(u.atoms.positions,expected,atol=0.00001)
    results['forest'].append(dict(atoms=n,fragments=fragments,
        fragment_loop_ms=1000*statistics.median(old),batched_ms=1000*statistics.median(new),
        speedup=statistics.median(old)/statistics.median(new),coordinates_equivalent=True))
for atoms in (1000,10000,100000):
    coordinates=np.random.default_rng(42).normal(size=(atoms,3)).astype(np.float64)
    old=[];new=[]
    for _ in range(3):
        start=time.perf_counter();text=json.dumps({'positions':coordinates.tolist()},separators=(',',':')).encode();old.append(time.perf_counter()-start)
        start=time.perf_counter();binary=np.ascontiguousarray(coordinates,dtype='<f4').tobytes();new.append(time.perf_counter()-start)
    np.testing.assert_allclose(np.frombuffer(binary,dtype='<f4').reshape(-1,3),coordinates,atol=0.000001)
    results['coordinate_encoding'].append(dict(atoms=atoms,json_ms=1000*statistics.median(old),binary_ms=1000*statistics.median(new),
        json_bytes=len(text),binary_bytes=len(binary),byte_reduction=len(text)/len(binary)))
print(json.dumps(results,indent=2))
