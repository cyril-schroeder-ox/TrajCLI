#!/usr/bin/env python3
"""PTY regression for live binding edits, reviewed import/export and complete references."""
import argparse, importlib.util, json, os
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
ESC, DOWN, UP = '\x1b', '\x1b[B', '\x1b[A'
def module(name, path):
    spec=importlib.util.spec_from_file_location(name,path); value=importlib.util.module_from_spec(spec);spec.loader.exec_module(value);return value

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--binary',required=True,type=Path);args=parser.parse_args();args.binary=args.binary.resolve()
    fixtures=module('fixtures',ROOT/'tests/trajectory/test_reader.py').ReaderTests
    tui=module('tui',ROOT/'scripts/check_tui.py');fixtures.setUpClass();previous=Path.cwd();os.chdir(fixtures.root);session=None;checks=[]
    def start():
        value=tui.Session(args.binary.resolve(),fixtures.top,fixtures.xtc);value.resize(207,54);value.pump(.3);return value
    def editor():
        session.send('D\x06Keyboard bindings\r\r');session.wait('Keyboard bindings');session.wait('Viewport actions')
    def choose(action):
        session.send('\x06'+action+'\r');session.wait('> '+action.replace('_',' '))
    def close(): session.send(ESC);session.send(ESC)
    path=fixtures.root/'config/proteinview/keys.json';shared=fixtures.root/'shared.json';export=fixtures.root/'export.json'
    shared.write_text(json.dumps({'selection':'G','layers':'e'}))
    try:
        session=start();editor();choose('selection');session.send('\r\x15e\r');session.wait('Bindings applied and remembered.');assert json.loads(path.read_text())['selection']=='e'
        close();session.send('e');session.wait('Species and atom selection');session.send(ESC)
        session.send('\x07\x06All keyboard shortcuts\r');session.wait('Topics > All keyboard shortcuts');session.send(ESC);session.send(ESC)
        editor();choose('layers');session.send('\r\x15e\r');session.wait('already assigned to selection');assert json.loads(path.read_text())['selection']=='e';session.send(ESC)
        session.send('\x0f'+str(shared)+'\r');session.wait('Review import:');session.send(ESC);assert json.loads(path.read_text())['selection']=='e'
        session.send('\x0f'+str(shared)+'\r');session.wait('Review import:');session.send('\r');session.wait('Bindings applied and remembered.');assert json.loads(path.read_text())=={'layers':'e'}
        assert json.loads(shared.read_text())=={'selection':'G','layers':'e'}
        session.send('\x13\x15'+str(export)+'\r');session.wait('Exported ');full=json.loads(export.read_text());assert full['layers']=='e' and full['selection']=='G';assert len(full)>=74
        before=export.read_bytes();session.send('\x13\x15'+str(export)+'\r');session.wait('Replace');session.send(ESC);assert export.read_bytes()==before;session.send(ESC)
        close();session.send('e');session.wait('Representation layers');session.send(ESC)
        session.close();session=start();session.send('e');session.wait('Representation layers');session.send(ESC)
        checks.append('Live edits persist across sessions; occupied keys are rejected; imports are reviewed/cancellable and never overwrite the shared source; complete effective maps export atomically and preserve existing files on cancel')
        editor();choose('layers');session.send('\x12');session.wait('Bindings applied and remembered.');assert json.loads(path.read_text())=={}
        close();session.send('L');session.wait('Representation layers');session.send(ESC)
        session.send('\x07\x06All functionalities\r');session.wait('Topics > All functionalities');session.send(ESC);session.send(ESC)
        checks.append('Reset restores the active profile default; complete shortcut and functionality pages are searchable and reachable through the compact guide')
        print(json.dumps({'status':'passed','checks':checks}))
    finally:
        if session:session.close()
        os.chdir(previous);fixtures.tearDownClass()
if __name__=='__main__':main()
