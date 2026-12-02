"""Snapshot accessibility and fitted-window fluctuations; coordinates remain remote."""
# Bondi (1964) van der Waals radii in angstroms. Unlisted elements are rejected.
RADII = dict(H=1.20,D=1.20,T=1.20,C=1.70,N=1.55,O=1.52,F=1.47,P=1.80,S=1.80,
             CL=1.75,BR=1.85,I=1.98,SI=2.10,B=1.92,SE=1.90,ZN=1.39,MG=1.73,CA=2.31,NA=2.27,K=2.75)
# Tien et al. (2013), Table 1, theoretical ALLOWED scale; doi:10.1371/journal.pone.0080635.
MAX_ASA=dict(ALA=129,ARG=274,ASN=195,ASP=193,CYS=167,GLU=223,GLN=225,GLY=104,HIS=224,
             ILE=197,LEU=201,LYS=236,MET=224,PHE=240,PRO=159,SER=155,THR=172,TRP=285,TYR=263,VAL=174)

def sasa(positions,elements,points=960,probe=1.4):
    """Shrake–Rupley quadrature with bounded local occlusion arrays; isolated solute."""
    import numpy as np
    from scipy.spatial import cKDTree
    if type(points) is not int or not 60<=points<=15360 or not np.isfinite(probe) or not 0.1<=probe<=5:
        raise ValueError('Samples: 60..15360; probe radius: 0.1..5 angstroms')
    unknown=set(elements)-set(RADII)
    if unknown:raise ValueError('No Bondi radius for: '+', '.join(sorted(unknown)))
    radii=np.array([RADII[e]+probe for e in elements])
    index=np.arange(points);z=1-2*(index+.5)/points;angle=index*(np.pi*(3-np.sqrt(5)))
    sphere=np.column_stack((np.sqrt(1-z*z)*np.cos(angle),np.sqrt(1-z*z)*np.sin(angle),z))
    tree=cKDTree(positions);area=np.zeros(len(positions));maximum=float(radii.max())
    for i,(p,radius) in enumerate(zip(positions,radii)):
        neighbours=tree.query_ball_point(p,radius+maximum)
        visible=np.ones(points,dtype=bool);surface=p+radius*sphere
        for j in neighbours:
            if i==j:continue
            candidates=np.flatnonzero(visible)
            if not len(candidates):break
            visible[candidates[np.sum((surface[candidates]-positions[j])**2,axis=1)<radii[j]**2]]=False
        area[i]=4*np.pi*radius**2*visible.mean()
    return area

def calculate(reader,request,target):
    import numpy as np
    kind=request.get('kind');config=dict(reader.config);config.update(water_cache=False,group_a=None,group_b=None,ions_cutoff=None,ions_around=None)
    if kind=='sasa':
        analysis=type(reader)(selection='not water',origin=reader.origin,reference=reader.reference,_source=reader,**config)
        frame=analysis.frame(target,True,arrays=True)
        records=[dict(zip(reader.atom_fields,row)) for row in analysis.atom_records]
        keep=[i for i,r in enumerate(records) if r['element'].upper() not in ('H','D','T')]
        if not keep:raise ValueError('No heavy solute atoms for accessibility')
        positions=np.asarray(frame['positions'],dtype=np.float64)[keep]
        atom_values=sasa(positions,[records[i]['element'].upper() for i in keep],request.get('samples',960),request.get('probe',1.4))
        records=[records[i] for i in keep]
        details=dict(frame=target,samples=request.get('samples',960),probe_angstrom=request.get('probe',1.4),environment='all non-water heavy solute atoms; isolated reconstructed system; no periodic copies',normalization='Tien 2013 theoretical ALLOWED maxASA; standard amino acids only')
        title=f'Relative accessibility · frame {target}'
    elif kind=='rmsf':
        if reader.config['static_scene']:raise ValueError('RMSF requires a trajectory or structural ensemble')
        first=request.get('first',0);last=request.get('last',reader.frame_count-1);stride=request.get('stride',1)
        if any(type(v) is not int for v in (first,last,stride)) or not 0<=first<=last<reader.frame_count or stride<1 or len(range(first,last+1,stride))<2:
            raise ValueError('RMSF needs at least two frames in a valid zero-based range')
        fit=request.get('fit') or config['fit'] or '(protein and backbone) or (nucleic and name P)'
        config['fit']=fit
        indices=reader.original_indices[reader.selected.indices]
        target_selection=request.get("selection")
        if target_selection:
            indices=np.intersect1d(indices,reader._query(target_selection,target))
        if not len(indices):raise ValueError("No loaded atoms match the RMSF target selection")
        analysis=type(reader)(selection=reader.selection_text,origin=reader.origin,reference=None,_source=reader,_indices=indices,**config)
        mean=np.zeros((len(indices),3));m2=np.zeros_like(mean);count=0
        for number in range(first,last+1,stride):
            frame=analysis.frame(number,True,arrays=True);positions=np.asarray(frame['positions'],dtype=np.float64)
            count+=1;delta=positions-mean;mean+=delta/count;m2+=delta*(positions-mean)
        atom_values=np.sqrt(np.maximum(0,m2.sum(axis=1)/count))
        records=[dict(zip(reader.atom_fields,row)) for row in analysis.atom_records]
        details=dict(first=first,last=last,stride=stride,frames=count,fit=fit,selection=target_selection or "loaded atoms",atoms=len(indices),reference_frame=0,aggregation='mean atomic RMSF per polymer residue; frozen loaded membership')
        title=f'RMSF · frames {first}:{last}:{stride}'
    else:raise ValueError('Property must be sasa or rmsf')
    analysis.u.trajectory.close()
    grouped={}
    for record,value in zip(records,atom_values):
        if record['kind'] not in ('protein','nucleic'):continue
        key=(record['chain'],record['resid'],record.get('insertion_code') or '',record['resname'])
        grouped.setdefault(key,[]).append(float(value))
    values={};raw={}
    for (chain,resid,icode,resname),data in grouped.items():
        if kind=='sasa':
            if resname not in MAX_ASA:continue
            absolute=sum(data);value=absolute/MAX_ASA[resname]
            raw.setdefault(chain,{}).setdefault(str(resid),{})[icode]=absolute
        else:value=float(np.mean(data))
        values.setdefault(chain,{}).setdefault(str(resid),{})[icode]=value
    if not values:raise ValueError('No supported polymer residues for this property')
    flat=[v for c in values.values() for r in c.values() for v in r.values()]
    return dict(kind='Sasa' if kind=='sasa' else 'Rmsf',label=title,units='fraction' if kind=='sasa' else 'angstrom',low=0.,high=1. if kind=='sasa' else max(max(flat),1e-6),values=values,details=dict(details,absolute_sasa_angstrom2=raw) if kind=='sasa' else details)
