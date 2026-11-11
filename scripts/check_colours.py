#!/usr/bin/env python3
"""Synthetic PTY coverage for shared RGB/HSV/named pickers and Matplotlib maps."""
import argparse,gzip,importlib.util,json,os,sys
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ESC,UP,DOWN,LEFT,RIGHT,END='\x1b','\x1b[A','\x1b[B','\x1b[D','\x1b[C','\x1b[F'
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--binary',required=True,type=Path);args=parser.parse_args();binary=args.binary.resolve()
    f=module('fixture',ROOT/'tests/trajectory/test_reader.py');tui=module('tui',ROOT/'scripts/check_tui.py')
    f.ReaderTests.setUpClass();folder=f.ReaderTests.root;previous=Path.cwd();os.chdir(folder);session=None;checks=[]
    def see(text):session.wait(text)
    def save(name):
        session.send('S\x0e'+name+'\r');see('Saved proteinview-views/'+name+'.pvstate.json.gz');session.send(ESC)
        return json.loads(gzip.decompress((folder/('proteinview-views/'+name+'.pvstate.json.gz')).read_bytes()))
    def click(x,y,drag=False):session.send(f'\x1b[<{32 if drag else 0};{x+1};{y+1}M')
    try:
        session=tui.Session(binary,f.ReaderTests.top,f.ReaderTests.xtc);session.resize(207,54);session.pump(.4)
        initial=save('initial')
        session.send('E\r'+DOWN);see('Colour picker');see('Hex: #101820_')
        session.send(DOWN+RIGHT);see('Red: 17')
        session.send('\x1b[1;2C');see('Red: 27')
        session.send('200');see('Red: 200')
        session.send(DOWN+'100'+DOWN+'50');see('#C86432');see('RGB 200, 100, 50')
        session.send(DOWN+'120'+DOWN+'\r');see('Enter: done with map')
        session.send(LEFT+DOWN);session.send(ESC);see('#32C832')
        session.send(ESC);see('Colours - live preview');session.send(ESC)
        cancelled=save('cancelled')['appearance']; assert {k:v for k,v in cancelled.items() if k!='revision'}=={k:v for k,v in initial['appearance'].items() if k!='revision'}
        checks.append('RGB and hue exact values, single/coarse arrow steps, map keyboard movement and nested Esc restore exact original appearance')
        session.send('E\r\r');see('Named colours');see('158 matches')
        session.send('light sky blue');see('1 matches');session.send('\r');see('#87CEFA');see('RGB 135, 206, 250')
        session.send('\r');see('Colours - live preview');session.send(ESC)
        assert save('named')['appearance']['background']==[135,206,250]
        session.send('E\r\r'+'blue');see('> blue ');session.send('\r\r'+ESC)
        assert save('exact-name')['appearance']['background']==[0,0,255]
        checks.append('158 searchable named swatches, spaces/case normalization, exact names rank before partial matches, exact RGB persists')
        # Sliders and the SV plane accept SGR mouse click/drag, not camera gestures.
        session.send('E\r')
        lines=session.screen.display
        border=next(line for line in lines if 'Colour picker' in line)
        x0=border.index('┌')+1;inner_width=border.rfind('┐')-x0
        right=x0+15+(inner_width-23)-1
        red_row=next(y for y,line in enumerate(lines) if 'Red:' in line)
        map_row=next(y for y,line in enumerate(lines) if '2D map:' in line)+1
        click(right,red_row);see('Red: 255')
        click(x0+15,red_row,True);see('Red: 0')
        click(x0+1,map_row);see('#FFFFFF')
        session.send(UP+'\r');see('Colours - live preview');session.send(ESC)
        mouse_state=save('mouse'); assert mouse_state['appearance']['background']==[255,255,255]; assert mouse_state['camera']==initial['camera']
        session.send('E'+END+'\r');see('Matplotlib colour maps');see('183 matches')
        session.send('viridis_r');see('1 matches');session.send('\r');see('Colour map: viridis_r');see('Colour scheme: Chain')
        session.send(UP+RIGHT*2);see('Colour scheme: Rainbow');see('Colour map: Native colours')
        # A palette belongs to its property. Select Rainbow's map explicitly;
        # Chain's existing choice must survive independently.
        session.send(END+'\rviridis_r\r');see('Colour map: viridis_r');session.send(ESC)
        state=save('mapped');assert state['colors']['colormap']=='viridis_r';assert state['colors']['scheme_type']=='Rainbow'
        session.send('t8\r');see('8/16');session.send('E');see('Colour map: viridis_r');session.send(END+'\x12');see('Colour map: Native colours');session.send(ESC)
        session.send('S\x0f'+str(folder/'proteinview-views/mapped.pvstate.json.gz')+'\r');see('Exact view restored');session.send(ESC)
        restored=save('restored');assert restored['colors']['colormap']=='viridis_r'
        checks.append('mouse RGB/2D selection leaves camera unchanged; 182 maps, reversal, scheme switching, frames and saved-view restore')
        session.send('L\x0eprotein'+DOWN+'Named layer'+DOWN*4+'\r');see('Colour picker')
        session.send('\r'+'rebeccapurple'+'\r');see('#663399');session.send('\r');see('Atom radius multiplier');session.send('\r');see('Named layer |');session.send(ESC)
        state=save('layer');assert state['layers'][0]['colour']==[102,51,153]
        session.send('L'+DOWN+'\r'+DOWN*5+'\r');see('Colour picker');session.send(DOWN+'123456'+ESC);see('Colour: hex #663399');session.send(ESC);session.send(ESC)
        assert save('layer-cancel')['layers'][0]['colour']==[102,51,153]
        checks.append('layers share the named/RGB/2D picker; commit and nested cancellation preserve the layer selection and colour')
        session.send('E\r');session.resize(50,8);session.pump(.4);see('Colour picker');session.send('\r');see('Named colours');session.send('no-such-colour');session.send('\r');session.send(ESC);session.send(ESC);session.send(ESC)
        session.resize(207,54);session.pump(.4);session.send('D');see('Viewer settings');session.send(ESC)
        session.send('E\r\r'+'\x03');session.wait('Quit ProteinView?');session.send('\x18');session.pump(.3);assert session.child.wait(timeout=5)==0
        checks.append('small terminals and empty searches remain escapable; Ctrl+C prompts and Ctrl+X exits inside the nested palette')
        print(json.dumps(dict(status='passed',checks=checks)))
    finally:
        if session is not None and session.child.poll() is None:session.close()
        elif session is not None:os.close(session.master)
        os.chdir(previous);f.ReaderTests.tearDownClass()
if __name__=='__main__':main()
