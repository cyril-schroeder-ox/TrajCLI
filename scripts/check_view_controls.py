#!/usr/bin/env python3
"""PTY checks for screen-relative roll, coloured axes, text keys and quit choices."""
import argparse,gzip,importlib.util,json,os
from pathlib import Path
import numpy as np
ROOT=Path(__file__).resolve().parents[1]
ESC,UP,DOWN,LEFT,RIGHT,HOME='\x1b','\x1b[A','\x1b[B','\x1b[D','\x1b[C','\x1b[H'
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def orientation(camera):
    x,y,z=[camera[k] for k in ('rot_x','rot_y','rot_z')];cx,sx=np.cos(x),np.sin(x);cy,sy=np.cos(y),np.sin(y);cz,sz=np.cos(z),np.sin(z)
    return np.array([[cz,-sz,0],[sz,cz,0],[0,0,1]])@np.array([[cy,0,sy],[0,1,0],[-sy,0,cy]])@np.array([[1,0,0],[0,cx,-sx],[0,sx,cx]])

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True,type=Path);args=p.parse_args();gallery=module('gallery',ROOT/'scripts/build_showcase.py');session=None;checks=[]
    def start():return gallery.TerminalCapture(args.binary.resolve(),'4HHB.pdb','braille',python=os.sys.executable,columns=207,rows=54)
    def save(name):
        session.send('S\x0e'+name+'\r');session.wait('Saved proteinview-views/'+name+'.pvstate.json.gz');session.send(ESC)
        path=Path(session.temporary.name)/'proteinview-views'/(name+'.pvstate.json.gz')
        return json.loads(gzip.decompress(path.read_bytes()))
    try:
        session=start();session.send(LEFT*7+UP*4+'\x1b[1;2D'*6)
        before=save('before-roll');session.send(UP);forward=save('forward-roll')
        x=-.1;expected=np.array([[1,0,0],[0,np.cos(x),-np.sin(x)],[0,np.sin(x),np.cos(x)]])@orientation(before['camera'])
        np.testing.assert_allclose(orientation(forward['camera']),expected,atol=1e-12)
        session.send(DOWN);backward=save('backward-roll');np.testing.assert_allclose(orientation(backward['camera']),orientation(before['camera']),atol=1e-12)
        for k in ('zoom','pan_x','pan_y','target'):assert before['camera'][k]==forward['camera'][k]
        checks.append('Up/Down rotate about the screen horizontal axis after compound model rotations; reverse restores the exact orientation and framing')
        def delta(axis,angle):
            c,s=np.cos(angle),np.sin(angle)
            return (np.array([[1,0,0],[0,c,-s],[0,s,c]]),np.array([[c,0,s],[0,1,0],[-s,0,c]]),np.array([[c,-s,0],[s,c,0],[0,0,1]]))[axis]
        for frame in ('Screen','Molecule'):
            if frame=='Molecule':session.send('\x02');session.wait('rotation:molecule')
            for label,key,reverse,axis,angle in [('yaw',LEFT,RIGHT,1,.1),('pitch',UP,DOWN,0,-.1),('roll','\x1b[1;2D','\x1b[1;2C',2,.1)]:
                before=save(frame+'-'+label+'-before');session.send(key);after=save(frame+'-'+label+'-after')
                old=orientation(before['camera']);change=delta(axis,angle)
                expected=change@old if frame=='Screen' else old@change
                np.testing.assert_allclose(orientation(after['camera']),expected,atol=1e-12)
                assert after['camera']['rotation_frame']==frame
                session.send(reverse);restored=save(frame+'-'+label+'-restored')
                np.testing.assert_allclose(orientation(restored['camera']),old,atol=1e-12)
        before=save('molecule-frame');session.send('\x02');session.wait('rotation:screen');after=save('screen-frame')
        np.testing.assert_allclose(orientation(before['camera']),orientation(after['camera']),atol=1e-12)
        session.send('S\x0f'+str(Path(session.temporary.name)/'proteinview-views/molecule-frame.pvstate.json.gz')+'\r');session.wait('View restored');session.send(ESC);session.wait('rotation:molecule')
        session.send('\x02');session.wait('rotation:screen')
        checks.append('Ctrl+B selects Screen/Molecule for the same rotation keys; independent matrix checks verify all three axes after compound turns, inverse steps, unchanged pose on toggle and saved-view restoration of the chosen frame')
        session.send('\x01');on=save('axes-on');assert on['render_options']['axes']=={'visible':True,'position':'BottomRight'}
        for label in ('X','Y','Z'):assert any(c.data==label for y in range(40,50) for c in session.screen.buffer[y].values())
        for position in ('Top left','Top','Top right','Left','Right','Bottom left','Bottom','Bottom right'):
            session.send('D\x06Axes position\r\r');session.wait('Axes position');session.send(position+'\r');session.wait('Axes position: '+position);session.send(ESC)
        session.send('D\x13');session.wait('Saved rendering choices');session.send(ESC)
        library=json.loads((Path(session.temporary.name)/'materials.json').read_bytes());assert library['axes']['visible']
        session.send('\x01');off=save('axes-off');assert not off['render_options']['axes']['visible']
        session.send('S\x0f'+str(Path(session.temporary.name)/'proteinview-views/axes-on.pvstate.json.gz')+'\r');session.wait('View restored');session.send(ESC)
        restored=save('restored-axes');assert restored['render_options']['axes']['visible']
        checks.append('Ctrl+A toggles labelled axes; all eight placements are selectable; preferences and saved views retain the widget')
        # Distinct CSI-u and xterm encodings are decoded by the actual crossterm input thread.
        session.send('\x0f'+DOWN+'\x15/mnt/group/filename.xtc'+'\x1b[127;5u');session.wait('Topology / RCSB / AlphaFold / UniProt ID: /mnt/group/filename.')
        session.send('\x1b[127;2u');session.wait('Topology / RCSB / AlphaFold / UniProt ID: _')
        session.send('/root/file.ext'+HOME+RIGHT*6+'\x1b[3;5~');session.wait('Topology / RCSB / AlphaFold / UniProt ID: /root/.ext')
        session.send('\x1b[3;2~');session.wait('Topology / RCSB / AlphaFold / UniProt ID: _');session.send(ESC)
        session.send('G');session.wait('[x] Protein');session.send(ESC)
        session.send('L\x0e/path/filename'+'\x1b[127;5u');session.wait('Expression: /path/');session.send('\x1b[3;2~');session.wait('Expression: _');session.send(ESC);session.send(ESC)
        checks.append('Ctrl+Backspace/Delete stop at word/path boundaries; Shift+Backspace/Delete clear the entire field through CSI-u and xterm key encodings')
        session.send('Hdraft-export.png');session.send('\x03');session.wait('Quit ProteinView?');session.send(ESC);session.wait('PNG path: draft-export.png_');session.send(ESC)
        session.send('\x03');session.wait('Quit ProteinView?');session.send(DOWN*2+'\r');session.wait('Ctrl+O:open')
        # Save failure is recoverable, then success writes an atomic full-session backup.
        state_root=Path(session.temporary.name)/'state/proteinview';state_root.mkdir(parents=True,exist_ok=True)
        target=state_root/'latest-session.pvstate.json.gz';target.mkdir()
        session.send('\x03\r');session.wait('Save failed; session kept');assert session.process.poll() is None
        target.rmdir();session.send('\r');session.process.wait(timeout=20);assert session.process.returncode==0
        backup=json.loads(gzip.decompress(target.read_bytes()));assert backup['render_options']['axes']['visible'];assert backup['source']['topology'].endswith('4HHB.pdb')
        session.close();session=start();session.send('Hpending.png\x03');session.wait('Quit ProteinView?');session.send(DOWN+'\r');session.process.wait(timeout=10);assert session.process.returncode==0
        session.close();session=start();session.send('L\x0eunfinished\x18');session.process.wait(timeout=5);assert session.process.returncode==0
        checks.append('Ctrl+C preserves the current editor through Cancel; save failure keeps the session open; save-and-quit writes a complete backup; discard and Ctrl+X exit from nested editors')
        print(json.dumps({'status':'passed','checks':checks}))
    finally:
        if session:session.close()
if __name__=='__main__':main()
