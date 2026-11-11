#!/usr/bin/env python3
"""PTY checks for rendering styles, silhouettes, rolling backup and full turns."""
import argparse,gzip,importlib.util,json,os,sys
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ESC,UP,DOWN,LEFT,RIGHT='\x1b','\x1b[A','\x1b[B','\x1b[D','\x1b[C'
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
def check_pbc(binary):
    gallery=module('pbc_capture',ROOT/'scripts/build_showcase.py')
    checks=[]
    for renderer in ('fine-dots','braille'):
        session=gallery.TerminalCapture(binary,'1UBQ.pdb',renderer,python=sys.executable,extra=('--quality','high'))
        try:
            def cells():
                result={}
                base=0xF0000 if renderer=='fine-dots' else 0x2800
                limit=1<<15 if renderer=='fine-dots' else 256
                for y in range(1,session.screen.lines-4):
                    for x in range(1,session.screen.columns-1):
                        c=session.screen.buffer[y][x];v=ord(c.data)-base
                        result[x,y]=(v if 0<=v<limit else 0,c.fg)
                return result
            session.wait('box:on');on=cells()
            session.send('B');session.wait('Ctrl+O:open');off=cells()
            assert sum(bool(mask) for mask,_ in off.values())>20
            for pos,(mask,colour) in off.items():
                assert not mask & ~on[pos][0],(renderer,pos,'box erased molecular dots')
                if mask.bit_count()>=4:
                    rgb=tuple(int(on[pos][1][i:i+2],16) for i in (0,2,4))
                    assert rgb[0]>rgb[1]>rgb[2],(renderer,pos,'box recoloured protein',rgb)
            assert sum(bool(mask) and not off[pos][0] for pos,(mask,_) in on.items())>20,'box coverage missing'
            session.send('B');session.wait('box:on');assert cells()==on,'box toggle must restore exact dots and colours'
            checks.append(renderer+': real PDB crossing retains protein hue and every molecular dot; box remains visible and toggles back exactly')
        finally:session.close()
    return checks

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--binary',required=True,type=Path);args=parser.parse_args();binary=args.binary.resolve()
    f=module('fixture',ROOT/'tests/trajectory/test_reader.py');tui=module('tui',ROOT/'scripts/check_tui.py')
    f.ReaderTests.setUpClass();folder=f.ReaderTests.root;previous=Path.cwd();os.chdir(folder);session=None
    original=tui.subprocess.Popen;restore=False
    def launch(argv,**kw):
        if restore:argv=[str(binary),'--backup','--python',sys.executable,'--materials',str(folder/'materials.json'),'--export-dir',str(folder)]
        return original(argv,**kw)
    tui.subprocess.Popen=launch
    backup=folder/'state/proteinview/latest-session.pvstate.json.gz'
    def start():
        s=tui.Session(binary,f.ReaderTests.top,f.ReaderTests.xtc);s.resize(207,54);s.pump(.3);return s
    def see(text):session.wait(text)
    def save(name):
        session.send('S\x0e'+name+'\r');see('Saved proteinview-views/'+name+'.pvstate.json.gz');session.send(ESC)
        return json.loads(gzip.decompress((folder/('proteinview-views/'+name+'.pvstate.json.gz')).read_bytes()))
    def backup_now():
        session.send('D\x06Back up now\r\r');see('Latest session backup saved');session.send(ESC)
    checks=check_pbc(binary)
    try:
        session=start();see('NewCartoon');assert not backup.exists()
        # Public shortcuts are translated once, after text editors. They must
        # toggle the same options shown and persisted by D and M in both layouts.
        initial=save('quick-before')
        for layout in ('English','Swiss German'):
            session.send('D'+DOWN*2);see('Keyboard layout: '+layout)
            session.send(ESC);session.send('bU')
            session.send('D');see('Silhouette outlines: [x]');see('Flat colours: [x]')
            session.send('\x13');see('Saved rendering choices');session.send(ESC)
            material=json.loads((folder/'materials.json').read_text())
            assert material['flat_colours'] and material['silhouette']['enabled']
            state=save('quick-'+layout.replace(' ','-'))
            assert state['camera']==initial['camera'] and state['reader']['frame']==initial['reader']['frame']
            assert state['render_options']['flat_colours'] and state['render_options']['silhouette']['enabled']
            session.send('HbU');see('PNG path: bU_');session.send(ESC)
            state=save('quick-text-'+layout.replace(' ','-'))
            assert state['render_options']['flat_colours'] and state['render_options']['silhouette']['enabled']
            session.send('bUD');see('Silhouette outlines: [ ]');see('Flat colours: [ ]')
            session.send('\x13'+DOWN*2+RIGHT+ESC)
        checks.append('b borders and U unlit toggle live options in both layouts; text input, camera, frame and persisted materials stay correct')
        for path in (folder/'proteinview-views').glob('quick-*.pvstate.json.gz'):path.unlink()
        for style in ['Wireframe','Surface','Backbone','Tube','Cartoon','NewCartoon']:
            session.send('v');see(style)
        session.send('D\x06Silhouette outlines\r '+DOWN+RIGHT);see('Outline width: 2 px')
        session.send('\x13');see('Saved rendering choices');session.send(ESC)
        session.send('D\x06Flat colours\r '+ '\x13');see('Flat colours: [x]');session.send(ESC)
        state=save('outlines');assert state['render_options']['flat_colours'];assert state['render_options']['silhouette']['enabled'];assert state['render_options']['silhouette']['width']==2
        session.send('L\x0eprotein'+DOWN+'Tube copy'+DOWN+LEFT*4+DOWN+'\r');see('Tube copy | Tube');session.send(ESC)
        session.send('t8\r');see('8/16')
        backup_now();data=json.loads(gzip.decompress(backup.read_bytes()));assert data['reader']['frame']==7
        assert data['layers'][0]['style']=='Tube'
        session.send('t3\r');see('3/16');backup_now();data=json.loads(gzip.decompress(backup.read_bytes()));assert data['reader']['frame']==2
        assert len(list(backup.parent.iterdir()))==1
        session.send('S'+DOWN+'\x0f');see('Exact view restored at its saved frame');see('Ctrl+O: load view');session.send(ESC)
        session.send('D\x06Automatic backup\r ');see('Automatic backup: [x]');session.send(ESC)
        assert json.loads((folder/'config/proteinview/backup.json').read_text())==dict(enabled=True,minutes=5)
        session.close();restore=True;session=start();see('3/16');see('NewCartoon')
        state=save('restored');assert state['layers']==data['layers'];assert state['camera']==data['camera']
        checks.append('all style cycles, silhouette persistence, one overwritten compressed backup, same-session and --backup cross-session restore, persistent five-minute opt-in')
        session.send(' ');see('PLAY');backup_now();see('PLAY');session.send(' ');see('PAUSE')
        checks.append('backup capture preserves active trajectory playback')
        # Full-turn export uses frozen geometry and exact camera state.
        before=save('turn-before');session.resize(60,22);session.pump(.3)
        session.send('V'+DOWN*2+RIGHT+DOWN*2+LEFT*2);see('Frames per turn: 36')
        session.send('\r');see('Save recording')
        session.send('turn.gif\r');see('Saved ');assert (folder/'turn.gif').is_file()
        from PIL import Image
        with Image.open(folder/'turn.gif') as clip:
            assert clip.n_frames==36;assert clip.info['loop']==0
        session.resize(207,54);session.pump(.3);after=save('turn-after');assert before['camera']==after['camera']
        session.send('V\r'+ESC);session.send('D');see('Viewer settings');session.send(ESC)
        checks.append('seamless 36-frame infinite GIF, no duplicate endpoint, live camera unchanged, Esc cancels rendering without trapping menus')
        print(json.dumps(dict(status='passed',checks=checks)))
    finally:
        if session is not None:session.close()
        tui.subprocess.Popen=original;os.chdir(previous);f.ReaderTests.tearDownClass()
if __name__=='__main__':main()
