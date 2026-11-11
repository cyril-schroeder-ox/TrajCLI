#!/usr/bin/env python3
"""Paired PTY response timings with isolated preferences and two render threads.

First paint includes application startup. Subsequent samples measure changes in
an ANSI-decoded PTY, not physical terminal paint. No OS page cache is flushed.
Use --extra=--mode=backbone, --extra=--select=all for large synthetic inputs.
"""
import argparse,codecs,fcntl,hashlib,json,os,pty,select,statistics,struct,subprocess,sys,tempfile,termios,time
from pathlib import Path
import pyte

def stats(v):
 s=sorted(v)
 return {**{p:s[round((len(s)-1)*q)] for p,q in [('p50',.5),('p95',.95),('p99',.99)]},'worst':max(v),'mean':statistics.mean(v),'n':len(v)} if v else {}

def run(binary,top,xtc,extra,folder,repeats):
 master,slave=pty.openpty();fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack('HHHH',36,120,0,0))
 screen=pyte.Screen(120,36);stream=pyte.Stream(screen);decoder=codecs.getincrementaldecoder('utf8')()
 env=dict(os.environ,TERM='xterm-256color',TRAJCLI_NO_TUTORIAL='1',TRAJCLI_TRACE=str(folder/'trace.jsonl'),XDG_CONFIG_HOME=str(folder/'config'),XDG_STATE_HOME=str(folder/'state'),XDG_CACHE_HOME=str(folder/'cache'),OPENBLAS_NUM_THREADS='1',OMP_NUM_THREADS='1')
 env.pop('NO_COLOR',None)
 cmd=[str(binary),str(top),'--no-tutorial','--render','braille','--threads','2','--truecolor','--keyboard-layout','english','--python',sys.executable,'--materials',str(folder/'materials.json'),'--export-dir',str(folder),*extra]
 if xtc:cmd+=['--trajectory',str(xtc),'--no-water-cache']
 start=time.perf_counter();proc=subprocess.Popen(cmd,stdin=slave,stdout=slave,stderr=slave,start_new_session=True,env=env,cwd=folder);os.close(slave)
 arrivals=[];total_bytes=0
 def pump(duration=.002):
  nonlocal total_bytes
  until=time.perf_counter()+duration
  while time.perf_counter()<until:
   if select.select([master],[],[],max(0,min(.002,until-time.perf_counter())))[0]:
    try:data=os.read(master,1<<20)
    except OSError:return
    if not data:return
    total_bytes+=len(data);arrivals.append((time.perf_counter()-start,len(data)));stream.feed(decoder.decode(data))
 def text():return '\n'.join(screen.display)
 def signature():return hash(tuple((c.data,c.fg,c.bg) for y in range(2,31) for c in screen.buffer[y].values()))
 def wait(predicate,timeout=120):
  end=time.perf_counter()+timeout
  while time.perf_counter()<end:
   pump()
   if predicate():return
   if proc.poll() is not None:break
  raise AssertionError(text())
 def response(data,predicate):
  t=time.perf_counter();os.write(master,data);wait(predicate);return 1000*(time.perf_counter()-t)
 result={};series={}
 try:
  wait(lambda:'quit' in text());result['first_view_ms']=1000*(time.perf_counter()-start)
  pump(1.1) # finish silent capability probe; measure warm interaction independently
  for phase,data in [('single_left',b'\x1b[D'),('wheel',b'\x1b[<64;50;15M')]:
   vals=[]
   for i in range(repeats):
    before=signature();vals.append(response(data,lambda:signature()!=before));pump(.025)
   series[phase]=vals
  # Deterministic repeats and direction reversal. Preserve the complete input schedule.
  for phase,key in [('repeat',b'\x1b[D'),('direction_change',b'\x1b[C')]:
   base=time.perf_counter();old=signature();sent=[];changes=[]
   for i in range(30):
    at=base+i/30
    while time.perf_counter()<at:pump(min(.002,at-time.perf_counter()))
    sent.append(time.perf_counter()-start);os.write(master,key)
    pump(.002);new=signature()
    if new!=old:changes.append(time.perf_counter()-start);old=new
   stop=time.perf_counter();end=stop+.5
   while time.perf_counter()<end:
    pump();new=signature()
    if new!=old:changes.append(time.perf_counter()-start);old=new
   result[phase]={'sent_at_s':sent,'changed_at_s':changes,'stop_tail_ms':max(0,1000*(changes[-1]-(stop-start))) if changes else None}
  os.write(master,b'\x1b[<0;40;15M');pump(.04)
  vals=[]
  for i in range(repeats):
   before=signature();x=41+i%30;vals.append(response(f'\x1b[<32;{x};15M'.encode(),lambda:signature()!=before));pump(.025)
  os.write(master,b'\x1b[<0;70;15m');pump(.03);series['drag']=vals
  vals=[]
  for i in range(repeats):
   vals.append(response(b'D',lambda:'Viewer settings' in text()));response(b'\x1b',lambda:'Viewer settings' not in text());pump(.025)
  series['menu']=vals
  os.write(master,b'\x18')
  deadline=time.perf_counter()+10
  usage=None
  while time.perf_counter()<deadline:
   pump()
   pid,status,usage=os.wait4(proc.pid,os.WNOHANG)
   if pid:proc.returncode=os.waitstatus_to_exitcode(status);break
  assert proc.returncode==0,proc.returncode
  result.update(latency_ms={k:stats(v) for k,v in series.items()},samples_ms=series,bytes=total_bytes,peak_rss_bytes=usage.ru_maxrss*(1 if sys.platform=='darwin' else 1024),cpu_s=usage.ru_utime+usage.ru_stime)
  if (folder/'trace.jsonl').exists():
   trace=[json.loads(l) for l in (folder/'trace.jsonl').read_text().splitlines()]
   result['queue_ms']=stats([r['queue_us']/1000 for r in trace if r['type']=='input'])
   frames=[r for r in trace if r['type']=='frame']
   result['stages_ms']={name:stats([r['stages_us'][i]/1000 for r in frames]) for i,name in enumerate(['pre_input','dispatch','updates','secondary','mesh','draw'])}
   result['trace_frames']=len(frames)
   waiting=[];completed=[]
   for row in trace:
    if row['type']=='input' and row['kind']!='graphics':waiting.append(row)
    elif row['type']=='frame':
     completed.extend((row['at_us']-(event['at_us']-event['queue_us']))/1000 for event in waiting)
     waiting.clear()
   result['received_to_written_frame_ms']=stats(completed)
  return result
 finally:
  if proc.returncode is None:proc.kill();proc.wait()
  os.close(master)

p=argparse.ArgumentParser();p.add_argument('--binary',type=Path,required=True);p.add_argument('--baseline',type=Path);p.add_argument('--topology',type=Path,required=True);p.add_argument('--trajectory',type=Path);p.add_argument('--output',type=Path,required=True);p.add_argument('--rounds',type=int,default=3);p.add_argument('--repeats',type=int,default=20);p.add_argument('--extra',action='append',default=[]);a=p.parse_args()
a.output=a.output.resolve();a.output.parent.mkdir(parents=True,exist_ok=True)
bins={'baseline':a.baseline.resolve(),'current':a.binary.resolve()} if a.baseline else {'current':a.binary.resolve()}
result={'scope':'120x36 truecolour Braille; two renderer threads; PTY decoded viewport changes, not physical display paint; isolated prefs; first process and warm runs, no OS cache flush','topology':str(a.topology),'trajectory':str(a.trajectory),'extra':a.extra,'binaries':{k:{'path':str(v),'sha256':hashlib.sha256(v.read_bytes()).hexdigest()} for k,v in bins.items()},'runs':[]}
for i in range(a.rounds):
 for name in (list(bins) if i%2==0 else list(bins)[::-1]):
  folder=a.output.parent/(a.output.stem+f'-{i}-{name}');folder.mkdir(exist_ok=True)
  row=run(bins[name],a.topology.resolve(),a.trajectory.resolve() if a.trajectory else None,a.extra,folder,a.repeats)
  result['runs'].append({'round':i,'version':name,**row});a.output.write_text(json.dumps(result,indent=2)+'\n');print(name,i,json.dumps(row['latency_ms']),flush=True)
