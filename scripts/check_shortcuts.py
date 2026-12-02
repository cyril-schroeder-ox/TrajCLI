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
HELP, TAB = '\x07', '\t'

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
        # FineDots adds independent subcells without changing saved framing.
        session.send('S\x0efine-before\r');see('Saved trajcli-views/fine-before.pvstate.json.gz')
        session.send(ESC);session.send('m');see('FineDots')
        assert any(0xf0000 <= ord(c) < 0xf8000 for line in session.screen.display for c in line)
        session.send('S\x0efine-after\r');see('Saved trajcli-views/fine-after.pvstate.json.gz')
        import gzip
        views=fixture.ReaderTests.root/'trajcli-views'
        before=json.loads(gzip.decompress((views/'fine-before.pvstate.json.gz').read_bytes()))
        after=json.loads(gzip.decompress((views/'fine-after.pvstate.json.gz').read_bytes()))
        assert before['camera']==after['camera'] and after['render_mode']=='FineDots'
        session.send(ESC)
        for mode in ('Octant', 'Quadrant', 'HD', 'ASCII', 'Braille'):
            session.send('m'); see(mode + ' | spin:')
        # Keep the following saved-view list fixtures independent.
        for path in views.glob('fine-*.pvstate.json.gz'):path.unlink()
        checks.append('FineDots emits denser single-cell glyphs, preserves exact camera state and cycles through Octant, Quadrant, HD and ASCII back to Braille')
        # New/Edit/Duplicate work with the same controls in every editable list.
        session.send('G\x0e');see('REPLACE expression')
        session.send('seg'+TAB+'A'+DOWN+'Shortcut group'+DOWN+' '+DOWN+RIGHT)
        see('Operation: Add');see('Recompute each frame: [x]')
        session.send(UP);see('Recompute each frame: [x]')
        session.send(HELP);see('TrajCLI guide - topics')
        absent('Species and atom selection')
        session.send('\x06mesh qlty');see('Find: mesh qlty_')
        see('Ctrl+Q mesh Quality')
        session.send('\r');see('Topics >');session.send(ESC);see('Enter/Right: details')
        session.send('\x06\x15zzzzzzzzzzzzzz');see('0 matches');see('No matches.')
        session.send('\x15atom radius');see('Materials / atom radius / bond width')
        session.resize(50,8);session.pump(.3);see('Find: atom radius')
        session.resize(207,54);session.pump(.3)
        session.send(ESC);see('Ctrl+F: find')
        session.send(ESC);see('Name (optional): Shortcut group')
        checks.append('Ctrl+F live fuzzy guide search, exact-first results, no matches, resize, browse and Esc restore the same editor')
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
        session.send('\x11M\x06Protein defaults\r\r'+RIGHT*2);see('Mesh quality: Medium')
        session.send('\x11\x11');see('Mesh quality: Low')
        session.send('q');see('Mesh quality: Low')
        session.send('\x11');see('Mesh quality: Medium')
        session.send(DOWN);see('> Preset:')
        session.send(UP);see('> Target: Ion spheres')
        session.send('\x04');see('Copy name:')
        session.send('\x15nedsorq'+HELP);see('TrajCLI guide - topics')
        session.send(ESC);see('Copy name: nedsorq')
        session.send('\r');see('Saved material: nedsorq')
        session.send('\x1b[F\r\x152\r\x13');see('Saved rendering choices and custom material')
        material = json.loads((fixture.ReaderTests.root/'materials.json').read_text())
        assert material['ion_radius_scale'] == 2.0
        session.send(ESC);see('Materials by group');session.send(ESC); session.send('H');see('Mesh quality: Medium')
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
        session.send('\r');see('Saved trajcli-views/nedsorq.pvstate.json.gz')
        import gzip
        state = json.loads(gzip.decompress((fixture.ReaderTests.root/'trajcli-views/nedsorq.pvstate.json.gz').read_bytes()))
        assert state['render_options']['ion_radius_scale'] == 2.0
        assert state['layers'][0]['radius_scale'] == 2.2 and state['layers'][0]['bond_scale'] == 1.6
        session.send(DOWN+'\x13');see('Save current view over this version')
        session.send(ESC);session.send('\x04');see('Copy saved version')
        session.send(ESC);session.send(ESC); session.send('E');see('Colours - live preview')
        session.send('\r'+DOWN+'112233\r');see('#112233')
        session.send('\x12');absent('#112233')
        session.send(ESC); session.send('D');see('> Download folder')
        session.send(DOWN);see('> Mouse capture: [x]')
        session.send(' ');see('> Mouse capture: [ ]')
        session.send(UP);see('> Download folder')
        session.send(ESC)
        checks.append('saved-view save/duplicate, persisted ion/layer sizes, colour reset, settings checkboxes and literal filenames')
        session.send('D')
        session.send(DOWN+DOWN);see('> Keyboard layout: English')
        session.send(RIGHT);see('> Keyboard layout: Swiss German')
        assert json.loads((fixture.ReaderTests.root/'config/trajcli/keyboard.json').read_text())['layout']=='swiss'
        session.send(ESC)
        session.send('S\x0elayout-before\r');see('Saved trajcli-views/layout-before.pvstate.json.gz')
        session.send(ESC);session.send('y');session.send('S\x0elayout-after\r');see('Saved trajcli-views/layout-after.pvstate.json.gz')
        def saved_view(name):
            return json.loads(gzip.decompress((fixture.ReaderTests.root/f'trajcli-views/{name}.pvstate.json.gz').read_bytes()))
        assert saved_view('layout-after')['camera']['zoom'] > saved_view('layout-before')['camera']['zoom']
        session.send(ESC);session.send('G\x0eprotein'+DOWN+'Profile chains\r');see('Custom: Profile chains');session.send(ESC);session.send('\x1b[1;5D');see('Chain B')
        session.send('\x1b[1;5C');see('Chain A')
        session.send('\x1bOP');absent('TrajCLI guide - topics')
        session.send(HELP);see('TrajCLI guide - topics')
        session.send('\x06previous chain');see('> Ctrl+Left: Previous chain')
        session.send(ESC)
        session.send(ESC)
        session.close();session = tui.Session(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc)
        session.send('D'+DOWN*2);see('> Keyboard layout: Swiss German')
        session.send(LEFT);see('> Keyboard layout: English')
        session.send(ESC);session.send('G\x0eprotein'+DOWN+'Profile chains\r');see('Custom: Profile chains');session.send(ESC);session.send('j');see('Chain A')
        session.send('[');see('Chain B')
        session.send(']');see('Chain A')
        checks.append('Ctrl+G help replaces F1; Swiss Ctrl+Left/Right and y/x work, settings switch live and persist across sessions')
        for old in ('K', 'T', '?', 'q'):
            session.send(old);absent('materials and geometry');absent('Representation layers');absent('Saved visualization versions');absent('TrajCLI guide - topics')
            assert session.child.poll() is None, old
        session.send('G');see('Species and atom selection')
        for old in ('n', 'e', 'd', '\x1bOQ', '\x05'):
            session.send(old);absent('REPLACE expression');absent('EDIT GROUP expression');absent('DUPLICATE GROUP expression')
        session.send(ESC)
        checks.append('legacy aliases and duplicate command shortcuts are inactive')
        # Every editor/window must return to the viewport with Esc; help returns
        # to the same editor first. Invalid input must not defeat cancellation.
        for opener in ('H', 'V', 'M\x06Protein defaults\r\r', 'E', 'S', 'G', 'L', 'D', 't', '\x0b',
                       'G\x0e', 'L\x0e', 'M\x06Protein defaults\r\r\x04', 'M\x06Protein defaults\r\r'+DOWN+DOWN+'\r',
                       'E\r', 'S\x0e', 'S\x0f', 'Hinvalid.txt\r', 'G\x0ethis_is_invalid\r'):
            session.send(opener+HELP);see('TrajCLI guide - topics')
            session.send(ESC)
            for _ in range(3):session.send(ESC)
            session.send('D');see('> Download folder')
            session.send(ESC)
        session.send('V\r');see('REC')
        session.send('G');see('Species and atom selection')
        session.send(ESC);see('REC')
        session.send(ESC);session.send('D');see('> Download folder')
        session.send(ESC)
        session.pump(.5)
        absent('Save recording')
        # Stop, then cancel while the bounded encoder is finishing or naming.
        session.send('V\r');see('REC')
        session.send('V'+ESC);session.send('D');see('> Download folder')
        session.send(ESC)
        session.pump(.5);absent('Save recording')
        # A requested export continues safely after dismissing its window.
        session.send('Hescaped-export.png\r'+ESC);session.send('D');see('> Download folder')
        session.send(ESC)
        see('Saved ')
        assert (fixture.ReaderTests.root/'escaped-export.png').is_file()
        checks.append('Esc leaves all windows, editors, invalid forms and recording states; active recording respects child-menu cancellation; PNG saves finish after dismissal')
        # Ctrl+C must offer quit choices from every modal, including file-name text inputs.
        for opener in ('H', 'V', 'M\x06Protein defaults\r\r', 'E', 'S', 'G', 'L', 'D', 'G\x0e', 'L\x0e', 'M\x06Protein defaults\r\r\x04'):
            session.send(opener)
            session.send('\x03');see('Quit TrajCLI?')
            session.send(ESC);session.send('\x18')
            session.child.wait(timeout=8)
            assert session.child.returncode == 0, (opener, session.child.returncode)
            os.close(session.master); session = None
            if opener != 'M\x06Protein defaults\r\r\x04':
                session = tui.Session(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc)
        checks.append('Ctrl+C offers quit choices from every modal/editor; Esc returns and Ctrl+X exits without a prompt')
        print(json.dumps({'status':'passed','checks':checks}))
    finally:
        if session is not None: session.close()
        os.chdir(previous)
        fixture.ReaderTests.tearDownClass()

if __name__ == '__main__': main()
