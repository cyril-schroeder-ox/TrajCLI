"""PTY checks for menu wrapping and aligned recomputation checkboxes."""
import argparse
import importlib.util
import gzip
import json
import os
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
UP, DOWN, ESC = '\x1b[A', '\x1b[B', '\x1b'

def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    fixture = module('fixture', ROOT/'tests/trajectory/test_reader.py')
    tui = module('tui', ROOT/'scripts/check_tui.py')
    fixture.ReaderTests.setUpClass()
    folder = fixture.ReaderTests.root
    session = None
    previous = Path.cwd()
    os.chdir(folder)
    # This check explicitly verifies colour cells, even in a colour-disabled runner.
    previous_no_colour = os.environ.pop('NO_COLOR', None)
    original_popen = tui.subprocess.Popen
    def launch(argv, **kwargs):
        return original_popen([*argv, '--truecolor'], **kwargs)
    tui.subprocess.Popen = launch
    try:
        session = tui.Session(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc)
        session.resize(207,54)
        session.pump(0.3)
        def right_panel(title):
            row = next(line for line in session.screen.display if title in line)
            assert row.rfind('┐') == session.screen.columns - 1, row
            assert row.index('┌') > session.screen.columns // 3, row
        # Main controls and their nested finders share the same right edge.
        for key, title in [('E','Colours - live preview'), ('M','Materials by group'),
                           ('L','Representation layers'), ('G','Species and atom selection'),
                           ('D','Viewer settings'), ('S','Saved visualization versions'),
                           ('H','High-resolution screenshot'), ('H\x19','Export molecular coordinates'),
                           ('\x0f','Open molecule / append trajectories')]:
            session.send(key);session.wait(title);right_panel(title);session.send(ESC)
            if key == 'H\x19':
                session.wait('High-resolution screenshot');session.send(ESC)
        session.send('E\x06');session.wait('Find');right_panel('Find');session.send(ESC);session.send(ESC)
        session.send('f');session.wait('Esc: close contacts')
        assert next(line for line in session.screen.display if 'Esc: close contacts' in line).index('Esc:') > session.screen.columns // 2
        session.send(ESC);session.pump(.2)
        assert 'Esc: close contacts' not in '\n'.join(session.screen.display)
        # Closing a nested editor consumes Esc before closing the contacts sidebar.
        session.send('f');session.wait('Esc: close contacts');session.send('E');session.wait('Colours - live preview')
        session.send(ESC);session.wait('Esc: close contacts');session.send(ESC)
        def selected():
            rows = [line[line.index('> '):].strip(' │') for line in session.screen.display if '> ' in line and '→' not in line]
            assert len(rows)==1, rows
            return rows[0]
        def wraps(form=False):
            following, preceding = DOWN, UP
            first=selected(); seen=[first]
            for _ in range(200):
                previous=selected()
                session.send(following)
                # Observe each input acknowledgement, even under concurrent
                # geometry work; a stale frame is not an additional menu item.
                deadline=time.monotonic()+3
                while selected()==previous and time.monotonic()<deadline:
                    session.pump(.05)
                row=selected()
                if row==first:break
                assert row not in seen, (first,row,seen)
                seen.append(row)
            else:raise AssertionError('Menu never wrapped')
            session.send(preceding);session.wait(seen[-1]);assert selected()==seen[-1], (first,selected(),seen)
            session.send(following);session.wait(first);assert selected()==first, (first,selected(),seen)
            return len(seen)
        session.send('G');session.wait('Recompute')
        counts={'selections':wraps()}
        assert counts['selections']>2
        session.send('u');session.wait('Choose a custom group first')
        session.send(DOWN+'u');session.wait('Built-in groups have fixed membership')
        for name in ('Short','A much longer custom group name'):
            session.send('\x0eprotein\x1b[B'+name+'\r');session.wait('> [x] Custom: '+name)
            # No navigation after creation: both toggle keys must target this group.
            session.send('u');session.wait('Recompute each frame ON: Custom: '+name)
            session.send('u');session.wait('Recompute each frame OFF: Custom: '+name)
        def group_row(name):
            return next(line for line in session.screen.display if 'Custom: '+name in line)
        short=group_row('Short');long=group_row('A much longer custom group name')
        header=next(line for line in session.screen.display if 'Recompute  Atoms' in line)
        column=header.index('Recompute')+3
        assert short[column:column+3]==long[column:column+3]=='[ ]', (header,short,long)
        session.send('\x1b[H'+DOWN+DOWN);session.wait('> [x] Custom: A much longer custom group name')
        session.send('u');session.pump(0.4)
        assert group_row('A much longer custom group name')[column:column+3]=='[x]'
        session.send('u');session.pump(0.4)
        assert group_row('A much longer custom group name')[column:column+3]=='[ ]'
        # Copies open the expression/name editor; editing preserves the recompute flag.
        session.send('\x04');session.wait('DUPLICATE GROUP expression')
        session.send('\x15segid A\x1b[B\x15Copied group\r');session.wait('Custom: Copied group')
        session.send('\r');session.wait('EDIT GROUP expression')
        session.send('\x15segid B\x1b[B\x15Edited group\r');session.wait('Custom: Edited group')
        session.resize(80,36);session.pump(0.3)
        narrow='\n'.join(session.screen.display)
        assert 'Recompute' in narrow and '[ ]' in narrow
        session.resize(207,54);session.pump(0.3)
        session.send(ESC);session.send('L');session.wait('Representation layers')
        assert wraps()==1 # only the base row
        session.send('\x0eprotein');session.wait('> Expression: protein')
        lines=session.screen.display
        def row_of(text):return next(i for i,line in enumerate(lines) if text in line)
        assert 'Name (optional):' in lines[row_of('> Expression: protein')+1]
        assert lines[row_of('> Expression: protein')+2][-107:-1].strip()==''
        assert row_of('Tab: complete expression') > row_of('Bond width multiplier:')
        # Start on Expression, then move down through Name to Representation.
        session.send('\x1b[BLayer name\x1b[B');session.wait('> Representation:')
        session.send('\x1b[A');session.wait('> Name (optional): Layer name')
        session.send('\x1b[A');session.wait('> Expression: protein')
        assert wraps(form=True)==8
        session.send('\x1b[A\x1b[A\x1b[A');session.wait('> Colour: element')
        session.send('\x1b[C');session.wait('> Colour: inherit')
        session.send('\x1b[C');session.wait('> Colour: hex #FFFFFF')
        session.send('12aB34');session.wait('> Colour: hex #12aB34')
        def swatch():
            y=next(y for y,line in enumerate(session.screen.display) if '> Colour: hex #12aB34' in line)
            cells=session.screen.buffer[y]
            return any(cells[x].bg=='12ab34' and cells[x+1].bg=='12ab34' for x in range(session.screen.columns-1))
        assert swatch(), [(line, sorted({session.screen.buffer[y][x].bg for x in range(session.screen.columns)})) for y,line in enumerate(session.screen.display) if '> Colour: hex' in line]
        session.send(DOWN+'\x1b[A\x1b[C');session.wait('> Colour: structure')
        session.send('\x1b[D');session.wait('> Colour: hex #12aB34');assert swatch()
        session.send('\x1b[D');session.wait('> Colour: inherit')
        session.send('\x1b[D');session.wait('> Colour: element')
        session.send('\x1b[C\x1b[C');session.wait('> Colour: hex #12aB34')
        session.send('\x1b[B\r');session.wait('Layer name | Sidechains + CA')
        counts['layers']=wraps();assert counts['layers']==2
        session.send(DOWN+'\x04');session.wait('> Expression: protein')
        session.send('\x1b[B\x15Layer copy edited\r');session.wait('Layer copy edited | Sidechains + CA')
        session.send(ESC);session.send('E');session.wait('Colours - live preview')
        counts['colours']=wraps();assert counts['colours']>2
        session.send(ESC);session.send('M\x06Protein defaults\r\r');session.wait('Rendering: materials and geometry')
        for _ in range(4):
            assert wraps(form=True)>=7
            session.send('\x1b[C')
        counts['materials']='all four targets'
        session.send('\x04');session.wait('Copy name:')
        session.send('\x15Reusable material\r');session.wait('Saved material: Reusable material')
        session.send('\x1b[B\x1b[B\x1b[C\x13');session.wait('Saved rendering choices and custom material')
        material=json.loads((folder/'materials.json').read_text())
        assert 'Reusable material' in material['custom']
        assert material['custom']['Reusable material']==material['active']['protein']
        session.send('\x11');session.wait('Mesh quality: Medium')
        session.send(ESC);session.wait('Materials by group');session.send(ESC);session.send('S');session.wait('Saved visualization versions')
        assert wraps()==1
        for name in ('First','Second'):
            session.send('\x0e'+name+'\r');session.wait('Saved trajcli-views/'+name+'.pvstate.json.gz')
        counts['views']=wraps();assert counts['views']==3
        saved=json.loads(gzip.decompress((folder/'trajcli-views/First.pvstate.json.gz').read_bytes()))
        assert saved['layers'][0]['colour']==[18,171,52]
        assert saved['layers'][0]['element_colours'] is False
        assert saved['render_options']['quality']=='Medium'
        assert saved['reader']['custom_groups']['Edited group']['expression']=='segid B'
        assert saved['reader']['custom_groups']['Edited group']['recompute'] is False
        assert saved['layers'][1]['name']=='Layer copy edited', [l['name'] for l in saved['layers']]
        assert saved['layers'][1]['colour']==saved['layers'][0]['colour']
        session.send(DOWN+'\x04\r');session.wait('Saved trajcli-views/First copy.pvstate.json.gz')
        copied=json.loads(gzip.decompress((folder/'trajcli-views/First copy.pvstate.json.gz').read_bytes()))
        assert copied['reader']==saved['reader'] and copied['camera']==saved['camera']
        session.send(ESC);session.send('H');session.wait('Mesh quality: Medium')
        session.send('\x11');session.wait('Mesh quality: High')
        session.send('\x1b[B\x1b[C');session.wait('Resolution: 2560x1440');session.wait('Mesh quality: High')
        session.send(ESC);session.send('V\x11');session.wait('Mesh quality: Medium')
        session.send(ESC)
        print(json.dumps({'status':'passed','menus':counts,'recompute':'aligned, off/on/off, narrow terminal','layer_colour':'both-direction mode cycling, preserved hex, live RGB swatch and saved value'}))
    finally:
        if session is not None:session.close()
        os.chdir(previous)
        if previous_no_colour is not None: os.environ['NO_COLOR'] = previous_no_colour
        tui.subprocess.Popen = original_popen
        fixture.ReaderTests.tearDownClass()

if __name__=='__main__':main()
