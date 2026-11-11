#!/usr/bin/env python3
"""Real PTY endpoint tests: actual reader/viewer, not only the frame-index helper."""
import argparse, importlib.util, json, os, re, time, shutil
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ESC,DOWN,RIGHT='\x1b','\x1b[B','\x1b[C'
def module(name,path):
    s=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True,type=Path);args=p.parse_args();args.binary=args.binary.resolve();f=module('f',ROOT/'tests/trajectory/test_reader.py').ReaderTests;tui=module('tui',ROOT/'scripts/check_tui.py');f.setUpClass();previous=Path.cwd();os.chdir(f.root);session=None;checks=[]
    def start(extra=()):return tui.Session(args.binary.resolve(),f.top,f.xtc,('--speed','2',*extra))
    def at(frame, total=16, playing=None):
        deadline=time.monotonic()+20
        while time.monotonic()<deadline:
            session.pump(.025);line=session.screen.display[0]
            if re.search(rf'(?<!\d){frame}/{total}(?!\d)',line) and (playing is None or ('PLAY ' if playing else 'PAUSE') in line):return
        raise AssertionError(f'Expected {frame}/{total} playing={playing}: '+session.screen.display[0])
    def seek(frame,total=16):session.send('t'+str(frame)+'\r');at(frame,total,False)
    try:
        session=start();assert 'forward loop' in session.screen.display[0]
        seek(16);session.send(' ');at(1,playing=True);at(2,playing=True)
        session.send(' ');seek(1);session.send('R');at(16,playing=True);at(15,playing=True)
        session.send(' ');seek(1);session.send('\x0b17\r');session.wait('stride 17');session.send('F');at(16,playing=True);at(1,playing=True);at(16,playing=True)
        session.send(' ');session.send('\x0b\x151\r');session.wait('stride 1')
        checks.append('Fresh launch loops by default; forward final→first and reverse first→final keep PLAY; oversized strides visit both endpoints and continue across repeated loops')
        seek(16);session.send('\x0c');session.wait('forward once');session.send(' ');at(16,playing=False)
        session.send('\x0c ');at(1,playing=True)
        session.send(' ');seek(1);session.send('\x0cR');at(1,playing=False);session.send('\x0cR');at(2,playing=True)
        session.send(' ')
        checks.append('Explicit once mode alone stops at endpoints in either direction; Ctrl+L followed by play resumes wrapping')
        second=f.root/'second.xtc';shutil.copyfile(f.xtc,second)
        session.send('\x0f'+RIGHT+DOWN*2+str(second)+'\r');session.wait('Review files');session.send('\r');session.wait('Trajectories loaded');session.send(ESC);session.wait('/32')
        seek(16,32);session.send('F');at(17,32,True);session.wait('second.xtc:');session.send(' ')
        seek(32,32);session.send(' ');at(1,32,True);session.send(' ')
        checks.append('Appended trajectories cross their source boundary and wrap from the final file back to the first, without stopping')
        session.close();session=start(('--no-loop',));assert 'once' in session.screen.display[0];seek(16);session.send(' ');at(16,playing=False)
        checks.append('--no-loop remains an explicit opt-out; seek stays one-based')
        print(json.dumps({'status':'passed','checks':checks}))
    finally:
        if session:session.close()
        os.chdir(previous);f.tearDownClass()
if __name__=='__main__':main()
