#!/usr/bin/env python3
"""Exercise the command bar, scripts and Python API against real PTY viewers.

Uses the synthetic trajectory fixture; requires MDAnalysis, pyte and Pillow.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import importlib.util
import json
import math
import os
import shutil
from pathlib import Path
import sys
import time

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python"))
from trajcli import Viewer, CommandError
from check_tui import Session


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary', required=True, type=Path)
    args = parser.parse_args()
    binary = args.binary.resolve()
    spec = importlib.util.spec_from_file_location('fixture', ROOT / 'tests/trajectory/test_reader.py')
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    fixture.ReaderTests.setUpClass()
    work = fixture.ReaderTests.root
    os.chmod(work, 0o700)
    original = Path.cwd()
    os.chdir(work)
    session = None
    checks = []
    pool = ThreadPoolExecutor(max_workers=2)

    def call(action):
        future = pool.submit(action)
        deadline = time.monotonic() + 45
        while not future.done() and time.monotonic() < deadline:
            session.pump(0.03)
            if session.child.poll() is not None:
                raise AssertionError('Viewer exited: ' + '\n'.join(session.screen.display))
        assert future.done(), 'Command timed out: ' + '\n'.join(session.screen.display)
        return future.result()

    try:
        script = work / 'startup with spaces.traj'
        script.write_text('color nucleotide\nrotate y 30\n')
        socket_path = work / 'commands.sock'
        session = Session(binary, fixture.ReaderTests.top, fixture.ReaderTests.xtc,
                          ['--no-tutorial', '--no-water-cache', '--script', str(script),
                           '--control-socket', str(socket_path)])
        view = Viewer(socket_path, timeout=40)
        state = call(view.state)
        assert state['atoms'] == 4 and state['color'] == 'Nucleotide', state
        assert math.isclose(state['camera']['rot_y'], math.pi / 6, abs_tol=1e-8), state
        checks.append('startup command file preserves quoted paths and ordered actions')

        help_heading=call(lambda:view.command('help')).splitlines()[0]
        last_syntax=call(lambda:view.command('help all')).splitlines()[-1]
        session.send('/')
        session.wait('Enter: run')
        session.send('help\r')
        session.wait(help_heading)
        for text in ['group-live', 'projection', 'export', 'source', 'undo', 'set', 'Output complete']:
            assert text in '\n'.join(session.screen.display), text
        session.send('help zoom\r')
        session.wait('zoom FACTOR')
        session.send('help all\r')
        session.wait('PgUp/PgDn')
        first_page = session.screen.display[-10:]
        session.send('\x1b[<65;10;45M')
        assert session.screen.display[-10:] != first_page, 'Mouse wheel did not scroll help'
        session.send('\x1b[6~'*80)
        session.wait(last_syntax)
        session.send('\x1b[5~')
        assert last_syntax not in '\n'.join(session.screen.display), 'PageUp did not leave the last page'
        session.send('help missing-topic\r')
        session.wait('Unknown help topic')
        session.send('help\r')
        session.wait(help_heading)
        checks.append('typed help lists every command, topic syntax works and paging controls stay visible')
        before = call(view.state)
        session.raw.clear()
        session.send('rotate x 15')
        assert b'\x1b[2J' not in session.raw, 'Typing forced a full terminal clear'
        assert len(session.raw) < 5000, f'Typing repainted molecule ({len(session.raw)} bytes)'
        after = call(view.state)
        assert before['camera'] == after['camera'], 'Typing changed the camera'
        session.send('\r')
        session.wait('OK')
        state = call(view.state)
        assert state['camera'] != before['camera']
        session.send('\x1b[A')
        session.wait('> rotate x 15')
        session.send('\x15col')  # Ctrl+U, then complete the command name.
        session.send('\t')
        session.wait('> color ')
        session.send('chain\r')
        session.wait('OK')
        assert call(view.state)['color'] == 'Chain'
        session.send('\x1b')
        checks.append('bar consumes typing, recalls history, completes names and executes shared commands')

        # Commands wait for an existing menu; the queued batch must not block Esc.
        session.send('G')
        session.wait('Species and atom selection')
        pending = pool.submit(lambda: view.command('color nucleotide'))
        session.pump(.3)
        assert not pending.done()
        session.send('\x1b')
        for _ in range(100):
            session.pump(.03)
            if pending.done():
                break
        assert pending.result(timeout=2) == 'OK'
        checks.append('queued Python commands allow an existing menu to close')

        assert call(lambda: view.run(["add 'segid B'", "layer add partner spheres 'segid B'",
                                     "layer color partner '#F0E442'", 'frame 7', 'state']))['frame'] == 7
        state = call(view.state)
        assert state['atoms'] == 8 and state['layers'][0]['colour'] == [240, 228, 66], state
        saved = work / 'exact view.pvstate.json.gz'
        png = work / 'scene.png'
        call(lambda: view.save(saved))
        call(lambda: view.export(png, width=320, height=240))
        image = Image.open(png).convert('RGB')
        assert image.size == (320, 240)
        assert len(set(image.getdata())) > 5, 'Empty PNG'
        call(lambda: view.run(['frame 2', 'layer hide partner', 'color chain']))
        call(lambda: view.load(saved))
        restored = call(view.state)
        assert restored['frame'] == 7 and restored['atoms'] == 8 and restored['color'] == 'Nucleotide', restored
        assert restored['layers'][0]['visible']
        checks.append('selection expansion, layers, exact frame seeking, PNG and saved-view restore finish in order')

        for action in [lambda: view.export(png), lambda: view.save(saved)]:
            try:
                call(action)
                raise AssertionError('Existing output overwritten')
            except CommandError:
                pass
        prior = call(view.state)
        try:
            call(lambda: view.run(['color chain', 'material nonexistent', 'color element']))
            raise AssertionError('Invalid material accepted')
        except CommandError as error:
            assert 'nonexistent' in str(error)
        assert call(view.state)['color'] == 'Chain'
        try:
            call(lambda: view.select('invalid_mdanalysis_keyword'))
            raise AssertionError('Invalid selection accepted')
        except CommandError:
            pass
        assert call(view.state)['atoms'] == prior['atoms']
        call(lambda: view.select('segid B', mode='add', name='Partner', live=True))
        call(lambda: view.frame(9))
        assert call(view.state)['frame'] == 9
        checks.append('errors preserve scene, stop batches, refuse overwrite and allow subsequent commands')

        call(lambda: view.command('text off'))
        session.send('/')
        session.wait('Enter: run')
        session.send('state\r')
        session.wait('"appearance"')
        session.resize(50, 8)
        session.pump(.5)
        assert '> ' in '\n'.join(session.screen.display)
        session.send('\x1b')
        session.resize(207, 49)
        session.close()
        session = None
        assert not socket_path.exists(), 'Control socket was left behind'
        checks.append('bar works with hidden text and tiny terminal; normal exit removes socket')

        # Native static input starts its selection backend lazily.
        socket_path = work / 'static.sock'
        # Omit the trajectory to exercise the native loader and lazy selection backend.
        static_top = work / 'static.pdb'
        shutil.copyfile(ROOT / 'examples/1UBQ.pdb', static_top)
        session = Session(binary, str(static_top), None,
                          ['--no-tutorial', '--control-socket', str(socket_path)])
        static = Viewer(socket_path, timeout=40)
        call(lambda: static.select('resid 1:10'))
        assert 0 < call(static.state)['atoms'] < 660
        static_saved = work / 'static-selected.pvstate.json.gz'
        call(lambda: static.save(static_saved))
        static_count = call(static.state)['atoms']
        session.close()
        session = Session(binary, str(static_top), None,
                          ['--no-tutorial', '--control-socket', str(work / 'cold.sock')])
        cold = Viewer(work / 'cold.sock', timeout=40)
        call(lambda: cold.load(static_saved))
        assert call(cold.state)['atoms'] == static_count
        call(cold.pause)
        session.close()
        session = None
        checks.append('native structure selection and cold saved-view restore initialize their backend')
        print(json.dumps({'checks': checks, 'passed': len(checks)}))
    finally:
        if session:
            # Leave text focus before the helper's Ctrl+X.
            session.send('\x1b')
            session.close()
        pool.shutdown(wait=False, cancel_futures=True)
        os.chdir(original)
        fixture.ReaderTests.tearDownClass()


if __name__ == '__main__':
    main()
