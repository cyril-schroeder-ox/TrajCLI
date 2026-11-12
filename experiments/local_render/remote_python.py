#!/usr/bin/env python3
"""Experimental local-viewer transport: identical reader, owned Slurm, SSH.

Only selected metadata/requested frames return. The Slurm output PTY is set raw
before any output; SSH itself uses pipes. Optional zlib preserves every byte.
"""
import base64,json,os,shlex,subprocess,sys,time,zlib
args=sys.argv[1:]
if '-c' not in args:raise SystemExit('Expected the viewer embedded Python command')
i=args.index('-c');source=args[i+1];arguments=args[i+2:]
remote_python=os.environ['TRAJCLI_REMOTE_PYTHON']
remote_native=os.environ.get('TRAJCLI_REMOTE_NATIVE','')
host=os.environ['TRAJCLI_REMOTE_HOST']
if not host or host.startswith('-'):raise SystemExit('Invalid remote SSH host')
compressed=os.environ.get('TRAJCLI_REMOTE_COMPRESS','1')=='1'
bootstrap='''import os,sys,tempfile,base64,zlib,tty
for fd in (0,1):
 if os.isatty(fd):tty.setraw(fd)
original_stdout=sys.stdout
class Wire:
 def __init__(self):self.encoder=zlib.compressobj(1);self.finished=False
 @property
 def buffer(self):return self
 def write(self,data):
  count=len(data)
  if isinstance(data,str):data=data.encode("utf8")
  original_stdout.buffer.write(self.encoder.compress(data));return count
 def flush(self):
  if not self.finished:
   original_stdout.buffer.write(self.encoder.flush(zlib.Z_SYNC_FLUSH));original_stdout.buffer.flush()
 def finish(self):
  original_stdout.buffer.write(self.encoder.flush(zlib.Z_FINISH));original_stdout.buffer.flush();self.finished=True
wire=Wire() if COMPRESSED else None
if wire:sys.stdout=wire
try:
 with tempfile.TemporaryDirectory(prefix="trajcli-remote-reader-") as workspace:
  if "--cache-workspace" in sys.argv:
   index=sys.argv.index("--cache-workspace");sys.argv[index+1]=workspace
  source=zlib.decompress(base64.b64decode(PAYLOAD)).decode("utf8")
  exec(compile(source,"<trajcli-embedded-remote>","exec"),{"__name__":"__main__"})
finally:
 if wire:wire.finish();sys.stdout=original_stdout
'''.replace('COMPRESSED',repr(compressed)).replace('PAYLOAD',repr(base64.b64encode(zlib.compress(source.encode(),1)).decode()))
job=os.environ['TRAJCLI_REMOTE_JOB']
if not job.isdecimal():raise SystemExit('Expected the owned Slurm job ID')
cpus=os.environ.get('TRAJCLI_REMOTE_CPUS','2')
if not cpus.isdecimal() or int(cpus)<1:raise SystemExit('Expected a positive reader CPU count')
env=['OPENBLAS_NUM_THREADS=1','OMP_NUM_THREADS=1','PYTHONWARNINGS=ignore','TRAJCLI_NATIVE_PBC='+remote_native]
command=shlex.join(['srun','--jobid='+job,'--ntasks=1','--nodes=1','--overlap','--exact','--cpus-per-task='+cpus,'--unbuffered','--error=all','--kill-on-bad-exit=1','env',*env,remote_python,'-u','-c',bootstrap,*arguments])
start=time.monotonic();p=subprocess.Popen(['ssh','-T','-o','BatchMode=yes',host,command],stdout=subprocess.PIPE)
decoder=zlib.decompressobj() if compressed else None
wire_bytes=decoded_bytes=0

def emit(data):
 global decoded_bytes
 decoded_bytes+=len(data);view=memoryview(data)
 while view:view=view[os.write(1,view):]
try:
 while True:
  chunk=os.read(p.stdout.fileno(),65536)
  if not chunk:break
  wire_bytes+=len(chunk)
  if decoder:
   data=decoder.decompress(chunk,65536)
   while data:
    emit(data);data=decoder.decompress(decoder.unconsumed_tail,65536)
  else:emit(chunk)
 status=p.wait()
 if decoder and status==0 and (not decoder.eof or decoder.unused_data):raise RuntimeError('Incomplete or trailing compressed stream')
 stats=os.environ.get('TRAJCLI_REMOTE_STATS')
 if stats:
  with open(stats,'a') as f:f.write(json.dumps(dict(compressed=compressed,wire_bytes=wire_bytes,decoded_bytes=decoded_bytes,seconds=time.monotonic()-start,exit=status))+'\n')
 raise SystemExit(status)
finally:
 if p.poll() is None:p.terminate();p.wait(timeout=5)
