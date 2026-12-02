#!/usr/bin/env python3
"""Capture molecular-property comparisons through the public viewer API."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import gzip
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import time

from PIL import Image, ImageChops
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'python'))
from trajcli import Viewer
from check_tui import Session
from build_showcase import contact_sheet

def map_rmsf_to_reference(data,reference):
    import MDAnalysis as mda
    residues=mda.Universe(str(reference)).select_atoms('protein and chainID A').residues
    source=data['source_residues']
    if len(source)!=len(residues):raise ValueError('RMSF source and display reference have different residue counts')
    aliases=dict(HSD='HIS',HSE='HIS',HSP='HIS',HID='HIS',HIE='HIS',HIP='HIS')
    values={row['residue']:row['value'] for row in data['values']['values']}
    if len(values)!=len(source):raise ValueError('RMSF must cover every source residue exactly once')
    mapped={};offsets=set();names=[]
    for src,dst in zip(source,residues):
        name=aliases.get(src['name'],src['name'])
        if name!=dst.resname:raise ValueError(f"Residue correspondence differs at {src['resid']}: {src['name']} versus {dst.resname}")
        mapped[str(int(dst.resid))]={str(getattr(dst,'icode','')):values[src['resid']]}
        offsets.add(int(dst.resid)-src['resid']);names.append(name)
    mapping=dict(method='Exact ordered residue identities after histidine naming normalization; no alignment gaps',residues=len(source),source_residue_range=[source[0]['resid'],source[-1]['resid']],reference_residue_range=[int(residues.resids[0]),int(residues.resids[-1])],reference_chain='A',constant_numbering_offset=next(iter(offsets)) if len(offsets)==1 else None,normalized_sequence_sha256=hashlib.sha256(' '.join(names).encode()).hexdigest(),reference_sha256=hashlib.sha256(Path(reference).read_bytes()).hexdigest())
    context=next(c for c in data['property_context'] if c['kind']=='Rmsf')
    scalar=dict(kind='Rmsf',label='RMSF · MD frames 0:1000:1',units='angstrom',low=context['low'],high=context['high'],values={'A':mapped},details=dict(context['details'],display_reference='1XTG crystal chain A',residue_mapping=mapping))
    return scalar,mapping

def property_sheet(panels,output):
    # One common crop and scale: property colours cannot alter apparent pose/size.
    bounds=[]
    for _,path in panels:
        with Image.open(path) as source:
            image=source.convert('RGB');bounds.append(ImageChops.difference(image,Image.new('RGB',image.size,(18,18,18))).getbbox())
    if any(box is None for box in bounds):raise ValueError('Empty property panel')
    x0,y0=min(b[0] for b in bounds),min(b[1] for b in bounds);x1,y1=max(b[2] for b in bounds),max(b[3] for b in bounds)
    pad=max(12,int(max(x1-x0,y1-y0)*.08));crop=(max(0,x0-pad),max(0,y0-pad),min(1280,x1+pad),min(900,y1+pad))
    with tempfile.TemporaryDirectory(prefix='trajcli-property-crop-') as temporary:
        images=[]
        for label,path in panels:
            target=Path(temporary)/path.name
            with Image.open(path) as image:image.crop(crop).save(target)
            images.append((label,target))
        contact_sheet(images,output,columns=2,tight=False)
    return crop

def build_properties(binary,output,python=None):
    binary=Path(binary).resolve();output=Path(output).resolve();output.mkdir(parents=True,exist_ok=True)
    if python and Path(python).resolve()!=Path(sys.executable).resolve():
        subprocess.run([python,__file__,'--binary',str(binary),'--output',str(output)],check=True);return
    reference=ROOT/'examples/1XTG.pdb';provenance=output/'property-rmsf.json'
    data=json.loads(provenance.read_text());scalar,mapping=map_rmsf_to_reference(data,reference)
    panels=[];captures=[];cameras=[]
    version=subprocess.check_output([str(binary),'--version'],text=True).strip();digest=hashlib.sha256(binary.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory(prefix='trajcli-property-gallery-') as temporary,ThreadPoolExecutor(1) as pool:
        work=Path(temporary);os.chmod(work,0o700);top=work/'1XTG.pdb';shutil.copyfile(reference,top)
        session=Session(binary,str(top),None,['--no-tutorial','--no-water-cache','--no-terminal-title','--pbc','none','--control-socket',str(work/'viewer.sock')],selection='protein and chainID A')
        view=Viewer(work/'viewer.sock',timeout=240);commands=[]
        def call(command):
            commands.append(command);future=pool.submit(view.command,command);deadline=time.monotonic()+245
            while not future.done() and time.monotonic()<deadline:session.pump(.03)
            if not future.done():raise TimeoutError(command)
            return future.result()
        def capture(name,label):
            # Pin the same camera through the API for every panel, including
            # normalization of floating-point saved-view round trips.
            for field in ['target','distance','rot_x','rot_y','rot_z','zoom','pan_x','pan_y']:
                call('set camera.'+field+' '+shlex.quote(json.dumps(shared_camera[field])))
            target=output/f'property-{name}.png';call('export '+shlex.quote(str(target))+' 1280 900 --overwrite')
            state=call('state');cameras.append(state['camera']);panels.append((label,target))
            captures.append(dict(file=target.name,structure='1XTG.pdb',selection='protein and chainID A',display_coordinates='crystal reference',capture='public command API and molecular pixel renderer',version=version,binary_sha256=digest,camera=state['camera'],commands=[c.replace(str(output),'<gallery>').replace(str(work),'<work>') for c in commands],property_context=state['colors']['computed']))
        try:
            call("select 'protein and chainID A'")
            for command in ['pause','background "#121212"','style surface','set quality high','set surface-spacing 1.25','set surface-opacity 1','set silhouette on','set brightness 1','box off','reset','rotate x 18','rotate y -25','fit']:call(command)
            shared_camera=call('state')['camera']
            specifications=[('hydrophobicity','Hydrophobicity','color hydrophobicity'),('charge','Residue charge','color charge'),('electrostatic','Potential · formal approximation','color potential'),('bfactor','Experimental B-factor','color bfactor'),('sasa','Relative solvent accessibility','property sasa')]
            for name,label,command in specifications:
                call(command)
                if name=='bfactor':call('colormap viridis')
                capture(name,label)
            state_path=work/'property-reference.pvstate.json.gz';call('save '+shlex.quote(str(state_path)))
            saved=json.loads(gzip.decompress(state_path.read_bytes()));saved['colors']['computed']['Rmsf']=scalar;saved['colors']['scheme_type']='Rmsf';saved['colors']['colormap']=None;saved['saved_color_scheme']='Rmsf'
            state_path.write_bytes(gzip.compress(json.dumps(saved).encode()))
            call('load '+shlex.quote(str(state_path)));capture('rmsf','RMSF · molecular dynamics')
            assert all(camera==cameras[0] for camera in cameras),'Property panel cameras differ'
            captures[-1].update(calculation_binary_sha256=data['binary_sha256'],calculation_source_revision=data.get('source_revision'),independent_validation=data['independent_validation'],residue_mapping=mapping,data_file='property-rmsf.json')
        finally:session.close()
    crop=property_sheet(panels,output/'properties.png')
    for capture in captures:capture['common_crop']=crop
    data['display']=dict(reference='1XTG.pdb',chain='A',selection='protein and chainID A',coordinates='crystal reference',camera=cameras[0],common_crop=crop,residue_mapping=mapping,render_binary_sha256=digest)
    provenance.write_text(json.dumps(data,indent=2)+'\n')
    manifest_path=output/'manifest.json'
    if manifest_path.exists():
        manifest=json.loads(manifest_path.read_text());by_name={c['file']:c for c in manifest['captures']}
        for capture in captures:by_name[capture['file']]=capture
        manifest['captures']=list(by_name.values());manifest['version']=version;manifest['binary_sha256']=digest;manifest['capture_versions']=sorted({c.get('version',version) for c in manifest['captures']});manifest['inputs']['1XTG.pdb']=hashlib.sha256(reference.read_bytes()).hexdigest()
        for path in [*(p for _,p in panels),output/'properties.png']:
            with Image.open(path) as image:manifest['images'][path.name]=dict(sha256=hashlib.sha256(path.read_bytes()).hexdigest(),bytes=path.stat().st_size,size=list(image.size),frames=1)
        manifest_path.write_text(json.dumps(manifest,indent=2)+'\n')
    print(json.dumps(dict(status='passed',panels=len(panels),reference='1XTG chain A',identical_camera=True,common_crop=crop,residue_mapping=mapping)))
    return panels

def capture_rmsf(binary,output,topology,trajectory,selection,fit,first,last,stride):
    """Render a fitted MD window where the trajectory resides; export compact results."""
    binary=Path(binary).resolve();output=Path(output).resolve();output.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory(prefix='trajcli-rmsf-') as temporary,ThreadPoolExecutor(1) as pool:
        work=Path(temporary);os.chmod(work,0o700)
        session=Session(binary,str(topology),str(trajectory),['--no-tutorial','--no-water-cache','--pbc','whole','--control-socket',str(work/'v.sock')],selection=selection,config_dir=work)
        view=Viewer(work/'v.sock',timeout=600);commands=[]
        def call(command):
            commands.append(command);future=pool.submit(view.command,command);deadline=time.monotonic()+605
            while not future.done() and time.monotonic()<deadline:session.pump(.03)
            if not future.done():raise TimeoutError(command)
            return future.result()
        try:
            for command in ['pause','background "#121212"','style surface','set quality high','set surface-spacing 1.25','set surface-opacity 1','set silhouette on','box off','reset','rotate x 18','rotate y -25','fit']:
                call(command)
            call(f'property rmsf {first} {last} {stride} '+shlex.quote(fit)+' '+shlex.quote(selection))
            call('export '+shlex.quote(str(output/'property-rmsf.png'))+' 1280 900 --overwrite')
            state=call('state');values=call('property values 0 10000')
            capture=dict(file='property-rmsf.png',structure='1XTG-derived molecular dynamics, chain A',capture='public command API; whole-molecule reconstruction; fitted MD trajectory window',version=subprocess.check_output([str(binary),'--version'],text=True).strip(),binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),inputs={Path(p).name:hashlib.sha256(Path(p).read_bytes()).hexdigest() for p in [topology,trajectory]},commands=[c.replace(str(output),'<gallery>') for c in commands if not c.startswith('export ')],property_context=state['colors']['computed'],selection=selection,fit=fit,first=first,last=last,stride=stride,frames=state['frames'],values=values)
            import MDAnalysis as mda
            universe=mda.Universe(str(topology),str(trajectory));residues=universe.select_atoms(selection).residues
            capture['source_residues']=[dict(resid=int(i),name=str(n)) for i,n in zip(residues.resids,residues.resnames)]
            universe.trajectory.close()
            (output/'property-rmsf.json').write_text(json.dumps(capture,indent=2)+'\n')
            print(json.dumps(dict(status='captured',frames=state['frames'],property_context=capture['property_context'])))
        finally:session.close()

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--binary',type=Path,required=True);p.add_argument('--output',type=Path,default=ROOT/'assets/showcase')
    p.add_argument('--rmsf-only',action='store_true');p.add_argument('--topology',type=Path);p.add_argument('--trajectory',type=Path);p.add_argument('--selection');p.add_argument('--fit');p.add_argument('--first',type=int,default=0);p.add_argument('--last',type=int);p.add_argument('--stride',type=int,default=1)
    args=p.parse_args()
    if args.rmsf_only:
        if not all([args.topology,args.trajectory,args.selection,args.fit,args.last is not None]):p.error('--rmsf-only needs topology, trajectory, selection, fit and last')
        capture_rmsf(args.binary,args.output,args.topology,args.trajectory,args.selection,args.fit,args.first,args.last,args.stride)
    else:build_properties(args.binary,args.output)
if __name__=='__main__':main()
