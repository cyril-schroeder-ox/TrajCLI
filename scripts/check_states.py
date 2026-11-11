"""End-to-end visualization state checks using synthetic files and a real PTY."""
import argparse
import importlib.util
import gzip
import json
import os
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]

def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    value = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(value)
    return value

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--binary', required=True, type=Path)
    parser.add_argument('--sample', type=Path, help='Keep the synthetic state JSON for format/size inspection')
    parser.add_argument('--launcher', type=Path, help='Exercise the installed trajcli launcher as well as the binary')
    args = parser.parse_args()
    binary = args.binary.resolve()
    fixture = module('fixture', ROOT/'tests/trajectory/test_reader.py')
    tui = module('tui', ROOT/'scripts/check_tui.py')
    fixture.ReaderTests.setUpClass()
    folder = fixture.ReaderTests.root
    session = None
    original_popen = tui.subprocess.Popen
    launch_mode = 'trajectory'
    state = folder/'trajcli-views/baseline.pvstate.json.gz'
    def launch(argv, **kwargs):
        kwargs['cwd'] = ROOT if launch_mode=='reopen' else folder
        if launch_mode in ('reopen','settings'):
            command = [str(binary)]
            if launch_mode == 'reopen':
                command += ['--load-state', str(state)]
            else:
                command += [fixture.ReaderTests.top,'--trajectory',fixture.ReaderTests.xtc,'--frame','10','--apply-state',str(state)]
            command += ['--python', sys.executable, '--materials',str(folder/'materials.json'), '--export-dir',str(folder)]
            argv = command
        elif launch_mode == 'native':
            argv = list(argv)
            index = argv.index('--trajectory')
            del argv[index:index+2]
        if args.launcher is not None:
            argv=[str(args.launcher.resolve()),*argv[1:],'--local']
        return original_popen(argv,**kwargs)
    tui.subprocess.Popen = launch
    def start():
        value=tui.Session(binary,fixture.ReaderTests.top,fixture.ReaderTests.xtc)
        value.resize(207,54)
        value.pump(0.5)
        return value
    def view(value):
        value.pump(0.3)
        return tuple((value.screen.buffer[y][x].data,value.screen.buffer[y][x].fg,value.screen.buffer[y][x].bg) for y in range(1,51) for x in range(207))
    def save(value,name):
        value.send('S'); value.wait('Saved visualization versions')
        value.send('\x0e'+name+'\r'); value.wait('Saved trajcli-views/'+name+'.pvstate.json.gz')
        value.send('\x1b')
    try:
        session=start()
        session.send('G\r');session.wait('REPLACE expression')
        session.send('segid A B\x1b[BComplex\r');session.wait('Custom: Complex')
        session.send('\x1b')
        session.send('L');session.wait('Representation layers')
        session.send('\x0esegid A\r');session.wait('segid A | Sidechains + CA')
        session.send('\x1b')
        session.send('M\x06Protein defaults\r\r');session.wait('Rendering: materials and geometry')
        session.send('\x04\x15State matte\r');session.wait('Saved material: State matte')
        session.send('\x1b');session.wait('Materials by group');session.send('\x1b')
        session.send('\x1b[D\x1b[D\x1b[B+')
        session.send('t16\r');session.wait('16/16')
        for invalid in ('0', '17'):
            session.send('t'+invalid+'\r');session.wait('Go to frame (1-16)')
            assert '16/16' in '\n'.join(session.screen.display)
            session.send('\x1b')
        session.send('t1\r');session.wait('1/16')
        session.send('t8\r');session.wait('8/16')
        baseline=view(session)
        save(session,'baseline')
        data=json.loads(gzip.decompress(state.read_bytes()))
        if args.sample is not None: args.sample.write_text(json.dumps(data,indent=2))
        assert data['reader']['frame']==7
        assert data['reader']['custom_groups']['Complex']['recompute'] is False
        assert data['layers'][0]['expression']=='segid A'
        assert 'State matte' in data['materials']['custom']
        assert not Path(data['source']['topology']).is_absolute()
        session.send('\x1b[C\x1b[C\x1b[A\x1b[A--cvm')
        session.send('t3\r');session.wait('3/16')
        assert view(session)!=baseline
        session.send('S');session.wait('Saved visualization versions')
        session.send('\x1b[B\x0f');session.wait('Exact view restored at its saved frame')
        session.send('\x1b');session.wait('8/16')
        assert view(session)==baseline,'Same-session viewport/colour mismatch'
        session.close();session=None
        launch_mode='reopen';session=start();session.wait('8/16')
        assert view(session)==baseline,'Cross-session viewport/colour mismatch'
        session.close();session=None
        launch_mode='settings';session=start();session.wait('11/16')
        save(session,'applied')
        applied=json.loads(gzip.decompress((folder/'trajcli-views/applied.pvstate.json.gz').read_bytes()))
        assert applied['reader']['frame']==10
        assert applied['layers']==data['layers']
        assert applied['appearance']==data['appearance']
        session.close();session=None
        launch_mode='native';session=start();native=view(session)
        save(session,'native')
        assert json.loads(gzip.decompress((folder/'trajcli-views/native.pvstate.json.gz').read_bytes()))['reader'] is None
        session.send('\x1b[D\x1b[D\x1b[D\x1b[Dccm');assert view(session)!=native
        session.send('S');session.wait('Saved visualization versions')
        session.send('\x1b[H'+'\x0f'+str(folder/'trajcli-views/native.pvstate.json.gz')+'\r');session.wait('View restored')
        session.send('\x1b');assert view(session)==native,'Native viewport mismatch'
        print(json.dumps(dict(status='passed',checks=['one-based seek: first/last frames and invalid bounds through t/colon','same-session exact rendered viewport and colours','reopen state across sessions using relative topology/trajectory paths','apply settings retains current frame','representation layers, named frozen groups and embedded custom materials','native static scenes and explicit state-file load path'])))
    finally:
        if session is not None:session.close()
        tui.subprocess.Popen=original_popen
        fixture.ReaderTests.tearDownClass()

if __name__=='__main__': main()
