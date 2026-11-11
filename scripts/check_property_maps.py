"""Actual-PTY regression for independent, reversible property palettes."""
import argparse, gzip, importlib.util, json, os, time
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True,type=Path);a=p.parse_args();binary=a.binary.resolve()
    fixture=module('fixture',ROOT/'tests/trajectory/test_reader.py');tui=module('tui',ROOT/'scripts/check_tui.py')
    fixture.ReaderTests.setUpClass();previous=Path.cwd();os.chdir(fixture.ReaderTests.root);s=None
    try:
        s=tui.Session(binary,fixture.ReaderTests.top,fixture.ReaderTests.xtc)
        def save(name):
            s.send('S');s.wait('Saved visualization versions');s.send('\x0e'+name+'\r');s.wait('Saved trajcli-views/'+name+'.pvstate.json.gz');s.send('\x1b')
            return json.loads(gzip.decompress(Path('trajcli-views',name+'.pvstate.json.gz').read_bytes()))
        def palette(name):
            s.send('E\x1b[F\r');s.wait('Matplotlib colour maps');s.send(name+'\r');s.wait('Colours - live preview');s.send('\x1b')
        s.send('ccc');s.wait('Hydrophobicity');palette('viridis')
        before=save('hydro-map');assert before['colors']['scheme_type']=='Hydrophobicity' and before['colors']['colormap']=='viridis'
        defaults=Path('config/trajcli/colour-defaults.json');assert not defaults.exists()
        s.send('cc');s.wait('Potential (formal approximation)');assert save('potential-standard')['colors']['colormap'] is None
        palette('plasma');assert save('potential-map')['colors']['scheme_type']=='Electrostatic'
        s.send('cccccccc');s.wait('Hydrophobicity');restored=save('hydro-restored');assert restored['colors']['colormap']=='viridis'
        s.send('E\x13');s.wait('Saved Hydrophobicity map as your default');s.send('\x1b');assert json.loads(defaults.read_text())=={'Hydrophobicity':'viridis'}
        s.send('E\x1b[F\x12');s.wait('Colour map: Native colours');s.send('\x1b');standard=save('hydro-standard');assert standard['colors']['scheme_type']=='Hydrophobicity' and standard['colors']['colormap'] is None
        assert json.loads(defaults.read_text())=={'Hydrophobicity':'viridis'}
        s.close();s=None
        s=tui.Session(binary,fixture.ReaderTests.top,fixture.ReaderTests.xtc);s.send('ccc');s.wait('Hydrophobicity');assert save('default-new-launch')['colors']['colormap']=='viridis'
        s.send('E\x1b[F\x12\x13');s.wait('Saved Hydrophobicity map as your default');s.send('\x1b');assert json.loads(defaults.read_text())=={}
        # VMD classification is independently selectable, map-safe and restorable.
        s.send('cccc');s.wait('Residue type (VMD)')
        native=save('vmd-native');assert native['colors']['scheme_type']=='ResidueType' and native['colors']['colormap'] is None
        s.send('E');s.wait('basic blue');s.wait('polar green');s.send('\x1b')
        palette('plasma');mapped=save('vmd-map');assert mapped['colors']['scheme_type']=='ResidueType' and mapped['colors']['colormap']=='plasma'
        s.send('E\x1b[F\x12\x1b');assert save('vmd-reset')['colors']['colormap'] is None
        s.send('S\x0f'+str(Path('trajcli-views/vmd-native.pvstate.json.gz').resolve())+'\r');s.wait('Exact view restored');s.send('\x1b')
        assert save('vmd-restored')['colors']['scheme_type']=='ResidueType'
        s.send('L\x0eprotein\x1b[BVMD surface\x1b[B\x06Surface\r\x1b[B\x06Inherit\r\x1b[B\x1b[B\x06restype\r')
        s.wait('Colour: restype');s.send('\x1b[B\r');s.wait('VMD surface | Surface');s.send('\x1b')
        layered=save('vmd-layer');assert layered['layers'][-1]['colour_scheme']=='ResidueType' and layered['layers'][-1]['style']=='Surface'
        print(json.dumps(dict(status='passed',checks=['Hydrophobicity and potential retain their properties','independent maps survive colour cycles and saved views','map selection never writes defaults','explicit save persists only the current property','standard palette is reversible and never overwritten','VMD residue type has a legend, independent reversible maps, saved views and per-layer surface colouring'])))
    finally:
        if s:s.close()
        os.chdir(previous);fixture.ReaderTests.tearDownClass()
if __name__=='__main__':main()
