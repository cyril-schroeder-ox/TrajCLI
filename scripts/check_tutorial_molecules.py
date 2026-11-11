#!/usr/bin/env python3
"""Isolated real-PTY checks of first-run preferences and sugar/lipid layers."""
import argparse,codecs,fcntl,gzip,importlib.util,json,os,pty,struct,subprocess,tempfile,termios,time
from pathlib import Path
import pyte
ROOT=Path(__file__).resolve().parents[1]
ESC='\x1b';DOWN=ESC+'[B';HOME=ESC+'[H';RIGHT=ESC+'[C'
def module(name,path):
    s=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(s);s.loader.exec_module(m);return m

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True,type=Path);args=p.parse_args();binary=args.binary.resolve()
    gallery=module('gallery',ROOT/'scripts/build_showcase.py');checks=[]
    with tempfile.TemporaryDirectory(prefix='pv-first-run-') as temp:
        folder=Path(temp)
        class Tour(gallery.TerminalCapture):
            def __init__(self,extra=(),welcome=True):
                self.master,slave=pty.openpty();fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack('HHHH',30,100,0,0))
                self.screen=pyte.Screen(100,30);self.stream=pyte.Stream(self.screen);self.decoder=codecs.getincrementaldecoder('utf8')();self.history=[];self.pending=''
                env=dict(os.environ,TERM='xterm-256color',XDG_CONFIG_HOME=str(folder/'config'),XDG_STATE_HOME=str(folder/'state'),XDG_CACHE_HOME=str(folder/'cache'));env.pop('PROTEINVIEW_NO_TUTORIAL',None)
                self.process=subprocess.Popen([str(binary),str(ROOT/'examples/1UBQ.pdb'),'--export-dir',str(folder),'--materials',str(folder/'materials.json'),'--keyboard-layout','swiss','--bind','zoom_in=F2',*extra],stdin=slave,stdout=slave,stderr=slave,env=env,cwd=folder,start_new_session=True)
                os.close(slave);self.wait('Welcome to ProteinView' if welcome else 'Ctrl+O:open')
            def close(self):
                if self.process.poll() is None:self.send('\x18');self.process.wait(timeout=5)
                os.close(self.master)
        s=None
        try:
            s=Tour()
            borders=None
            for page in range(1,10):
                if page>1:s.send(RIGHT)
                s.wait(str(page)+'/9')
                current=tuple((x,y,c) for y,line in enumerate(s.screen.display) for x,c in enumerate(line) if c in '┌┐└┘╭╮╰╯')
                assert len(current)==4, current
                if borders is None:borders=current
                else:assert current==borders, (page,current,borders)
            s.send('\x1b[H'+'\r');s.wait('Move around your molecule');s.wait('F2')
            s.resize(50,12);s.send(DOWN*5);s.send(ESC);s.wait('Ctrl+C:quit')
            # Narrow footers retain selection state and the quit hint. The
            # open shortcut remains functional even when its hint is clipped.
            assert 'Pick: Chain' in '\n'.join(s.screen.display)
            s.send('\x0f');s.wait('Open molecule / append trajectories');s.send(ESC)
            s.close();s=None
            pref=folder/'config/proteinview/tutorial.json';assert not pref.exists()
            s=Tour();s.send(' ');s.wait('[x]');assert json.loads(pref.read_text())['dont_show_again']
            s.send('\x03');s.wait('Quit ProteinView?');s.send(ESC);s.wait('Welcome to ProteinView');s.close();s=None
            s=Tour(welcome=False);assert 'Welcome to ProteinView' not in '\n'.join(s.screen.display)
            s.send('\x07');s.wait('ProteinView guide');s.send('\x14');s.wait('Welcome to ProteinView');s.wait('[x]')
            s.send(' ');assert not json.loads(pref.read_text())['dont_show_again'];s.send(ESC);s.wait('ProteinView guide');s.close();s=None
            s=Tour();s.send(ESC);s.wait('Ctrl+O:open');s.close();s=None
            s=Tour(('--no-tutorial',),welcome=False);s.close();s=None
            assert not json.loads(pref.read_text())['dont_show_again']
            s=Tour(('--tutorial',));s.send('G');s.wait('ProteinView guide');s.send(ESC);s.wait('Ctrl+O:open');s.close();s=None
            checks.append('normal startup, identical border geometry on all nine pages, nine-page tutorial navigation, remapped/Swiss keys, small terminals, Esc without preference changes, atomic remembered opt-out across launches, reversible guide reopening, explicit CLI overrides and visible quit/cancel')
        finally:
            if s:s.close()
    s=gallery.TerminalCapture(binary,str(ROOT/'tests/fixtures/sugar-lipids.pdb'),'braille',python=os.sys.executable,columns=180,rows=50)
    try:
        s.send('G');s.wait('Sugars');s.wait('Lipids');s.send(ESC)
        for expression,name,style in [('resname NAG BMA FUC SIA XYL','Glycans','Sugars: SNFG symbols'),('resname POV','Membrane','Lipids: Heads and tails')]:
            s.send('L\x0e'+expression+DOWN+name+DOWN+'\x06'+style+'\r');s.wait('Representation: '+style)
            s.send(DOWN+'\r');s.wait(name+' | '+style);s.send(ESC)
        s.send('L'+HOME+' '+ESC);s.send('S\x0emolecules\r');s.wait('Saved proteinview-views/molecules.pvstate.json.gz');s.send(ESC)
        path=Path(s.temporary.name)/'proteinview-views/molecules.pvstate.json.gz';state=json.loads(gzip.decompress(path.read_bytes()));assert [l['style'] for l in state['layers']]==['GlycanSymbols','LipidCartoon']
        output=Path(s.temporary.name)/'molecules.png'
        s.send('H\x15'+str(output)+'\r')
        deadline=time.monotonic()+30
        while not output.exists() and time.monotonic()<deadline:s.pump(.1)
        assert output.is_file(), 'Molecular layer PNG was not published'
        s.send(ESC)
        from PIL import Image
        image=Image.open(output).convert('RGBA');assert image.width>=640 and image.height>=360
        import numpy as np
        pixels=np.asarray(image);assert np.any(pixels[:,:,:3]!=pixels[0,0,:3],axis=2).sum()>100
        if os.environ.get('PV_UI_ARTIFACTS'):
            import shutil
            artifacts=Path(os.environ['PV_UI_ARTIFACTS']);artifacts.mkdir(parents=True,exist_ok=True);shutil.copy2(output,artifacts/'sugar-lipid-representations.png')
        s.send('L\x06Glycans\r\r'+DOWN*2+'\x06Sugars: Filled rings\r'+DOWN+'\r');s.wait('Glycans | Sugars: Filled rings');s.send(ESC)
        s.send('S\x0f'+str(path)+'\r');s.wait('restored');s.send(ESC);s.send('L');s.wait('Glycans | Sugars: SNFG symbols');s.wait('Membrane | Lipids: Heads and tails')
        checks.append('Sugars/Lipids discovery; both specialised layers through real menus; base hiding; saved-view/PNG export and restoration')
    finally:s.close()
    print(json.dumps(dict(status='passed',checks=checks)))
if __name__=='__main__':main()
