#!/usr/bin/env python3
"""Real-terminal checks for a reversible molecule-only view and active controls."""
import argparse
import gzip
import importlib.util
import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ESC = '\x1b'


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    fixture = module('fixture', ROOT / 'tests/trajectory/test_reader.py').ReaderTests
    tui = module('tui', ROOT / 'scripts/check_tui.py')
    fixture.setUpClass()
    previous = Path.cwd()
    session = None
    checks = []
    os.chdir(fixture.root)

    def visible():
        return '\n'.join(session.screen.display)

    def clean():
        text = visible()
        assert not any(c.isalpha() for c in text), text
        assert any(not c.isspace() for c in text), 'Molecule disappeared'

    def save(name):
        session.send('S\x0e' + name + '\r')
        session.wait('Saved trajcli-views/' + name + '.pvstate.json.gz')
        session.send(ESC)
        return json.loads(gzip.decompress((fixture.root / 'trajcli-views' / (name + '.pvstate.json.gz')).read_bytes()))

    try:
        session = tui.Session(binary, fixture.top, fixture.xtc, ['--no-tutorial', '--keyboard-layout', 'english'])
        session.resize(120, 36); session.pump(.3)
        session.send('\x01')  # Axes and their letter labels must also disappear.
        before = save('text-before')
        session.send('h'); clean()
        after = save('text-hidden')
        clean()
        assert before['camera'] == after['camera']
        assert after['render_options']['axes']['visible']
        session.send('D'); session.wait('Viewer settings')
        session.send(ESC); clean()
        session.send('Hh'); session.wait('PNG path: h_')
        session.send(ESC); clean()
        session.send('\x1b[D'); clean()
        rotated = save('text-rotated')
        assert rotated['camera'] != before['camera']
        session.send(' '); session.pump(.4); clean()
        session.send(' '); clean()
        session.send('h'); session.wait('TrajCLI')
        assert 'quit' in visible()
        assert any(label in visible() for label in ('X', 'Y', 'Z'))
        checks.append('h removes chrome, sidebar, hover and axes labels; molecules, camera and playback stay active; toggling preserves the exact camera and axes preference')
        for mode in ('Braille', 'FineDots', 'Octant', 'Quadrant', 'HD', 'ASCII'):
            session.wait(mode)
            session.send('h'); clean()
            session.send('h'); session.wait('quit')
            session.send('m')
        checks.append('All six text renderers hide/restore text without stale cells')
        session.send('\x10'); session.wait('Braille')
        session.send('h'); clean()
        session.resize(80, 24); session.pump(.5); clean()
        session.send('h'); session.wait('quit')
        checks.append('Unsupported pixel terminals keep the text view; resize retains molecules and restores controls')
        session.close(); session = None
        session = tui.Session(binary, fixture.top, fixture.xtc,
                              ['--no-tutorial', '--keyboard-layout', 'swiss', '--bind', 'hide_text=F2'])
        session.send('h'); session.wait('quit')
        session.send('\x1bOQ'); clean()
        session.send('\x1bOQ'); session.wait('quit')
        checks.append('The shortcut can be remapped; modal h stays filename text; explicit menus remain usable while chrome is hidden')
        session.close(); session = None

        class KittyTerminal(tui.Session):
            replied = False
            def pump(self, seconds=.1):
                super().pump(seconds)
                if not self.replied and b'\x1b[5n' in self.raw:
                    self.replied = True
                    os.write(self.master, b'\x1b[6;12;6t\x1b_Gi=31;OK\x1b\\\x1b[0n')

        session = KittyTerminal(binary, fixture.top, fixture.xtc,
                                ['--no-tutorial', '--keyboard-layout', 'english'])
        session.pump(1.2)
        session.send('\x10'); session.wait('FullHD')
        before = len(session.raw)
        session.send('h'); session.pump(.3)
        assert 'TrajCLI' not in visible() and 'quit' not in visible(), visible()
        assert b'\x1b_G' in session.raw[before:], 'No native image after hiding the text'
        session.send('h'); session.wait('FullHD'); session.wait('quit')
        checks.append('Native Kitty graphics are retransmitted into the full terminal and the interface restores cleanly')
        print(json.dumps(dict(status='passed', checks=checks)))
    finally:
        if session:
            session.close()
        os.chdir(previous)
        fixture.tearDownClass()


if __name__ == '__main__':
    main()
