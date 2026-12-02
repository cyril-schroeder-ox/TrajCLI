#!/usr/bin/env python3
"""Run the maintained synthetic PTY regressions against one exact viewer binary.

Developer-only: use a Python environment with MDAnalysis, pyte, NumPy and Pillow.
The child sessions isolate their preferences and never open user trajectories.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import time

ROOT=Path(__file__).resolve().parents[1]
SUITES=('looping','bindings','tui','menu_navigation','shortcuts','properties_materials',
        'nucleotides_layers','elements','colours','visual_styles','states','view_controls',
        'loading_workflows','navigation_data','graphics','guide_glow','text_editing','coordinate_exports','tutorial_molecules','menu_consistency','property_maps','picking','periodic_images','search_layout','rename','interaction','menu_back','menu_forward','startup_response','visibility','commands','command_coverage')

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',required=True,type=Path)
    parser.add_argument('--output',required=True,type=Path)
    parser.add_argument('--suite',choices=SUITES,action='append',help='Restrict to named suites; repeat to select several')
    parser.add_argument('--jobs',type=int,choices=(1,2),default=2)
    args=parser.parse_args();binary=args.binary.resolve();output=args.output.resolve();output.parent.mkdir(parents=True,exist_ok=True)
    logs=output.parent/(output.stem+'-logs');logs.mkdir(exist_ok=True)
    version=subprocess.check_output([str(binary),'--version'],text=True).strip()
    report=dict(binary=str(binary),version=version,binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),status='running',results=[])
    def check(name):
        start=time.monotonic();script='check_'+name+'.py'
        try:
            run=subprocess.run([sys.executable,str(ROOT/'scripts'/script),'--binary',str(binary)],capture_output=True,text=True,
                               env=dict(os.environ,OPENBLAS_NUM_THREADS='1',OMP_NUM_THREADS='1',PYTHONWARNINGS='ignore',TRAJCLI_NO_TUTORIAL='1'),timeout=420)
            (logs/(script+'.log')).write_text(run.stdout+run.stderr)
            result=dict(suite=name,status='passed' if run.returncode==0 else 'failed',seconds=round(time.monotonic()-start,2))
            if run.returncode==0:result['details']=json.loads(run.stdout.strip().splitlines()[-1])
            else:result['error']=(run.stdout+run.stderr)[-2000:]
        except subprocess.TimeoutExpired as error:
            (logs/(script+'.log')).write_bytes((error.stdout or b'')+(error.stderr or b''))
            result=dict(suite=name,status='failed',error='Suite exceeded 420 seconds')
        except Exception as error:result=dict(suite=name,status='failed',error=str(error))
        print(name+': '+result['status'],flush=True);return result
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        for future in as_completed([pool.submit(check,name) for name in dict.fromkeys(args.suite or SUITES)]):
            report['results'].append(future.result());output.write_text(json.dumps(report,indent=2)+'\n')
    report['status']='passed' if all(r['status']=='passed' for r in report['results']) else 'failed'
    if hashlib.sha256(binary.read_bytes()).hexdigest()!=report['binary_sha256']:
        report['status']='failed';report['error']='Binary changed during the regression run; rerun against one fixed build'
    output.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(dict(status=report['status'],suites=len(report['results']),report=str(output))))
    return report['status']!='passed'
if __name__=='__main__':raise SystemExit(main())
