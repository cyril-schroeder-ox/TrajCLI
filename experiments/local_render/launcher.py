#!/usr/bin/env python3
"""Experimental local drawing with a trajectory reader in one owned Slurm job."""
import argparse,json,os,shlex,shutil,signal,subprocess,sys
from pathlib import Path


def main():
    parser=argparse.ArgumentParser(description=__doc__,add_help=False)
    parser.add_argument('--remote-host',default=os.environ.get('TRAJCLI_REMOTE_HOST'))
    parser.add_argument('--binary',type=Path)
    parser.add_argument('--reader-python')
    parser.add_argument('--reader-cpus',type=int,default=2)
    parser.add_argument('--reader-memory',default='6G')
    parser.add_argument('--reader-time',default='01:00:00')
    parser.add_argument('--no-stream-compression',action='store_true')
    args,viewer=parser.parse_known_args()
    binary=args.binary or Path(shutil.which('trajcli') or '')
    if not binary.is_file():parser.error('Supply --binary /path/to/the/local/trajcli')
    if '--help' in viewer or '-h' in viewer:
        parser.print_help();return subprocess.call([str(binary),'--help'])
    if not args.remote_host or args.remote_host.startswith('-'):parser.error('Supply --remote-host SSH_HOST')
    if args.reader_cpus<1:parser.error('--reader-cpus must be positive')
    if '--export-coordinates' in viewer:parser.error('Coordinate-file export is not supported by this trial; PNG snapshots are local.')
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
print(json.dumps(dict(job=job,python=python,native=str(native) if native.is_file() else '')))
'''
    command=shlex.join(['python3','-c',prepare,str(args.reader_cpus),args.reader_memory,args.reader_time,args.reader_python or ''])
    ssh=['ssh','-T','-o','BatchMode=yes',args.remote_host]
    allocation=None
    child=None
    def terminate(signum, frame):
        raise KeyboardInterrupt
    signal.signal(signal.SIGTERM,terminate)
    try:
        allocation=json.loads(subprocess.check_output([*ssh,command],text=True))
        if not allocation['job'].isdecimal():raise RuntimeError('Invalid Slurm allocation ID')
        env=dict(os.environ,TRAJCLI_REMOTE_HOST=args.remote_host,
                 TRAJCLI_REMOTE_JOB=allocation['job'],TRAJCLI_REMOTE_CPUS=str(args.reader_cpus),TRAJCLI_REMOTE_PYTHON=allocation['python'],
                 TRAJCLI_REMOTE_NATIVE=allocation['native'],TRAJCLI_REMOTE_COMPRESS='0' if args.no_stream_compression else '1')
        # srun waits for a pending allocation; the original trajectory paths are
        # resolved remotely by the viewer's existing embedded resolver.
        helper=Path(__file__).with_name('remote_python.py')
        if '--python' in viewer:viewer[viewer.index('--python')+1]=str(helper)
        else:viewer+=['--python',str(helper)]
        if '--threads' not in viewer:viewer+=['--threads','2']
        if '--no-water-cache' not in viewer:viewer+=['--no-water-cache']
        print('Drawing locally; reading trajectories remotely (job '+allocation['job']+').',file=sys.stderr)
        child=subprocess.Popen([str(binary),*viewer],env=env)
        return child.wait()
    finally:
        if child and child.poll() is None:
            child.terminate()
            try:child.wait(timeout=5)
            except subprocess.TimeoutExpired:child.kill();child.wait()
        if allocation:
            subprocess.run([*ssh,shlex.join(['scancel',allocation['job']])],stdout=subprocess.DEVNULL,check=False,timeout=30)


if __name__=='__main__':
    try:raise SystemExit(main())
    except KeyboardInterrupt:raise SystemExit(130)
