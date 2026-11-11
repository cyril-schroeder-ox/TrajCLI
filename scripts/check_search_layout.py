#!/usr/bin/env python3
"""Shared wildcard preferences and adaptive menus in an actual isolated PTY."""
import argparse
import importlib.util
import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ESC, UP, DOWN, LEFT, RIGHT, END = '\x1b', '\x1b[A', '\x1b[B', '\x1b[D', '\x1b[C', '\x1b[F'


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    binary = parser.parse_args().binary.resolve()
    fixtures = module('fixtures', ROOT/'tests/trajectory/test_reader.py').ReaderTests
    tui = module('tui', ROOT/'scripts/check_tui.py')
    fixtures.setUpClass()
    folder = fixtures.root
    previous = Path.cwd()
    os.chdir(folder)
    session = None
    checks = []
    for name in ['find-1.xtc', 'find-12.xtc', 'literal*.xtc', 'unicode-α.xtc']:
        (folder/name).touch()
    for i in range(90):
        (folder/f'choice-{i:03}.pdb').touch()
    try:
        session = tui.Session(binary, fixtures.top, fixtures.xtc)
        session.resize(207, 69)
        session.pump(.3)

        def escape(count=1):
            for _ in range(count):
                session.send(ESC)

        def screen():
            return '\n'.join(session.screen.display)

        def panel(title, full=False):
            session.wait(title)
            lines = session.screen.display
            y = next(i for i, line in enumerate(lines) if title in line)
            x = next(i for i, c in enumerate(lines[y]) if c in '┌╭')
            bottom = next(i for i in range(y+1, len(lines)) if lines[i][x] in '└╰')
            assert bottom < len(lines)-3, (title, bottom, len(lines), screen())
            assert 'Chain' in lines[-2] and 'quit' in lines[-1], screen()
            if full:
                assert bottom == len(lines)-4, (title, bottom, screen())
            return bottom-y+1

        session.send('\x0f'+DOWN)
        session.wait('Topology / RCSB')
        assert screen().count('Ctrl+U') == 1, screen()
        session.send('\x06')
        session.wait('wildcards on')
        panel('Find files', full=True)
        session.send('find-?.xtc')
        session.wait('1 matches')
        compact = panel('Find files')
        assert compact < 20 and 'find-12.xtc' not in screen(), screen()
        session.send('\x15find-*.xtc')
        session.wait('2 matches')
        session.send('\x15unicode-?.xtc')
        session.wait('1 matches')
        session.send('\r')
        session.wait('unicode-α.xtc')
        assert 'Review files' not in screen(), screen()
        session.send(ESC)
        checks.append('file wildcards match Unicode characters; filter shrinks; Enter only chooses a path; Ctrl+U hint appears once')

        for key, title, query in [('G', 'groups', 'Prot*'), ('M', 'material groups', 'Prot*'),
                                  ('D', 'settings', 'Search*')]:
            session.send(key)
            session.wait({'G': 'Species and atom selection', 'M': 'Materials by group', 'D': 'Viewer settings'}[key])
            session.send('\x06'+query)
            session.wait('Find '+title)
            session.wait('wildcards on')
            assert 'No matches' not in screen(), (title, screen())
            escape(2)
        session.send('L')
        if 'Expression:' in screen():
            session.send(DOWN*2+'\x06Tub*')
            session.wait('Find representations')
            session.wait('Tube')
            escape(3)
        else:
            session.send('\x06Base*')
            session.wait('Find layers')
            assert 'No matches' not in screen(), screen()
            escape(2)
        session.send('E\r\r'+'l?ghtbl?e')
        session.wait('lightblue')
        session.wait('1 matches')
        escape(3)
        session.send('\x07\x06rotat*')
        session.wait('wildcards on')
        assert '0 matches' not in screen(), screen()
        escape(2)
        checks.append('shared wildcard matching reaches groups, material targets, layers, settings, named colours and guide')

        session.send('D\x06Search wildcards\r')
        session.wait('> Search wildcards: on')
        session.send(LEFT)
        session.wait('> Search wildcards: literal')
        assert json.loads((folder/'config/trajcli/search.json').read_text()) == {'wildcards': False}
        session.send(ESC)
        session.send('\x0f'+DOWN+'\x06literal*')
        session.wait('wildcards literal')
        session.wait('1 matches')
        session.send('\x15find-?.xtc')
        session.wait('0 matches')
        escape(2)
        session.close()
        session = tui.Session(binary, fixtures.top, fixtures.xtc)
        session.send('G\x06Prot*')
        session.wait('wildcards literal')
        session.wait('0 matches')
        escape(2)
        # Molecular expressions are deliberately independent of literal search mode.
        session.send('G\x0ename C*'+DOWN+'Wild atoms\r')
        session.wait('Custom: Wild atoms')
        session.send(ESC)
        session.send('D\x06Search wildcards\r'+RIGHT)
        session.wait('> Search wildcards: on')
        session.send(ESC)
        checks.append('arrows toggle literal/wildcard modes, setting survives restart, literal * filenames remain findable, molecular expressions retain their syntax')

        session.send('M')
        assert panel('Materials by group') < 65
        session.send('\x06Protein defaults\r\r')
        panel('Rendering: materials and geometry')
        for height in [24, 40, 69]:
            session.resize(207, height)
            session.pump(.3)
            panel('Rendering: materials and geometry', full=height == 24)
            session.send(END+RIGHT)
            assert '> ' in screen(), screen()
        escape(2)
        session.send('E'+END+UP*2+'\r')
        panel('Element colours', full=True)
        session.send(END)
        session.wait('Og')
        session.resize(120, 24)
        session.pump(.3)
        panel('Element colours', full=True)
        escape(2)
        checks.append('materials stay compact; long parameter/element lists expand above the banner; end navigation and focus survive 24/40/69-row resize')
        print(json.dumps({'status': 'passed', 'checks': checks}))
    finally:
        if session is not None:
            session.close()
        os.chdir(previous)
        fixtures.tearDownClass()


if __name__ == '__main__':
    main()
