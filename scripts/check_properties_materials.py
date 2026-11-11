#!/usr/bin/env python3
"""Real-terminal property colours, group materials and translucent silhouettes."""
import argparse
import gzip
import importlib.util
import json
import time
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ESC = '\x1b'
UP, DOWN, LEFT, RIGHT, END = [ESC + key for key in ('[A', '[B', '[D', '[C', '[F')]


def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    binary = parser.parse_args().binary.resolve()
    fixture = module('fixture', ROOT / 'tests/trajectory/test_reader.py')
    tui = module('tui', ROOT / 'scripts/check_tui.py')
    fixture.ReaderTests.setUpClass()
    previous = Path.cwd()
    no_color = os.environ.pop('NO_COLOR', None)
    os.chdir(fixture.ReaderTests.root)
    session = None
    checks = []
    try:
        session = tui.Session(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc)
        session.resize(207, 54)
        session.pump(.4)
        see = session.wait

        def save(name):
            # Background layer selection may still be committing after Esc.
            # Open the menu first; never type a filename into the viewer if its
            # intentional busy guard rejected S.
            deadline = time.monotonic() + 20
            while time.monotonic() < deadline:
                session.send('S')
                if 'Saved visualization versions' in '\n'.join(session.screen.display): break
                session.pump(.1)
            else: raise AssertionError('Saved-view menu remained busy')
            session.send('\x0e' + name + '\r')
            see('Saved trajcli-views/' + name + '.pvstate.json.gz')
            session.send(ESC)
            return json.loads(gzip.decompress(Path('trajcli-views', name + '.pvstate.json.gz').read_bytes()))

        # CLI fixtures have no partial charges; the potential must say so explicitly.
        session.send('ccc')
        see('Hydrophobicity')
        state = save('hydrophobic')
        assert state['colors']['scheme_type'] == 'Hydrophobicity'
        session.send('c')
        see('Residue type (VMD)')
        session.send('c')
        see('Residue charge')
        session.send('c')
        see('Potential (formal approximation)')
        state = save('potential')
        assert state['colors']['scheme_type'] == 'Electrostatic'
        assert 'field' not in state['colors']
        session.send('t2\r')
        see('2/16')
        session.send('S\x0f' + str(Path('trajcli-views/potential.pvstate.json.gz').resolve()) + '\r')
        see('Exact view restored')
        session.send(ESC)
        see('Potential (formal approximation)')
        checks.append('hydrophobicity, residue charge and accurately labelled potential cycle in live view, update with frames and survive saved-view restoration')

        session.send('G\x0esegid A' + DOWN + 'My group\r')
        see('Custom: My group')
        session.send(ESC)
        session.send('M')
        see('Materials by group')
        see('Custom: My group')
        # General and type defaults precede assignments; select Protein explicitly.
        screen = '\n'.join(session.screen.display)
        assert screen.index('> General') < screen.index('Protein defaults') < screen.index('Custom: My group')
        session.send('\x06Protein\r' + RIGHT * 2)
        see('Translucent matte')
        session.pump(.4)
        session.send(ESC)
        state = save('group-material')
        assignments = [layer for layer in state['layers'] if layer['material_only']]
        assert len(assignments) == 1 and assignments[0]['expression'] == 'protein'
        assert assignments[0]['material']['opacity'] == .35
        assert state['render_options']['materials']['protein']['opacity'] == 1
        session.send('b')
        session.pump(.4)
        body = [cell for y, row in session.screen.buffer.items() if 1 < y < 49 for cell in row.values() if cell.data.strip()]
        assert body and any(cell.fg not in ('000000', 'black', 'default') for cell in body)
        checks.append('group assignments use independent saved materials; translucent matte with borders retains coloured live-view interiors')

        session.send('M\x06My group\r\r')
        see('Target: Custom: My group')
        session.send('\x06Target\r')
        see('> Preset:')
        session.send(RIGHT * 5)
        see('Preset: Neon')
        session.pump(.4)
        session.send(ESC)
        see('Materials by group')
        session.send(ESC)
        state = save('custom-material')
        custom = next(layer for layer in state['layers'] if layer['name'] == 'Material: Custom: My group')
        assert custom['material']['glow'] == .7
        specs = state['reader']['layer_specs']
        assert any(spec.get('group') == 'My group' for spec in specs)
        session.send('M\x06My group\r\x12')
        session.pump(.4)
        session.send(ESC)
        state = save('reset-material')
        assert not any(layer['name'] == 'Material: Custom: My group' for layer in state['layers'])
        checks.append('fuzzy group selection, detailed material editing, shared Neon preset, named-group identity and reset-to-inherit work without changing global defaults')
        session.send('G\x0esegid A' + DOWN + 'Twin\r')
        see('Custom: Twin')
        session.send(ESC)
        session.send('M\x06My group\r' + RIGHT * 2)
        session.pump(.4)
        session.send('\x06Twin\r\r\x06Neon\r')
        see('Preset: Neon')
        session.send(ESC)
        session.send(ESC)
        state = save('independent-groups')
        assignments = {layer['selection_group']: layer['material'] for layer in state['layers'] if layer['material_only'] and layer['selection_group']}
        assert assignments['My group']['opacity'] == .35
        assert assignments['Twin']['glow'] == .7
        checks.append('custom groups with identical expressions retain independent material assignments')
        # Create and duplicate reusable materials; sliders must edit only the group.
        baseline = save('before-creator')
        session.send('M\x06My group\r\r')
        see('Target: Custom: My group')
        session.send('\x0eFresh material\r')
        see('Saved material: Fresh material')
        session.send('\x06Opacity\r')
        see('> Opacity')
        session.send(LEFT)
        session.pump(.2)
        line = next(line for line in session.screen.display if '> Opacity' in line)
        assert '0.95' in line and '●' in line
        session.send('\x1b[1;2D')
        session.pump(.2)
        assert any('> Opacity' in line and '0.70' in line for line in session.screen.display)
        # Read slider coordinates from the painted terminal, not implementation constants.
        y, line = next((y, line) for y, line in enumerate(session.screen.display) if '> Opacity' in line)
        left, right = line.index('[') + 1, line.index(']') - 1
        session.send(f'\x1b[<0;{right + 1};{y + 1}M')
        session.pump(.2)
        assert any('> Opacity' in line and '1.00' in line for line in session.screen.display)
        session.send(f'\x1b[<32;{left + 1};{y + 1}M')
        session.send(f'\x1b[<0;{left + 1};{y + 1}m')
        session.pump(.2)
        assert any('> Opacity' in line and '0.00' in line for line in session.screen.display)
        session.send('\r0.63\r\x13')
        see('Saved rendering choices and custom material')
        path = fixture.ReaderTests.root / 'materials.json'
        library = json.loads(path.read_text())
        assert library['custom']['Fresh material']['opacity'] == .63
        session.send('\x04\x15Copied material\r')
        see('Saved material: Copied material')
        session.send('\x06Glow\r' + RIGHT * 2 + '\x13')
        see('Saved rendering choices and custom material')
        library = json.loads(path.read_text())
        assert library['custom']['Fresh material']['glow'] == 0
        assert library['custom']['Copied material']['glow'] == .1
        assert library['custom']['Copied material']['opacity'] == .63
        session.send(ESC)
        see('Materials by group')
        session.send(ESC)
        state = save('after-creator')
        group = next(l for l in state['layers'] if l.get('selection_group') == 'My group' and l['material_only'])
        assert group['material']['opacity'] == .63 and group['material']['glow'] == .1
        assert state['render_options']['materials'] == baseline['render_options']['materials']
        assert state['camera'] == baseline['camera']
        # Re-open the editor and find the persisted copy, cancelling a new-name prompt.
        session.send('M\x06My group\r\r\x06Copied material\r')
        see('Preset: Copied material')
        session.send('\x0eAbandoned' + ESC)
        see('Preset: Copied material')
        assert 'Abandoned' not in json.loads(path.read_text())['custom']
        session.send(ESC)
        see('Materials by group')
        session.send(ESC)
        checks.append('new and duplicate materials persist independently; keyboard/coarse/mouse sliders and exact entry update group assignments without moving the camera or changing defaults; nested cancel is safe')
        before_brightness = save('before-brightness')
        session.send('M\r\x06Brightness\r')
        see('> Brightness (whole view)')
        assert 'Preset:' not in '\n'.join(session.screen.display)
        session.send('\x1b[A')
        see('> Base bond width')
        session.send('\x1b[B')
        see('> Brightness (whole view)')
        session.send(RIGHT * 10)
        session.send(ESC);see('Materials by group');session.send(ESC)
        bright = save('brighter-view')
        assert abs(bright['render_options']['brightness'] - 1.5) < 1e-10
        for key in before_brightness['render_options']:
            if key != 'brightness':
                assert bright['render_options'][key] == before_brightness['render_options'][key], key
        for key in ('camera', 'colors', 'appearance', 'reader'):
            assert bright[key] == before_brightness[key], key
        session.send('M\r\x06Brightness\r\x12'+ESC);see('Materials by group');session.send(ESC)
        reset = save('reset-brightness')
        assert reset['render_options']['brightness'] == 1.0
        session.send('S\x0f'+str(fixture.ReaderTests.root/'trajcli-views/brighter-view.pvstate.json.gz')+'\r')
        see('Exact view restored')
        session.send(ESC)
        restored = save('restored-brightness')
        assert abs(restored['render_options']['brightness'] - 1.5) < 1e-10
        checks.append('global brightness slider, reset and saved view restore preserve scientific colours, reader and camera')
        session.send('M')
        session.resize(50, 12)
        session.pump(.3)
        session.send(ESC)
        session.send('D')
        see('Viewer settings')
        session.send(ESC)
        checks.append('group material menu remains escapable after a narrow-terminal resize')
        print(json.dumps({'status': 'passed', 'checks': checks}))
    finally:
        if session is not None:
            session.close()
        os.chdir(previous)
        fixture.ReaderTests.tearDownClass()
        if no_color is not None:
            os.environ['NO_COLOR'] = no_color


if __name__ == '__main__':
    main()
