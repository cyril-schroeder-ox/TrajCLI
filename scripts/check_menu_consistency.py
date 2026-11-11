"""PTY checks for reversible menu shortcuts, editable text and arrow checkboxes."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
ESC, UP, DOWN, LEFT, RIGHT = '\x1b', '\x1b[A', '\x1b[B', '\x1b[D', '\x1b[C'

def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    args = parser.parse_args(); binary = args.binary.resolve()
    fixture = module('fixture', ROOT/'tests/trajectory/test_reader.py')
    tui = module('tui', ROOT/'scripts/check_tui.py')
    fixture.ReaderTests.setUpClass(); previous = Path.cwd(); session = None
    os.chdir(fixture.ReaderTests.root)
    checked = []
    try:
        for layout in ('english', 'swiss'):
            session = tui.Session(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc, ['--keyboard-layout', layout])
            def absent(title):
                session.pump(.15)
                assert title not in '\n'.join(session.screen.display), '\n'.join(session.screen.display)
            for key, title in [('E', 'Colours - live preview'), ('M', 'Materials by group'),
                               ('G', 'Species and atom selection'), ('L', 'Representation layers'),
                               ('D', 'Viewer settings'), ('S', 'Saved visualization versions'),
                               ('N', 'Nucleotide styles'), ('V', 'Recording options'),
                               ('\x0f', 'Open molecule / append trajectories')]:
                session.send(key); session.wait(title); session.send(key); absent(title)
            session.send('\x07'); session.wait('TrajCLI guide'); session.send('\x07'); absent('TrajCLI guide')
            session.send('\x03'); session.wait('Quit'); session.send('\x03'); absent('Quit TrajCLI?')
            session.send('\x14'); session.wait('Welcome to TrajCLI'); session.send('\x14'); absent('Welcome to TrajCLI')
            session.send('\x0b'); session.wait('Show every'); session.send(ESC)
            session.send('G\x06'); session.wait('Find'); session.send('\x06'); session.wait('Species and atom selection'); session.send('G')
            session.send('H'); session.wait('High-resolution screenshot')
            # A literal opener remains text in a focused filename field.
            session.send('HH-test'); session.wait('PNG path: HH-test'); session.send(DOWN+'H'); absent('High-resolution screenshot')
            session.send('H\x19'); session.wait('Export molecular coordinates'); session.send('\x19'); absent('Export molecular coordinates');session.wait('High-resolution screenshot');session.send(ESC)
            session.send('H'); session.wait('High-resolution screenshot'); session.send('arrow-alpha.png'+DOWN*4)
            session.wait('> Transparent: no'); session.send(RIGHT); session.wait('> Transparent: yes')
            session.send(LEFT); session.wait('> Transparent: no'); session.send(LEFT); session.wait('> Transparent: yes')
            session.send('\r'); session.wait('Saved ')
            image = Image.open('arrow-alpha.png').convert('RGBA'); assert image.getchannel('A').getextrema() == (0,255)
            Path('arrow-alpha.png').unlink(); session.send('H'); absent('High-resolution screenshot')
            # A selected check box accepts both arrows without changing focus.
            for name, label in [('Silhouette outlines', 'Silhouette outlines'), ('Flat colours', 'Flat colours'), ('System axes', 'System axes')]:
                session.send('D\x06'+name+'\r'); session.wait('> '+label+': [ ]')
                session.send(RIGHT); session.wait('> '+label+': [x]'); session.send(LEFT); session.wait('> '+label+': [ ]'); session.send('D')
            session.send('G\x0e'); session.wait('Expression: ')
            session.send('segid A'+DOWN+'GROUP M E L'+DOWN); session.wait('Recompute each frame: [ ]')
            session.send(RIGHT); session.wait('Recompute each frame: [x]'); session.send(LEFT); session.wait('Recompute each frame: [ ]')
            session.send(ESC+ESC); checked.append(layout+': menu toggles, text ownership, both arrow directions and exported PNG alpha')
            session.close(); session = None
        session = tui.Session(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc, ['--bind', 'appearance=F2', '--bind', 'materials=F3'])
        for key, title in [('\x1bOQ', 'Colours - live preview'), ('\x1bOR', 'Materials by group')]:
            session.send(key); session.wait(title); session.send(key); absent(title)
        checked.append('custom F2/F3 openers resolve through active bindings')
        print(json.dumps({'status':'passed', 'checks':checked}))
    finally:
        if session: session.close()
        os.chdir(previous); fixture.ReaderTests.tearDownClass()
if __name__ == '__main__': main()
