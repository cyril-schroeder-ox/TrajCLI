#!/usr/bin/env python3
"""Measure complete Kitty image payloads in an isolated PTY and hash RGBA.

Emulated protocol replies and 6x12 cell metrics; 120x36 cells and two threads.
Excludes SSH and physical paint. Run repeatedly in alternating binary order.
"""
import argparse,fcntl,hashlib,json,os,pty,re,select,struct,subprocess,sys,tempfile,termios,time,zlib,base64,statistics
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--binary',type=Path,required=True);p.add_argument('--topology',type=Path,required=True);p.add_argument('--output',type=Path,required=True);p.add_argument('--samples',type=int,default=20);a=p.parse_args();a.output=a.output.resolve();folder=a.output.parent/a.output.stem;folder.mkdir(exist_ok=True)
m,s=pty.openpty();fcntl.ioctl(s,termios.TIOCSWINSZ,struct.pack('HHHH',36,120,0,0))
env=dict(os.environ,TERM='xterm-256color',TRAJCLI_TRACE=str(folder/'trace.jsonl'),XDG_CONFIG_HOME=str(folder/'config'),XDG_STATE_HOME=str(folder/'state'),XDG_CACHE_HOME=str(folder/'cache'),TRAJCLI_NO_TUTORIAL='1',OPENBLAS_NUM_THREADS='1',OMP_NUM_THREADS='1');env.pop('NO_COLOR',None)
cmd=[str(a.binary.resolve()),str(a.topology.resolve()),'--render','braille','--threads','2','--truecolor','--keyboard-layout','english','--materials',str(folder/'materials.json'),'--export-dir',str(folder)]
proc=subprocess.Popen(cmd,stdin=s,stdout=s,stderr=s,start_new_session=True,env=env,cwd=folder);os.close(s)
data=bytearray();pending=bytearray();frames=[];parts=bytearray();first_part=None
pat=re.compile(rb'\x1b_G([^;]*);([^\x1b]*)\x1b\\')
def pump(secs=.002):
 global first_part,parts
 end=time.perf_counter()+secs
 while time.perf_counter()<end:
  if select.select([m],[],[],max(0,min(.002,end-time.perf_counter())))[0]:
   try:c=os.read(m,1<<20)
   except OSError:return
   if not c:return
   data.extend(c);pending.extend(c)
   for match in list(pat.finditer(pending)):
    hdr,payload=match.groups()
    if b'a=T,U=1' in hdr:parts.clear();first_part=time.perf_counter()
    if first_part is not None:
     parts.extend(payload)
     if b'm=0' in hdr:
      # Hash actual decoded pixels, outside the response timestamp.
      at=time.perf_counter();raw=zlib.decompress(base64.b64decode(parts));frames.append({'at':at,'sha256':hashlib.sha256(raw).hexdigest(),'bytes':len(raw),'first':first_part});first_part=None
   last=pending.rfind(b'\x1b\\')
   if last>=0:del pending[:last+2]
def wait(pred):
 end=time.perf_counter()+90
 while time.perf_counter()<end:
  pump()
  if pred():return
  if proc.poll() is not None:break
 raise AssertionError(bytes(data[-3000:]))
try:
 wait(lambda:b'quit' in data);os.write(m,b'\x1b[6;12;6t\x1b_Gi=31;OK\x1b\\\x1b[0n');pump(.05);os.write(m,b'\x10');wait(lambda:len(frames)>0)
 start=time.perf_counter();pump(1.5);idle=time.perf_counter()-start
 lat=[]
 for i in range(a.samples):
  n=len(frames);t=time.perf_counter();os.write(m,b'\x1b[D');wait(lambda:len(frames)>n);lat.append((frames[-1]['at']-t)*1000);pump(.04)
 # Open/close menu without changing molecular appearance; time explicit settings acknowledgement.
 menus=[]
 for i in range(10):
  data.clear();t=time.perf_counter();os.write(m,b'D');wait(lambda:b'Viewer settings' in data);menus.append((time.perf_counter()-t)*1000);os.write(m,b'\x1b');pump(.05)
 os.write(m,b'\x18');end=time.perf_counter()+10
 while time.perf_counter()<end:
  pump();pid,status,usage=os.wait4(proc.pid,os.WNOHANG)
  if pid:proc.returncode=os.waitstatus_to_exitcode(status);break
 assert proc.returncode==0
 trace=[json.loads(l) for l in (folder/'trace.jsonl').read_text().splitlines()];draws=[r['stages_us'][5]/1000 for r in trace if r['type']=='frame'];queue=[r['queue_us']/1000 for r in trace if r['type']=='input']
 def stats(v):
  v=sorted(v);return {**{k:v[round((len(v)-1)*q)] for k,q in [('p50',.5),('p95',.95),('p99',.99)]},'worst':max(v),'mean':statistics.mean(v),'n':len(v)}
 result=dict(binary_sha256=hashlib.sha256(a.binary.read_bytes()).hexdigest(),scope='120x36 PTY, emulated Kitty 6x12 cell metrics, 2 threads, image completion is final compressed payload in PTY, excludes SSH and physical paint',latency_ms=stats(lat),menu_ms=stats(menus),draw_ms=stats(draws),queue_ms=stats(queue),latency_samples_ms=lat,cpu_s=usage.ru_utime+usage.ru_stime,peak_rss_bytes=usage.ru_maxrss*(1 if sys.platform=='darwin' else 1024),images=frames,frame_traces=len(draws))
 a.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({k:v for k,v in result.items() if k not in ['images','latency_samples_ms']}))
finally:
 if proc.returncode is None:proc.kill();proc.wait()
 os.close(m)
