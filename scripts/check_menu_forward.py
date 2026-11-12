#!/usr/bin/env python3
"""Right opens navigation-only rows; existing arrows and confirmations stay intact."""
import argparse
import importlib.util
import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ESC, DOWN, UP, RIGHT, LEFT, END = '\x1b', '\x1b[B', '\x1b[A', '\x1b[C', '\x1b[D', '\x1b[F'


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
    previous, session, checks = Path.cwd(), None, []
    os.chdir(fixture.root)
    try:
        for layout in ('english', 'swiss'):
            session = tui.Session(binary, fixture.top, fixture.xtc,
                                  ['--keyboard-layout', layout])

            def back(count=1):
                for _ in range(count):
                    session.send(ESC)

            def absent(title):
                assert title not in '\n'.join(session.screen.display), '\n'.join(session.screen.display)

            for target in ('General', 'Protein defaults', 'Ligand defaults',
                           'Ion defaults', 'Surface defaults'):
                session.send('M\x06'+target+'\r'+RIGHT)
                session.wait('Rendering: materials and geometry')
                session.send(RIGHT)
                session.wait('Rendering: materials and geometry')
                absent('Value:')  # Slider arrows must not open the exact-value editor.
                session.send(ESC)
                session.wait('Materials by group')
                session.wait('> '+target)
                session.send(ESC)

            session.send('M\x06Protein\r'+RIGHT*2)
            session.wait('Translucent matte')
            absent('Rendering: materials and geometry')
            session.send(LEFT*2+'\x12'+ESC)  # Restore inheritance for the next layout.
            checks.append(layout+': material defaults open with Right; group presets and sliders retain their arrows')

            session.send('E'+END+UP*2+RIGHT)
            session.wait('Element colours')
            session.send(RIGHT)
            session.wait('Colour picker')
            session.send(RIGHT)
            session.wait('Named colours')
            session.send(ESC)
            session.wait('Colour picker')
            session.send(ESC)
            session.wait('Element colours')
            session.send(ESC)
            session.wait('Colours - live preview')
            session.send(END+RIGHT)
            session.wait('Matplotlib colour maps')
            back(2)

            session.send('E'+'\x1b[H'+RIGHT+DOWN*6+RIGHT)
            session.wait('Enter: done with map')
            session.send(RIGHT)
            session.wait('Enter: done with map')
            session.send(ESC)
            session.wait('Colour picker')
            back(2)
            checks.append(layout+': appearance → elements → picker → palette and colormap/map editing open and return one level')

            session.send('D\x06Keyboard bindings\r'+RIGHT)
            session.wait('Viewport actions')
            session.send('\x06selection\r'+RIGHT)
            session.wait('Enter: validate')
            session.send('\x15F2'+LEFT+RIGHT+'3')
            session.wait('F23')  # Right moves the caret; it must not apply F2.
            absent('Bindings applied and remembered.')
            back(2)
            session.wait('Viewer settings')
            session.send(ESC)
            session.send('\x07'+RIGHT)
            session.wait('Topics >')
            session.send(ESC)
            session.wait('Enter/Right: topic')
            session.send(ESC)
            checks.append(layout+': settings → bindings → key editor and guide topics support Right; text entry stays editable')

            session.send('Hforward-test.png'+DOWN*4+RIGHT)
            session.wait('> Transparent: yes')
            absent('Saved ')
            assert not Path('forward-test.png').exists()
            session.send(ESC)
            session.close()
            session = None
            checks.append(layout+': checkbox arrows do not capture or confirm an export')

        # Picked-entity action rows are navigation-only; preserve granularity/hover arrows.
        session = tui.Session(binary, fixture.top, fixture.xtc)
        session.send('p\t\r\x05'+DOWN*2+RIGHT)
        session.wait('Representation layers')
        back(2)
        session.send('\x05'+'\x1b[H'+DOWN*3+RIGHT)
        session.wait('Representation layers')
        back(2)
        session.send('\x05'+'\x1b[H'+DOWN*4+RIGHT)
        session.wait('Visual selection')
        back(2)
        checks.append('picked-entity colour, representation and custom-group editor rows open with Right')
        print(json.dumps(dict(status='passed', checks=checks)))
    finally:
        if session:
            session.close()
        os.chdir(previous)
        fixture.tearDownClass()


if __name__ == '__main__':
    main()
