#!/usr/bin/env python3
"""Synthetic PTY checks for the task guide, menu spacing and per-material glow."""
import argparse,gzip,importlib.util,json,os
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ESC,UP,DOWN,LEFT,RIGHT,HOME,END='\x1b','\x1b[A','\x1b[B','\x1b[D','\x1b[C','\x1b[H','\x1b[F'
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--binary',required=True,type=Path);args=parser.parse_args();binary=args.binary.resolve()
    f=module('fixture',ROOT/'tests/trajectory/test_reader.py');tui=module('tui',ROOT/'scripts/check_tui.py')
    f.ReaderTests.setUpClass();folder=f.ReaderTests.root;previous=Path.cwd();os.chdir(folder);session=None;checks=[]
    def see(text):session.wait(text)
    def gap(a,b):
        lines=session.screen.display;ya=next(i for i,line in enumerate(lines) if a in line);yb=next(i for i,line in enumerate(lines) if b in line)
        assert ya<yb,(a,b,ya,yb)
        assert any('│' in line and not line.split('│')[-2].strip() for line in lines[ya+1:yb]),(a,b,'No blank row')
    def save(name):
        session.send('S\x0e'+name+'\r');see('Saved trajcli-views/'+name+'.pvstate.json.gz');session.send(ESC)
        return json.loads(gzip.decompress((folder/('trajcli-views/'+name+'.pvstate.json.gz')).read_bytes()))
    try:
        session=tui.Session(binary,f.ReaderTests.top,f.ReaderTests.xtc);session.resize(207,54);session.pump(.3)
        session.send('\x07');see('TrajCLI guide - topics');see('Camera framing and orientation')
        assert 'trajcli --fetch P69905' not in '\n'.join(session.screen.display)
        session.send('\r');see('Topics > Camera framing');session.send(LEFT);see('Topics > All functionalities');session.send(RIGHT);see('Topics > Camera framing');session.send(ESC)
        session.send('\x06')
        for query,expected in [('alphafold','trajcli --fetch P69905 --local'),('rcsb','trajcli --fetch 1UBQ --local'),('glow','Glow strength'),('backup','Automatic backup'),('matplotlib','182 Matplotlib')]:
            session.send('\x15'+query);see(expected)
        session.resize(50,8);session.pump(.3);see('Find: matplotlib');session.send(ESC);session.send(ESC)
        session.resize(207,54);session.pump(.3)
        checks.append('AlphaFold/RCSB shell commands, glow, backup and maps are searchable; guide sections wrap; narrow search and Esc remain usable')
        session.send('G\x0eprotein');see('Name (optional):');gap('Name (optional):','Recompute each frame:');gap('Ctrl+U: clear text','Matches:');gap('Molecule:','Combine:');session.send(ESC);session.send(ESC)
        session.send('L\x0eprotein');gap('Name (optional):','Representation:');gap('Representation:','Material preset:');gap('Opacity','Colour:');gap('Colour:','Atom radius multiplier:');session.send(ESC);session.send(ESC)
        session.send('M\x06Protein defaults\r\r');gap('Target:','Preset:');gap('Preset:','Ambient light');gap('Shininess','Opacity');gap('Opacity','Glow strength');gap('Glow strength','Geometry defaults')
        session.send(DOWN+RIGHT*5);see('Preset: Neon');see('Glow strength');assert '0.70' in next(line for line in session.screen.display if 'Glow strength' in line);session.send('\x13');see('Saved rendering choices');session.send(ESC);see('Materials by group');session.send(ESC)
        state=save('neon');assert state['render_options']['materials']['protein']['glow']==.7
        session.send('M\x06Protein defaults\r\r'+DOWN*7+LEFT);see('Glow strength');assert '0.65' in next(line for line in session.screen.display if 'Glow strength' in line);session.send('\x12');see('Glow strength');assert '0.00' in next(line for line in session.screen.display if 'Glow strength' in line);session.send(ESC);see('Materials by group');session.send(ESC)
        session.send('S\x0f'+str(folder/'trajcli-views/neon.pvstate.json.gz')+'\r');see('Exact view restored');session.send(ESC);session.send('M\x06Protein defaults\r\r');see('Glow strength');assert '0.70' in next(line for line in session.screen.display if 'Glow strength' in line);session.send(ESC);see('Materials by group');session.send(ESC)
        checks.append('M separates shading, opacity, glow and geometry; Neon/strength/reset work and saved views retain exact per-target glow')
        session.send('H');gap('PNG path:','Resolution:');gap('Mesh quality:','Appearance:');gap('Transparent:','White/light');gap('White/light','Up/Down:');session.send(ESC)
        session.send('V');gap('Mesh quality:','Capture:');gap('Capture:','Turn axis:');session.send(ESC)
        session.send('D');gap('Mouse capture:','Keyboard layout:');gap('Outline depth jump:','Flat colours:');gap('Flat colours:','Session backup');session.send(ESC)
        session.send('S');gap('p: file paths','Ctrl+O: load view');gap('Shift+O: reopen files','Ctrl+N: new');session.send(ESC)
        session.send('E');gap('Background','Colour scheme:');session.send('\r');gap('Hex:','Red:');gap('Blue:','Hue:');gap('Hue:','2D map:');session.send(ESC);session.send(ESC)
        checks.append('groups, layers, materials, PNG, recording, settings, saved views and colour windows separate related blocks with blank rows')
        session.resize(80,24);session.pump(.3)
        session.send('M\x06Protein defaults\r\r'+END+'\r');see('Value:');session.send(ESC);session.send(ESC);see('Materials by group');session.send(ESC)
        session.send('L\x0eprotein'+UP);see('> Bond width multiplier');session.send(ESC);session.send(ESC)
        session.send('G\x0eprotein');see('Expression: protein');session.send(ESC);session.send(ESC)
        checks.append('added whitespace keeps focused material/layer fields and group expressions accessible at 80x24')
        print(json.dumps(dict(status='passed',checks=checks)))
    finally:
        if session is not None:session.close()
        os.chdir(previous);f.ReaderTests.tearDownClass()
if __name__=='__main__':main()
