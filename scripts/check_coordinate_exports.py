#!/usr/bin/env python3
"""Actual-binary PTY coordinate export, source-space roundtrip and cancellation."""
import argparse, importlib.util, json, os, sys, time
from pathlib import Path
import MDAnalysis as mda
import numpy as np
ROOT=Path(__file__).resolve().parents[1]
ESC,DOWN,RIGHT='\x1b','\x1b[B','\x1b[C'
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True,type=Path);args=p.parse_args();binary=args.binary.resolve()
    gallery=module('gallery',ROOT/'scripts/build_showcase.py');fixtures=module('fixtures',ROOT/'tests/trajectory/test_reader.py').ReaderTests
    fixtures.setUpClass();session=None;checks=[]
    try:
        session=gallery.TerminalCapture(binary,fixtures.top,'braille',python=sys.executable,columns=180,rows=48,extra=('--trajectory',fixtures.xtc,'--no-water-cache'))
        session.wait('1/16');session.send('H');session.wait('High-resolution screenshot')
        # Ctrl+E retains its text-editing meaning; coordinates have their own entry.
        session.send('\x05');session.wait('High-resolution screenshot')
        session.send('\x19');session.wait('Export molecular coordinates')
        root=Path(session.temporary.name)
        session.send('shown.pdb'+DOWN*6+'\r');session.wait('Saved 8 atoms / 1 frames')
        manifest=json.loads((root/'shown.pdb.mapping.json').read_text());expected=list(fixtures.a)+list(fixtures.b)
        assert manifest['atom_indices_zero_based']==expected
        out=mda.Universe(str(root/'shown.pdb'),to_guess=());reference=mda.Universe(fixtures.top,fixtures.xtc,to_guess=())
        np.testing.assert_allclose(out.atoms.positions,reference.trajectory[0].positions[expected],atol=.00051,rtol=0);out.trajectory.close()
        checks.append('H → Ctrl+Y exports displayed groups in original order and source coordinate space')
        session.send(ESC);session.wait('High-resolution screenshot');session.send(ESC);session.wait('Ctrl+O:open');session.send('H');session.wait('High-resolution screenshot');session.send('\x19');session.wait('Export molecular coordinates')
        session.send('\x15selected.trr'+DOWN+RIGHT+DOWN+'index 0 3 10'+DOWN+'\x152'+DOWN+'\x1510'+DOWN+'\x153'+DOWN+'\r')
        session.wait('Saved 3 atoms / 3 frames')
        mapping=json.loads((root/'selected.trr.mapping.json').read_text());assert mapping['atom_indices_zero_based']==[0,3,10]
        assert [f['frame_one_based'] for f in mapping['frames']]==[2,5,8]
        out=mda.Universe(str(root/'selected.trr.atoms.gro'),str(root/'selected.trr'),to_guess=())
        for j,i in enumerate((1,4,7)):
            ts=out.trajectory[j];np.testing.assert_allclose(ts.positions,reference.trajectory[i].positions[[0,3,10]],atol=1e-5,rtol=0);assert abs(ts.time-i*100)<1e-5
        out.trajectory.close();reference.trajectory.close()
        checks.append('explicit selection, inclusive one-based range and stride preserve coordinates/time across a TRR roundtrip')
        # A completed file cannot be overwritten by a second Enter.
        original=(root/'selected.trr').read_bytes();session.send('\r');session.wait('already exists');assert (root/'selected.trr').read_bytes()==original
        session.send(ESC);session.wait('High-resolution screenshot');session.send(ESC);session.wait('Ctrl+O:open');session.close();session=None
        checks.append('existing files and companions are preserved; Escape returns through the screenshot menu to the viewer')
        # CLI uses the same worker, without initializing display geometry.
        import subprocess,tempfile
        with tempfile.TemporaryDirectory() as folder:
            path=Path(folder)/'frame.pdb'
            result=subprocess.run([str(binary),fixtures.top,'--trajectory',fixtures.xtc,'--python',sys.executable,'--export-coordinates',str(path),'--frame','5','--export-select','index 0 3'],capture_output=True,text=True,check=True)
            assert json.loads(result.stdout)['atoms']==2
            out=mda.Universe(str(path),to_guess=());ref=mda.Universe(fixtures.top,fixtures.xtc,to_guess=())
            np.testing.assert_allclose(out.atoms.positions,ref.trajectory[5].positions[[0,3]],atol=.00051,rtol=0);out.trajectory.close();ref.trajectory.close()
        checks.append('actual release CLI PDB export uses the requested zero-based --frame')
        # Delay the interpreter, so Escape reliably arrives before publication
        # even on a fast host. The real embedded exporter still handles the token.
        wrapper=Path(fixtures.top).parent/'delayed-python'
        wrapper.write_text(f'#!{sys.executable}\nimport os,sys,time\ntime.sleep(1.25)\nos.execv(sys.executable,[sys.executable,*sys.argv[1:]])\n')
        wrapper.chmod(0o755)
        session=gallery.TerminalCapture(binary,fixtures.top,'braille',python=str(wrapper),columns=180,rows=48,extra=('--trajectory',fixtures.xtc,'--no-water-cache'))
        session.wait('1/16');session.send('H');session.wait('High-resolution screenshot');session.send('\x19');session.wait('Export molecular coordinates')
        root=Path(session.temporary.name)
        session.send('cancelled.trr'+DOWN*6+'\r');session.send(ESC);session.wait('Coordinate export cancelled')
        assert not list(root.glob('cancelled.trr*'))
        assert not list(root.glob('.trajcli-export-*'))
        checks.append('Escape cancels an in-flight worker and removes its workspace without publishing files')
        print(json.dumps(dict(status='passed',checks=checks)))
    finally:
        if session:session.close()
        fixtures.tearDownClass()
if __name__=='__main__':main()
