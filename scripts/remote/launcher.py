#!/usr/bin/env python3
"""Local drawing with a trajectory reader in one owned Slurm job."""
import argparse,json,os,shlex,shutil,signal,subprocess,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from remote.groups import choose, discovery_source, prompt, show
from remote.reader_bridge import FrameCache


def main(argv=None):
    parser=argparse.ArgumentParser(description=__doc__,add_help=False)
    parser.add_argument('--remote-host',default=os.environ.get('TRAJCLI_REMOTE_HOST'))
    parser.add_argument('--binary',type=Path)
    parser.add_argument('--ssh-config',type=Path,help='SSH configuration file (otherwise use the normal SSH config)')
    parser.add_argument('--reader-python')
    parser.add_argument('--reader-cpus',type=int,default=2)
    parser.add_argument('--reader-memory',default='6G')
    parser.add_argument('--reader-time',default='01:00:00')
    parser.add_argument('--no-stream-compression',action='store_true')
    parser.add_argument('--initial-groups',help='Comma-separated group names or space-separated numbers; overrides --select')
    parser.add_argument('--list-groups',action='store_true',help='List topology-specific initial groups and exit')
    parser.add_argument('--frame-cache-mib',type=int,default=128,help='Temporary local processed-frame cache limit; 0 disables')
    parser.add_argument('--prefetch-frames',type=int,default=4,help='Read ahead this many frames while no user frame request is waiting')
    args,viewer=parser.parse_known_args(argv)
    binary=args.binary or Path(shutil.which('trajcli') or '')
    if not binary.is_file():parser.error('Supply --binary /path/to/the/local/trajcli')
    if '--help' in viewer or '-h' in viewer:
        parser.print_help();return subprocess.call([str(binary),'--help'])
    if not args.remote_host or args.remote_host.startswith('-'):parser.error('Supply --remote-host SSH_HOST')
    if args.reader_cpus<1:parser.error('--reader-cpus must be positive')
    if args.frame_cache_mib<0 or not 0<=args.prefetch_frames<=64:parser.error('Use a nonnegative cache limit and 0–64 prefetch frames')
    if any(v.split('=',1)[0]=='--export-coordinates'for v in viewer):parser.error('Coordinate-file export is not supported in remote mode; PNG snapshots are local.')
    if any(v.split('=',1)[0] in ('--fetch','--load-state','--apply-state','--backup') for v in viewer):parser.error('Use local mode for downloads and saved-source reopening; remote mode opens explicit remote inputs.')
    # Login performs only path inspection and Slurm submission. The embedded
    # scientific worker is always started with srun in the owned allocation.
    prepare='''import json,os,pathlib,shutil,subprocess,sys
home=pathlib.Path.home()
requested=sys.argv[4]
candidates=[home/'software/TrajCLI/.venv/bin/python',home/'software/ProteinView-trajectory-20261106/.venv/bin/python']
python=requested or next((str(p) for p in candidates if p.is_file()),None)
if not python:raise SystemExit('Set --reader-python to the remote MDAnalysis interpreter')
native=home/'software/TrajCLI/bin/libtrajcli_native.so'
job=subprocess.check_output(['sbatch','--parsable','--partition=cpu','--ntasks=1','--cpus-per-task='+sys.argv[1],'--mem='+sys.argv[2],'--time='+sys.argv[3],'--job-name=trajcli-reader','--output=/dev/null','--wrap=sleep infinity'],text=True).strip().split(';')[0]
print(json.dumps(dict(job=job,python=python,native=str(native) if native.is_file() else '',source=str((home/'software/TrajCLI/current-source').resolve()))))
'''
    command=shlex.join(['python3','-c',prepare,str(args.reader_cpus),args.reader_memory,args.reader_time,args.reader_python or ''])
    ssh=['ssh',*(['-F',str(args.ssh_config.expanduser())] if args.ssh_config else []),'-T','-o','BatchMode=yes',args.remote_host]
    allocation=None
    child=None
    workspace=None
    def terminate(signum, frame):
        raise KeyboardInterrupt
    signal.signal(signal.SIGTERM,terminate)
    try:
        allocation=json.loads(subprocess.check_output([*ssh,command],text=True))
        if not allocation['job'].isdecimal():raise RuntimeError('Invalid Slurm allocation ID')
        # srun --jobid cannot attach while a submitted allocation is pending.
        wait='''import subprocess,sys,time
deadline=time.monotonic()+120
while True:
 state=subprocess.check_output(['squeue','-h','-j',sys.argv[1],'-o','%T'],text=True).strip()
 if state=='RUNNING':break
 if state not in ('PENDING','CONFIGURING'):raise RuntimeError('Reader allocation stopped: '+(state or 'not found'))
 if time.monotonic()>deadline:raise RuntimeError('Reader allocation is still pending; retry when CPU resources are available')
 time.sleep(.5)
'''
        subprocess.check_call([*ssh,shlex.join(['python3','-c',wait,allocation['job']])])
        env=dict(os.environ,TRAJCLI_LANGUAGE_PYTHON=sys.executable,TRAJCLI_REMOTE_SSH_CONFIG=str(args.ssh_config.expanduser()) if args.ssh_config else '',TRAJCLI_REMOTE_HOST=args.remote_host,
                 TRAJCLI_REMOTE_JOB=allocation['job'],TRAJCLI_REMOTE_CPUS=str(args.reader_cpus),TRAJCLI_REMOTE_PYTHON=allocation['python'],
                 TRAJCLI_REMOTE_NATIVE=allocation['native'],TRAJCLI_REMOTE_COMPRESS='0' if args.no_stream_compression else '1')
        # The viewer gives workers a short shutdown deadline. Keep the parent
        # responsible for local files even if it must forcibly stop a worker.
        workspace=FrameCache(0)
        env['TRAJCLI_FRAME_CACHE_BASE']=str(workspace.root/'frames')
        # srun waits for a pending allocation; the original trajectory paths are
        # resolved remotely by the viewer's existing embedded resolver.
        helper_script=Path(__file__).with_name('remote_python.py')
        helper=workspace.root/'reader-python'
        helper.write_text('#!/bin/sh\nexec '+shlex.join([sys.executable,str(helper_script)])+' \"$@\"\n')
        helper.chmod(0o700)
        explicit_select=any(v.split('=',1)[0]=='--select'for v in viewer)
        discovery=json.loads(subprocess.check_output([sys.executable,str(helper_script),'-c',discovery_source(),allocation['source'],json.dumps(viewer)],env=env,text=True))
        viewer=discovery['viewer']
        if args.list_groups:
            show(discovery['groups'],sys.stdout)
            return 0
        if args.initial_groups is not None or not explicit_select:
            answer=args.initial_groups
            if answer is None:
                if not sys.stdin.isatty():parser.error('Choose --initial-groups or --select for an unattended launch; --list-groups shows choices')
                def validate(expression):
                    checked=json.loads(subprocess.check_output([sys.executable,str(helper_script),'-c',discovery_source(expression),allocation['source'],json.dumps(viewer)],env=env,text=True))
                    if 'error' in checked:raise ValueError(checked['error'])
                    return checked['custom']
                selected=prompt(discovery['groups'],validate)
                if selected is None:return 0
                selection,labels=selected
            else:selection,labels=choose(discovery['groups'],answer)
            # CLI options may use either spelling; retain exactly one selection.
            cleaned=[];index=0
            while index<len(viewer):
                flag=viewer[index]
                if flag=='--select':index+=2;continue
                if flag.startswith('--select='):index+=1;continue
                cleaned.append(flag);index+=1
            viewer=[*cleaned,'--select',selection]
            print('Initial groups: '+', '.join(labels),file=sys.stderr)
        cleaned=[];index=0
        while index<len(viewer):
            flag=viewer[index]
            if flag=='--python':index+=2;continue
            if flag.startswith('--python='):index+=1;continue
            cleaned.append(flag);index+=1
        viewer=[*cleaned,'--python',str(helper)]
        env.update(TRAJCLI_FRAME_CACHE_MIB=str(args.frame_cache_mib),TRAJCLI_PREFETCH_FRAMES=str(args.prefetch_frames))
        if not any(v.split('=',1)[0]=='--threads'for v in viewer):viewer+=['--threads','2']
        if '--no-water-cache' not in viewer:viewer+=['--no-water-cache']
        print('Drawing locally; reading trajectories remotely (job '+allocation['job']+').',file=sys.stderr)
        child=subprocess.Popen([str(binary),*viewer],env=env)
        return child.wait()
    finally:
        if child and child.poll() is None:
            child.terminate()
            try:child.wait(timeout=5)
            except subprocess.TimeoutExpired:child.kill();child.wait()
        if workspace:
            workspace.close()
        if allocation:
            subprocess.run([*ssh,shlex.join(['scancel',allocation['job']])],stdout=subprocess.DEVNULL,check=False,timeout=30)


if __name__=='__main__':
    try:raise SystemExit(main())
    except KeyboardInterrupt:raise SystemExit(130)
