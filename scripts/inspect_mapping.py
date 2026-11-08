"""Inspect an NDX against full topology identities without printing coordinates."""
import argparse,json
import MDAnalysis as mda
import numpy as np
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('topology');p.add_argument('trajectory');p.add_argument('ndx');a=p.parse_args()
u=mda.Universe(a.topology,a.trajectory,to_guess=())
groups={};name=None
for line in Path(a.ndx).read_text().splitlines():
    line=line.split(';')[0].strip()
    if line.startswith('['):name=line.strip('[] ');groups[name]=[]
    elif line and name is not None:groups[name].extend(int(i)-1 for i in line.split())
result=dict(topology_atoms=len(u.atoms),segments=[dict(segid=s.segid,atoms=len(s.atoms),first=int(s.atoms.indices[0])+1,last=int(s.atoms.indices[-1])+1) for s in u.segments],groups=[])
for name,indices in groups.items():
    atoms=u.atoms[indices]
    segment=atoms[0].segment.atoms
    heavy=segment.select_atoms('not name H*')
    missing=np.setdiff1d(heavy.indices,atoms.indices)
    extra=np.setdiff1d(atoms.indices,heavy.indices)
    describe=lambda indices:[dict(index=int(i)+1,name=u.atoms[i].name,resname=u.atoms[i].resname,mass=float(u.atoms[i].mass)) for i in indices[:12]]
    result['groups'].append(dict(name=name,atoms=len(atoms),segments=sorted(set(atoms.segids.tolist())),first=int(min(indices))+1,last=int(max(indices))+1,topology_heavy=len(heavy),missing_count=len(missing),extra_count=len(extra),missing=describe(missing),extra=describe(extra)))
print(json.dumps(result,indent=2))
