#!/usr/bin/env python3
"""PTY first-motion, deterministic repeats, backlog/order, text and mouse checks.

The deadline is a regression guard on the small fixture, not a display-paint
benchmark or a claim about physical keyboard-repeat settings.
"""
import argparse,gzip,hashlib,importlib.util,json,os,time
from pathlib import Path
import numpy as np
ROOT=Path(__file__).resolve().parents[1]
def module(name,path):
 spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
 p=argparse.ArgumentParser();p.add_argument('--binary',type=Path,required=True);a=p.parse_args()
 gallery=module('gallery',ROOT/'scripts/build_showcase.py');controls=module('controls',ROOT/'scripts/check_view_controls.py')
 s=gallery.TerminalCapture(a.binary.resolve(),'4HHB.pdb','braille',python=os.sys.executable,columns=120,rows=36,extra=('--threads','2'))
 checks=[];LEFT,RIGHT,UP,DOWN=b'\x1b[D',b'\x1b[C',b'\x1b[A',b'\x1b[B'
 def signature():return hash(tuple((c.data,c.fg,c.bg) for y in range(2,31) for c in s.screen.buffer[y].values()))
 def wait(pred,timeout=10):
  deadline=time.monotonic()+timeout
  while time.monotonic()<deadline:
   s.pump(.002)
   if pred():return
   assert s.process.poll() is None,'Viewer stopped'
  raise AssertionError('\n'.join(s.screen.display))
 os.set_blocking(s.master,False)
 def send(data):
  # Drain output while supplying a paste. A blocking PTY write here would
  # deadlock the harness against the viewer's bounded output/input buffers.
  view=memoryview(data)
  while view:
   try:view=view[os.write(s.master,view):]
   except BlockingIOError:s.pump(.002)
 def save(name):
  send(b'S\x0e'+name.encode()+b'\r');path=Path(s.temporary.name)/'trajcli-views'/(name+'.pvstate.json.gz')
  wait(path.exists);wait(lambda:'Saved trajcli-views/'+name in '\n'.join(s.screen.display));send(b'\x1b');s.pump(.08)
  return json.loads(gzip.decompress(path.read_bytes()))
 def rotation(axis,angle):
  c,v=np.cos(angle),np.sin(angle)
  return (np.array([[1,0,0],[0,c,-v],[0,v,c]]),np.array([[c,0,v],[0,1,0],[-v,0,c]]))[axis]
 expected=np.eye(3)
 def add(key):
  nonlocal expected
  axis,angle={LEFT:(1,.1),RIGHT:(1,-.1),UP:(0,-.1),DOWN:(0,.1)}[key];expected=rotation(axis,angle)@expected
 try:
  s.pump(1.05)
  old=signature();begin=time.monotonic();send(LEFT);add(LEFT);wait(lambda:signature()!=old)
  first=time.monotonic()-begin;assert first<.25,('initial pause',first)
  checks.append('single tap produces molecular motion within 250 ms after idle')
  for key in (LEFT,RIGHT):
   changed=[];old=signature();begin=time.monotonic()
   for i in range(30):
    deadline=begin+i/30
    while time.monotonic()<deadline:
     s.pump(.002);new=signature()
     if new!=old:changed.append(time.monotonic());old=new
    send(key);add(key)
   stop=time.monotonic();last=stop
   while time.monotonic()<stop+.6:
    s.pump(.002);new=signature()
    if new!=old:changed.append(time.monotonic());old=new;last=time.monotonic()
   assert len(changed)>=12,('motion collapsed into bursts',len(changed))
   assert max(np.diff(changed),default=0)<.5,('motion stalled',changed)
   assert last-stop<.5,('late catch-up after input stopped',last-stop)
   frozen=signature();s.pump(.12);assert signature()==frozen,'rotation continued after the final repeat'
  # Deliberately split an arrow after Esc, as a short SSH/PTY read can do.
  old=signature();send(b'\x1b');s.pump(.004);send(b'[D');add(LEFT);wait(lambda:signature()!=old)
  send(b'\x1b[1;1:2D\x1b[1;1:3D');add(LEFT);s.pump(.08)
  state=save('repeats');np.testing.assert_allclose(controls.orientation(state['camera']),expected,atol=1e-10)
  checks.append('30 Hz repeats, abrupt reversal and stop retain incremental motion, no 500 ms stalls or delayed catch-up; independent camera matrix matches every step')
  # More than the entire bounded queue, followed by a modal command and a
  # complete filename. These are ordering barriers, not coalescible input.
  keys=[LEFT,UP,RIGHT,DOWN]*256
  old=signature();begin=time.monotonic();send(b''.join(keys)+b'H'+b'abcdefghij'*20+b'.png\r')
  for key in keys:add(key)
  wait(lambda:signature()!=old);assert time.monotonic()-begin<.5,'backlog starved feedback'
  target=Path(s.temporary.name)/('abcdefghij'*20+'.png');wait(target.exists,30)
  wait(lambda:'Saved ' in '\n'.join(s.screen.display));send(b'\x1b');s.pump(.08)
  state=save('backlog');np.testing.assert_allclose(controls.orientation(state['camera']),expected,atol=1e-9)
  checks.append('1024 mixed rotation actions survive backpressure in order, with early feedback; the following screenshot command and 204-character filename are exact')
  before=state['camera']['zoom']
  send(b'\x1b[<64;50;15M'*20);s.pump(.15);state=save('wheel')
  assert abs(state['camera']['zoom']/before-1.1**20)<1e-10,'relative wheel amounts were dropped'
  # Releasing the drag must be observed before the next unrelated drag packet.
  send(b'\x1b[<0;40;15M\x1b[<32;45;17M\x1b[<0;45;17m');s.pump(.1);drag=save('released')
  send(b'\x1b[<32;65;25M');s.pump(.1);after=save('after-release')
  np.testing.assert_allclose(controls.orientation(drag['camera']),controls.orientation(after['camera']),atol=1e-12)
  checks.append('all 20 wheel increments are retained; release orders the end of a mouse drag')
  print(json.dumps(dict(status='passed',first_motion_ms=first*1000,checks=checks)))
 finally:s.close()
if __name__=='__main__':main()
