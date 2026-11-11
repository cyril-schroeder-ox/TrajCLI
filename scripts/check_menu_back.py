#!/usr/bin/env python3
"""Check actual nested menus return exactly one level per Escape."""
import argparse
import importlib.util
import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ESC, DOWN, END = '\x1b', '\x1b[B', '\x1b[F'


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    binary = parser.parse_args().binary.resolve()
    os.environ['TRAJCLI_NO_TUTORIAL'] = '1'
    fixture = module('fixture', ROOT/'tests/trajectory/test_reader.py').ReaderTests
    tui = module('tui', ROOT/'scripts/check_tui.py')
    fixture.setUpClass()
    previous = Path.cwd()
    os.chdir(fixture.root)
    session = None
    checks = []
    try:
        session = tui.Session(binary, fixture.top, fixture.xtc)

        def back(parent, child):
            session.send(ESC)
            session.wait(parent)
            assert not any(child in line and ('┌' in line or '╭' in line)
                           for line in session.screen.display)

        for target in ('General', 'Protein defaults', 'Ligand defaults',
                       'Ion defaults', 'Surface defaults'):
            session.send('M\x06'+target+'\r\r')
            session.wait('Rendering: materials and geometry')
            session.send(END+'\r')
            session.wait('Value:')
            back('Rendering: materials and geometry', 'Value:')
            back('Materials by group', 'Rendering: materials and geometry')
            session.wait('> '+target)
            back('quit', 'Materials by group')
        checks.append('all five default/general material editors, exact-value editor and preserved parent row')

        session.send('E'+END+'\x1b[A'*2+'\r\r\r')
        session.wait('Named colours')
        back('Colour picker', '158 matches')
        back('Element colours', 'Colour picker')
        back('Colours - live preview', 'Element colours')
        back('quit', 'Colours - live preview')
        checks.append('named colours → colour picker → element colours → appearance → viewer')

        session.send('G'+DOWN)
        session.wait('> [-] Protein')
        session.send('L')
        session.wait('> Expression: protein')
        back('Representation layers', '> Expression: protein')
        back('Species and atom selection', 'Representation layers')
        session.wait('> [-] Protein')
        back('quit', 'Species and atom selection')
        session.send('L')
        session.wait('Representation layers')
        back('quit', 'Representation layers')
        assert 'Species and atom selection' not in '\n'.join(session.screen.display)
        checks.append('layers retain their selection parent and row; direct layers close from their root')

        session.send('Hremember-me.png\x19')
        session.wait('Export molecular coordinates')
        back('High-resolution screenshot', 'Export molecular coordinates')
        session.wait('PNG path: remember-me.png')
        back('quit', 'High-resolution screenshot')
        checks.append('coordinate export returns to its screenshot parent with the filename retained')

        session.send('D\x06Keyboard bindings\r\r')
        session.wait('Keyboard bindings')
        session.send('\x06')
        session.wait('Find keyboard actions')
        back('Keyboard bindings', 'Find keyboard actions')
        back('Viewer settings', 'Keyboard bindings')
        back('quit', 'Viewer settings')
        session.send('S\x0eunfinished')
        session.wait('unfinished')
        back('Saved visualization versions', 'unfinished')
        back('quit', 'Saved visualization versions')
        checks.append('settings/bindings/search and saved-view filename each consume one Escape')
        print(json.dumps(dict(status='passed', checks=checks)))
    finally:
        if session:
            session.close()
        os.chdir(previous)
        fixture.tearDownClass()


if __name__ == '__main__':
    main()
