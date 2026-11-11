"""Actual-PTY picking, hover, original-index groups and layer editor regression."""
import argparse, gzip, importlib.util, json, os, re
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True,type=Path);a=p.parse_args();binary=a.binary.resolve()
    fixture=module('fixture',ROOT/'tests/trajectory/test_reader.py');tui=module('tui',ROOT/'scripts/check_tui.py')
    fixture.ReaderTests.setUpClass();previous=Path.cwd();os.chdir(fixture.ReaderTests.root);s=None
    no_color=os.environ.pop("NO_COLOR",None)
    try:
        s=tui.Session(binary,fixture.ReaderTests.top,fixture.ReaderTests.xtc);s.wait('Pick: Chain');
        s.wait('p:select');s.send('p');s.wait('Select: Chain');s.wait('p:next')
        for mode in ('Residue','Side chain','Atom','Chain'):
            s.send('p');s.wait('Select: '+mode)
        # Keyboard navigation focuses a whole residue; Enter accumulates picks.
        s.send('p');s.wait('Select: Residue');s.send('\t');s.wait('Tab/Shift+Tab:move');s.send('\r');s.wait('picked')
        focused=s.screen.display[-2];assert 'Enter:pick' in focused,focused
        # Yellow filled markers identify accumulated picks; cyan diamonds show focus.
        def highlighted():return any(cell.fg in ('yellow','brown','cdcd00') and cell.data in ('●','○') for row in s.screen.buffer.values() for cell in row.values())
        for _ in range(3):
            if highlighted():break
            s.send('\t');s.send('\r')
        assert highlighted(), 'No visible selected-entity marker\n'+'\n'.join(s.screen.display)
        s.send('\x1b[Z');s.wait('Enter:pick')
        def count():
            found=re.search(r'(\d+) picked', '\n'.join(s.screen.display))
            assert found, '\n'.join(s.screen.display)
            return int(found[1])
        before=count();assert before>0
        s.send('k');s.wait('Pick: Residue');s.wait('k:edit');assert count()==before
        s.send('p');s.wait('Select: Residue');s.wait('p:next');s.wait('k:keep');assert count()==before
        # Menu/editor Escape belongs to that context, never to viewport picks.
        s.send('D');s.wait('Viewer settings');s.send('\x1b');s.wait('Select: Residue');assert count()==before
        s.send('t');s.wait('Go to frame');s.send('\x1b');s.wait('Select: Residue');assert count()==before
        s.send('\x14');s.wait('Welcome to ProteinView');s.send('\r'*3);s.wait('4/9')
        s.wait('Tab / Shift+Tab');s.wait('keep accumulated picks');s.wait('clear all picks');s.send('\x1b');s.wait('Select: Residue');assert count()==before
        s.send('\x05');s.wait('Mouse selection');s.send('\x1b');s.wait('Pick: Residue');assert count()==before
        # Closed panel can leave picks in rotation mode; Escape clears those too.
        s.send('\x1b');s.wait('0 picked');assert count()==0 and not highlighted()
        assert 'Enter:pick' not in '\n'.join(s.screen.display)
        # Escape also clears all accumulated picks directly from click-selection mode.
        s.send('pppp');s.wait('Select: Chain');s.send('\t\r');assert count()>0
        s.send('\x1b');s.wait('Pick: Chain');assert count()==0 and not highlighted()
        s.send('\x05');s.wait('Mouse selection');s.wait('Granularity: Chain');s.send('\x1b[H'+'\x1b[B'*5+'\r');s.wait('Picked: 0 atoms');s.send('\x1b[H')
        s.send('\x1b[D');s.wait('Granularity: Atom');s.send('\x1b[B\x1b[C');s.wait('Hover identity: on')
        assert b'\x1b[?1003h' in s.raw
        candidates=[(x,y) for y,row in enumerate(s.screen.display) if 2<y<44 for x,c in enumerate(row[:150]) if '\u2801'<=c<='\u28ff']
        candidates.sort(key=lambda xy:(xy[0]-100)**2+4*(xy[1]-24)**2)
        picked=None
        for x,y in candidates[:80]:
            s.send(f'\x1b[<35;{x+1};{y+1}M');s.send(f'\x1b[<0;{x+1};{y+1}M\x1b[<0;{x+1};{y+1}m')
            if 'Picked: 1 atoms' in '\n'.join(s.screen.display):picked=(x,y);break
        assert picked is not None,'No atom selected on rendered molecule: '+ '\n'.join(s.screen.display)
        assert 'Chain A' in '\n'.join(s.screen.display)
        s.send('k');s.wait('Pick: Atom');assert count()==1
        x,y=picked
        s.send(f'\x1b[<0;{x+1};{y+1}M\x1b[<0;{x+1};{y+1}m');assert count()==1
        s.wait('p:select');s.send('p');s.wait('Select: Atom');s.wait('p:next');assert count()==1
        # Add another atom after keeping the first, then remove only that new atom.
        second=None
        for x,y in candidates[:80]:
            if (x,y)==picked:continue
            s.send(f'\x1b[<0;{x+1};{y+1}M\x1b[<0;{x+1};{y+1}m')
            if count()==2:second=(x,y);break
            if count()==0:
                s.send(f'\x1b[<0;{x+1};{y+1}M\x1b[<0;{x+1};{y+1}m');assert count()==1
        assert second is not None,'No second atom selected'
        s.send('k');s.wait('Pick: Atom');assert count()==2
        s.send('k');s.wait('Select: Atom');assert count()==2
        x,y=second;s.send(f'\x1b[<0;{x+1};{y+1}M\x1b[<0;{x+1};{y+1}m');assert count()==1
        s.send('\x05');s.wait('Mouse selection')
        s.send('\x1b[H'+'\x1b[B'*4+'\r');s.wait('Visual selection');s.send('\x15Picked atom\r');s.wait('Custom: Picked atom');s.send('\x1b')
        s.send('S');s.wait('Saved visualization versions');s.send('\x0epicked-proof\r');s.wait('Saved proteinview-views/picked-proof.pvstate.json.gz');s.send('\x1b')
        saved=json.loads(gzip.decompress(Path('proteinview-views/picked-proof.pvstate.json.gz').read_bytes()))
        group=saved['reader']['custom_groups']['Picked atom'];assert re.fullmatch(r'index [0-9]+',group['expression']) and not group['recompute'],group

        # Picks remain available for both appearance workflows.
        s.send('\x05\x1b[H'+'\x1b[B'*2+'\r');s.wait('Representation layers');s.wait('Colour')
        s.send('\x1b\x1b');s.send('\x05\x1b[H'+'\x1b[B'*3+'\r');s.wait('Representation layers');s.wait('Representation')
        s.send('\x1b\x1b');s.send('\x05');s.wait('Mouse selection');s.send('\x1b[H'+'\x1b[B'*5+'\r');s.wait('Picked: 0 atoms')
        s.send('\x05');s.wait('Ctrl+O:open')
        # The hover choice is independent of selection versus normal navigation.
        s.send('\x05');s.send('\x1b[H\x1b[B\x1b[D');s.wait('Hover identity: off');s.send('\x05')
        assert b'\x1b[?1003l' in s.raw
        print(json.dumps(dict(status='passed',picked_terminal_cell=picked,checks=['visible chain/residue/side-chain/atom cycling; keyboard focus and selection; yellow highlights','Escape clears all picks and focus in main view; menu, tutorial and seek Escape preserve picks; tutorial explains selection','keep/edit shortcut preserves accumulated picks and granularity; locked clicks do not alter picks; incremental addition after resuming','real SGR hover and selection','exact index-based named group','picked colour/representation editors','bounded optional hover reporting and return to rotation'])))
    finally:
        if s:s.close()
        if no_color is not None:os.environ['NO_COLOR']=no_color
        os.chdir(previous);fixture.ReaderTests.tearDownClass()
if __name__=='__main__':main()
