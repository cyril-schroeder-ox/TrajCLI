#!/usr/bin/env python3
"""Capture molecular-property comparisons through the public viewer API."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import time

from PIL import Image
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'python'))
from trajcli import Viewer
from check_tui import Session
from build_showcase import contact_sheet

def build_properties(binary,output,python=None):
    binary=Path(binary).resolve();output=Path(output).resolve();output.mkdir(parents=True,exist_ok=True)
    if python and Path(python).resolve()!=Path(sys.executable).resolve():
        subprocess.run([python,__file__,'--binary',str(binary),'--output',str(output)],check=True);return
    panels=[];captures=[]
    version=subprocess.check_output([str(binary),'--version'],text=True).strip();digest=hashlib.sha256(binary.read_bytes()).hexdigest()
    with tempfile.TemporaryDirectory(prefix='trajcli-property-gallery-') as temporary,ThreadPoolExecutor(1) as pool:
        work=Path(temporary);os.chmod(work,0o700);top=work/'1UBQ.pdb';shutil.copyfile(ROOT/'examples/1UBQ.pdb',top)
        session=Session(binary,str(top),None,['--no-tutorial','--no-water-cache','--no-terminal-title','--pbc','none','--control-socket',str(work/'viewer.sock')])
        view=Viewer(work/'viewer.sock',timeout=180)
        commands=[]
        def call(command):
            commands.append(command);future=pool.submit(view.command,command);deadline=time.monotonic()+185
            while not future.done() and time.monotonic()<deadline:session.pump(.03)
            if not future.done():raise TimeoutError(command)
            return future.result()
        def scene():
            for command in ['pause','background "#121212"','style surface','set quality high','set surface-spacing 1.25','set surface-opacity 1','set silhouette on','set brightness 1','box off','reset','rotate x 18','rotate y -25','fit']:
                call(command)
        try:
            scene()
            specifications=[('hydrophobicity','Hydrophobicity','color hydrophobicity'),('charge','Residue charge','color charge'),('electrostatic','Potential · formal approximation','color potential'),('bfactor','B-factor','color bfactor'),('sasa','Relative solvent accessibility','property sasa')]
            for name,label,command in specifications:
                call(command)
                if name=='bfactor':call('colormap viridis')
                target=output/f'property-{name}.png';call('export '+shlex.quote(str(target))+' 1280 900 --overwrite')
                panels.append((label,target));captures.append(dict(file=target.name,structure='1UBQ.pdb',capture='public command API and molecular pixel renderer',commands=[c.replace(str(output),'<gallery>') for c in commands],property_context=call('state')['colors']['computed']))
            target=output/'property-rmsf.png'
            provenance=output/'property-rmsf.json'
            if not target.is_file() or not provenance.is_file():
                raise ValueError('Capture an MD panel with --rmsf-only first, then place property-rmsf.png and property-rmsf.json in the output directory')
            panels.append(('RMSF · molecular dynamics',target))
            captures.append(json.loads(provenance.read_text()))
        finally:session.close()
    contact_sheet(panels,output/'properties.png',columns=2,tight=True)
    manifest_path=output/'manifest.json'
    if manifest_path.exists():
        manifest=json.loads(manifest_path.read_text());by_name={c['file']:c for c in manifest['captures']}
        for capture in captures:capture.update(version=version,binary_sha256=digest);by_name[capture['file']]=capture
        manifest['captures']=list(by_name.values());manifest['version']=version;manifest['binary_sha256']=digest;manifest['capture_versions']=sorted({c.get('version',version) for c in manifest['captures']})
        for name in ['1UBQ.pdb']:manifest['inputs'][name]=hashlib.sha256((ROOT/'examples'/name).read_bytes()).hexdigest()
        for path in [*(p for _,p in panels),output/'properties.png']:
            with Image.open(path) as image:manifest['images'][path.name]=dict(sha256=hashlib.sha256(path.read_bytes()).hexdigest(),bytes=path.stat().st_size,size=list(image.size),frames=1)
        manifest_path.write_text(json.dumps(manifest,indent=2)+'\n')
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
