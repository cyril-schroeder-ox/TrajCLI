#!/usr/bin/env python3
"""Exercise shared shortcuts through a real terminal with synthetic trajectory data."""
import argparse
import importlib.util
import json
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ESC = '\x1b'
UP, DOWN, LEFT, RIGHT = '\x1b[A', '\x1b[B', '\x1b[D', '\x1b[C'
F1, TAB = '\x1bOP', '\t'

def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    fixture = module('fixture', ROOT/'tests/trajectory/test_reader.py')
    tui = module('tui', ROOT/'scripts/check_tui.py')
    fixture.ReaderTests.setUpClass()
    session = None
    previous = Path.cwd()
    os.chdir(fixture.ReaderTests.root)
    checks = []
    try:
        session = tui.Session(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc)
        session.resize(207,54); session.pump(.4)
        def see(text): session.wait(text)
        def absent(text):
            assert text not in '\n'.join(session.screen.display), text
        # New/Edit/Duplicate work with the same controls in every editable list.
        session.send('G\x0e');see('REPLACE expression')
        session.send('seg'+TAB+'A'+DOWN+'Shortcut group'+DOWN+' '+DOWN+RIGHT)
        see('Operation: Add');see('Recompute each frame: [x]')
        session.send(UP);see('Recompute each frame: [x]')
        session.send(F1);see('ProteinView controls - grouped by task')
        absent('Species and atom selection')
        session.send(ESC);see('Name (optional): Shortcut group')
        session.send('\r');see('Custom: Shortcut group')
        session.send('\r');see('EDIT GROUP expression')
        session.send(ESC); session.send('\x04');see('DUPLICATE GROUP expression')
        session.send(ESC); session.send(ESC); session.send('L\x0e');see('> Expression:')
        session.send('protein'+DOWN+'Shortcut layer'+UP)
        see('> Expression: protein')
        session.send(UP+'\x151.6'+UP+'\x152.2')
        see('Atom radius multiplier: 2.2')
        session.send('\r');see('Shortcut layer | Sidechains + CA')
        session.send(DOWN+'\r');see('> Expression: protein')
        session.send(ESC); session.send('\x04');see('> Expression: protein')
        session.send(ESC); session.send(ESC)
        checks.append('Ctrl+N new, Enter edit/apply, Ctrl+D duplicate, Up/Down fields and Tab completion')
        # Shared quality chord; an unmodified q cannot change materials or video quality.
        session.send('\x11M');see('Mesh quality: Medium')
        session.send('\x11\x11');see('Mesh quality: Low')
        session.send('q');see('Mesh quality: Low')
        session.send('\x11');see('Mesh quality: Medium')
        session.send(DOWN);see('> Preset:')
        session.send(UP);see('> Target: Ion spheres')
        session.send('\x04');see('Copy name:')
        session.send('\x15nedsorq'+F1);see('ProteinView controls - grouped by task')
        session.send(ESC);see('Copy name: nedsorq')
        session.send('\r');see('Saved material: nedsorq')
        session.send('\x1b[F\r\x152\r\x13');see('Saved rendering choices and custom material')
        material = json.loads((fixture.ReaderTests.root/'materials.json').read_text())
        assert material['ion_radius_scale'] == 2.0
        session.send(ESC); session.send('H');see('Mesh quality: Medium')
        session.send('nedsorq');see('PNG path: nedsorq_')
        session.send('\x11');see('Mesh quality: High')
        session.send(DOWN+RIGHT);see('> Resolution: 2560x1440')
        session.send(DOWN+LEFT);see('> Mesh quality: Medium')
        session.send(DOWN+RIGHT);see('> Appearance: Terminal view')
        session.send(DOWN+' ');see('> Transparent: yes')
        session.send(DOWN);see('> PNG path: nedsorq_')
        session.send('\x15');see('> PNG path: _')
        session.send(UP);see('> Transparent: yes')
        session.send('\x12');see('> Transparent: no')
        session.send(ESC); session.send('V');see('> Appearance: Terminal view')
        session.send('q');see('Mesh quality: Low')
        session.send('\x11');see('Mesh quality: Medium')
        session.send(DOWN+RIGHT);see('> Mesh quality: High')
        session.send(UP+RIGHT);see('> Appearance: Smooth render')
        session.send(ESC)
        checks.append('Ctrl+Q in live scene/materials/PNG/video; focused values and typed q remain independent')
        session.send('S\x0e');see('Name / path:')
        session.send('nedsorq');see('nedsorq_')
        session.send('\r');see('Saved proteinview-views/nedsorq.pvstate.json.gz')
        import gzip
        state = json.loads(gzip.decompress((fixture.ReaderTests.root/'proteinview-views/nedsorq.pvstate.json.gz').read_bytes()))
        assert state['render_options']['ion_radius_scale'] == 2.0
        assert state['layers'][0]['radius_scale'] == 2.2 and state['layers'][0]['bond_scale'] == 1.6
        session.send(DOWN+'\x13');see('Save current view over this version')
        session.send(ESC);session.send('\x04');see('Copy saved version')
        session.send(ESC);session.send(ESC); session.send('E');see('Colours - live preview')
        session.send('\r112233\r');see('#112233')
        session.send('\x12');absent('#112233')
        session.send(ESC); session.send('D');see('> Download folder')
        session.send(DOWN);see('> Mouse capture: [x]')
        session.send(' ');see('> Mouse capture: [ ]')
        session.send(UP);see('> Download folder')
        session.send(ESC)
        checks.append('saved-view save/duplicate, persisted ion/layer sizes, colour reset, settings checkboxes and literal filenames')
        for old in ('K', 'T', 'U', '?', 'q'):
            session.send(old);absent('materials and geometry');absent('Representation layers');absent('Saved visualization versions');absent('ProteinView controls - grouped by task')
            assert session.child.poll() is None, old
        session.send('G');see('Species and atom selection')
        for old in ('n', 'e', 'd', '\x1bOQ', '\x05'):
            session.send(old);absent('REPLACE expression');absent('EDIT GROUP expression');absent('DUPLICATE GROUP expression')
        session.send(ESC)
        checks.append('legacy aliases and duplicate command shortcuts are inactive')
        # Ctrl+C must quit from every modal, including file-name text inputs.
        for opener in ('H', 'V', 'M', 'E', 'S', 'G', 'L', 'D', 'G\x0e', 'L\x0e', 'M\x04'):
            session.send(opener)
            session.send('\x03')
            session.child.wait(timeout=8)
            assert session.child.returncode == 0, (opener, session.child.returncode)
            os.close(session.master); session = None
            if opener != 'M\x04':
                session = tui.Session(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc)
        checks.append('Ctrl+C exits every modal and text editor without getting trapped')
        print(json.dumps({'status':'passed','checks':checks}))
    finally:
        if session is not None: session.close()
        os.chdir(previous)
        fixture.ReaderTests.tearDownClass()

if __name__ == '__main__': main()
