"""Display-only periodic instances, saved settings and unchanged atom identity."""
import argparse, gzip, importlib.util, json
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
def module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    result = importlib.util.module_from_spec(spec); spec.loader.exec_module(result); return result
def main():
    parser=argparse.ArgumentParser(); parser.add_argument('--binary',required=True,type=Path)
    binary=parser.parse_args().binary.resolve()
    gallery=module('gallery',ROOT/'scripts/build_showcase.py')
    fixtures=module('fixtures',ROOT/'tests/trajectory/test_reader.py').ReaderTests
    fixtures.setUpClass(); session=None
    try:
        session=gallery.TerminalCapture(binary,fixtures.top,'braille',python=__import__('sys').executable,
            columns=207,rows=54,extra=('--trajectory',fixtures.xtc,'--no-water-cache'))
        session.wait('1/16')
        def saved(name):
            session.send('S\x0e'+name+'\r');session.wait('Saved proteinview-views/'+name+'.pvstate.json.gz');session.send('\x1b')
            return json.loads(gzip.decompress((Path(session.temporary.name)/'proteinview-views'/(name+'.pvstate.json.gz')).read_bytes()))
        session.send('O');before=saved('before')
        session.send('\x17');session.wait('Periodic images');session.wait('1 cells including the original')
        session.send('\x1b[C');session.wait('3 cells including the original')
        session.send('\x1b[B\x1b[C');session.wait('9 cells including the original')
        session.send('\x1b[B\x1b[C');session.wait('27 cells including the original')
        session.send('\x1b[C');session.wait('At most 27 displayed cells')
        session.send('\x17');session.wait('Ctrl+O:open');session.send('O')
        after=saved('images')
        assert after['render_options']['periodic_images']['counts']==[1,1,1]
        assert before['reader']==after['reader']
        assert before['source']==after['source'] and before['camera']==after['camera']
        session.send('\x17\x1b[B\x1b[D');session.wait('Both directions: no')
        session.send('\x1b');session.wait('Ctrl+O:open')
        assert saved('positive')['render_options']['periodic_images']['symmetric'] is False
        print(json.dumps(dict(status='passed',checks=['X/Y/Z arrow controls and reversible opener','bounded 27 shared-geometry cells','saved display settings leave reader indices, coordinates and camera unchanged'])))
    finally:
        if session:session.close()
        fixtures.tearDownClass()
if __name__=='__main__': main()
