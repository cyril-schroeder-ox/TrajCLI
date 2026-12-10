#!/usr/bin/env python3
"""Local-viewer transport: identical reader, owned Slurm, SSH.

Only selected metadata/requested frames return. The Slurm output PTY is set raw
before any output; SSH itself uses pipes. Optional zlib preserves every byte.
"""
import os,shlex,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
args=sys.argv[1:]
if '-c' not in args:raise SystemExit('Expected the viewer embedded Python command')
i=args.index('-c');source=args[i+1];arguments=args[i+2:]
remote_python=os.environ['TRAJCLI_REMOTE_PYTHON']
remote_native=os.environ.get('TRAJCLI_REMOTE_NATIVE','')
host=os.environ['TRAJCLI_REMOTE_HOST']
if not host or host.startswith('-'):raise SystemExit('Invalid remote SSH host')
compressed=os.environ.get('TRAJCLI_REMOTE_COMPRESS','1')=='1'
from remote.reader_bridge import bootstrap, bridge
worker=bootstrap(source,compressed)
job=os.environ['TRAJCLI_REMOTE_JOB']
if not job.isdecimal():raise SystemExit('Expected the owned Slurm job ID')
cpus=os.environ.get('TRAJCLI_REMOTE_CPUS','2')
if not cpus.isdecimal() or int(cpus)<1:raise SystemExit('Expected a positive reader CPU count')
env=['OPENBLAS_NUM_THREADS=1','OMP_NUM_THREADS=1','PYTHONWARNINGS=ignore','TRAJCLI_NATIVE_PBC='+remote_native]
command=shlex.join(['srun','--jobid='+job,'--ntasks=1','--nodes=1','--overlap','--exact','--cpus-per-task='+cpus,'--unbuffered','--error=all','--kill-on-bad-exit=1','env',*env,remote_python,'-u','-c',worker,*arguments])
import signal
signal.signal(signal.SIGTERM,lambda *_:sys.exit(143))
raise SystemExit(bridge(['ssh',*(['-F',os.environ['TRAJCLI_REMOTE_SSH_CONFIG']] if os.environ.get('TRAJCLI_REMOTE_SSH_CONFIG') else []),'-T','-o','BatchMode=yes',host,command],compressed,arguments))
