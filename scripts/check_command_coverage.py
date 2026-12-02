#!/usr/bin/env python3
"""Exercise settings, transactional inputs, exports, completion and shared undo in a PTY."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import importlib.util
import json
import math
import os
from pathlib import Path
import shlex
import shutil
import sys
import time

ROOT=Path(__file__).resolve().parents[1]
sys.path[:0]=[str(ROOT/'python'),str(ROOT/'scripts')]
from trajcli import Viewer,CommandError
from check_tui import Session

def main():
    ap=argparse.ArgumentParser(description=__doc__);ap.add_argument('--binary',type=Path,required=True);args=ap.parse_args()
    spec=importlib.util.spec_from_file_location('fixture',ROOT/'tests/trajectory/test_reader.py');fixture=importlib.util.module_from_spec(spec);spec.loader.exec_module(fixture);fixture.ReaderTests.setUpClass()
    work=fixture.ReaderTests.root;os.chmod(work,0o700);session=None
    checks=[]
    try:
        session=Session(args.binary.resolve(),fixture.ReaderTests.top,fixture.ReaderTests.xtc,['--no-tutorial','--no-water-cache','--control-socket',str(work/'s')]);view=Viewer(work/'s',timeout=60)
        with ThreadPoolExecutor(2) as pool:
            def call(line):
                f=pool.submit(view.command,line);deadline=time.monotonic()+65
                while not f.done() and time.monotonic()<deadline:
                    session.pump(.02)
                    assert session.child.poll() is None,'Viewer exited\n'+'\n'.join(session.screen.display)
                assert f.done(),'Hung: '+line+'\n'+'\n'.join(session.screen.display)
                try:result=f.result()
                except CommandError:raise
                except Exception:
                    session.pump(.3);print('FAILED',line,'process',session.child.poll(),'\n'+'\n'.join(session.screen.display),flush=True);raise
                print(line[:130],flush=True);return result
            def bad(line):
                try:call(line)
                except CommandError:return
                raise AssertionError('Invalid operation accepted: '+line)
            initial=call('state');assert initial['atoms']==4
            call("background '#234567'");assert call('state')['appearance']['background']==[35,69,103]
            call('undo');assert call('state')['appearance']['background'] is None
            call('redo');assert call('state')['appearance']['background']==[35,69,103]
            call("entity chain A '#F0E442'");assert call('state')['appearance']['entities']['chains']['A']==[240,228,66]
            call('colormap viridis');assert call('state')['colors']['colormap']=='viridis';call('colormap native')
            for key,value in [('quality','high'),('brightness','1.5'),('nucleotide-style','ladder'),('axes','on'),('axes-position','top-left'),('bond-scale','.7'),('surface-opacity','.4'),('reverse','on'),('loop','off'),('stride','2'),('rotation-frame','molecule')]:
                call(f'set {key} {value}');assert call('get '+key) is not None
            before=call('get brightness');bad('set brightness 100');assert call('get brightness')==before
            bad('set unknown 2');bad('set camera.zoom 0');bad('set images.counts "[26,26,26]"')
            runtime=call('state')['runtime'];call('settings mouse off');assert not call('state')['runtime']['mouse'];call('undo');assert call('state')['runtime']['mouse']==runtime['mouse']
            call('settings wildcards off');assert not call('state')['runtime']['wildcards'];call('undo');assert call('state')['runtime']['wildcards']==runtime['wildcards']
            call('keys bind zoom_in F6');assert call('keys list')['zoom_in']=='F6';call('undo');assert call('keys list')['zoom_in']==runtime['bindings']['zoom_in']
            call('backup auto on');assert call('state')['runtime']['backup']['enabled'];call('undo');assert call('state')['runtime']['backup']==runtime['backup']
            checks.append('scalar settings, colours, validation and undo/redo')
            # A keyboard change and a mouse drag enter the same history as commands.
            projection=call('state')['camera']['projection'];session.send('o');assert call('state')['camera']['projection']!=projection;session.send('\x1a');assert call('state')['camera']['projection']==projection;session.send('\x19');assert call('state')['camera']['projection']!=projection
            count=call('history')['undo'];camera=call('state')['camera'];session.send('\x1b[<0;50;20M\x1b[<32;53;22M\x1b[<32;58;25M\x1b[<0;58;25m');assert call('history')['undo']==count+1;call('undo');restored=call('state')['camera'];assert all(math.isclose(restored[k],camera[k],abs_tol=1e-8) for k in ['rot_x','rot_y','rot_z'])
            checks.append('keyboard undo/redo and one history entry per mouse drag')
            call("group-live partner 'segid B'");count=call('state')['atoms'];assert count==8
            call("group-edit partner renamed fixed 'segid B'");assert any(g['label']=='Custom: renamed' for g in call('state')['groups']);call('undo');assert any(g['label']=='Custom: partner' for g in call('state')['groups']);call('redo')
            call("layer add site spheres 'segid B'");call('layer set site opacity .4');call('layer set site radius 1.2');call('layer set site add-style sticks');assert len(call('state')['layers'][0]['additional_representations'])==1
            call('layer set site scheme hydrophobicity 1');call('layer copy site duplicate');assert len(call('state')['layers'])==2;call('undo');assert len(call('state')['layers'])==1
            call('material create custom');call('material set custom glow .4');call('material assign renamed custom');assert any(l['material_only'] for l in call('state')['layers']);call('material assign renamed inherit');assert not any(l['material_only'] for l in call('state')['layers'])
            before=call('state');call('hide renamed');hidden=call('state');assert hidden['atoms']==4 and hidden['loaded_atoms']==8 and hidden['hidden_atoms']==4
            assert [(g['label'],g['count'],g['selected']) for g in hidden['groups']]==[(g['label'],g['count'],g['selected']) for g in before['groups']]
            call('undo');assert call('state')['atoms']==8;call('redo');assert call('state')['atoms']==4
            hidden_view=work/'hidden.pvstate.json.gz';call('save '+shlex.quote(str(hidden_view)));call('show all');assert call('state')['atoms']==8
            call('load '+shlex.quote(str(hidden_view)));assert call('state')['atoms']==4
            call('frame 8');assert call('state')['atoms']==4;call('show renamed');assert call('state')['atoms']==8
            call('hide all');assert call('state')['atoms']==0;call('show all');assert call('state')['atoms']==8
            bad('hide invalid_nonexistent_selector');assert call('state')['atoms']==8;call('frame 0')
            checks.append('group visibility preserves loaded membership across frames, layers, saved views and undo/redo')
            checks.append('group editing, multiple representations, independent materials and exact membership undo')
            config=call('state')['reader'];call("configure '{\"pbc\":\"whole\",\"fit\":\"segid A\"}'");assert call('state')['reader']['pbc']=='whole';call('undo');assert call('state')['reader']==config;call('redo');call('align off');call('water-cache off');assert not call('state')['playback']['aligned'];call('undo');assert not call('state')['playback']['aligned'];call('undo');assert call('state')['playback']['aligned']
            call('frame 7');call('undo');assert call('state')['frame']==0;call('redo');assert call('state')['frame']==7
            before=call('state');bad("configure '{\"pbc\":\"broken\"}'");assert call('state')['reader']==before['reader'];bad("configure '{\"fit\":\"name NO_SUCH_ATOMS\"}'");assert call('state')['atoms']==before['atoms']
            checks.append('reader reconfiguration, fit toggles, frame seeking and failure preservation')
            call('entity chain A default');prior=call('state')['color'];call('property sasa 240 1.4');state=call('state');assert state['color']=='Relative accessibility' and state['colors']['computed'][0]['details']['frame']==7
            call('undo');assert call('state')['color']==prior;call('redo');assert call('state')['color']=='Relative accessibility'
            call("property rmsf 0 15 1 'segid A'");state=call('state');assert state['color']=='RMSF' and len(state['colors']['computed'])==2
            call('color bfactor');call('color sasa');assert len(call('state')['colors']['computed'])==2
            checks.append('computed accessibility and fitted RMSF retain context through colour changes and undo')
            saved=work/'exact view.pvstate.json.gz';call('save '+shlex.quote(str(saved)))
            png=work/'smooth.png';terminal=work/'terminal.png';call('export '+shlex.quote(str(png))+' 320 240 --transparent --quality low');call('export '+shlex.quote(str(terminal))+' 320 240 --style viewport');assert png.is_file() and terminal.is_file();bad('export '+shlex.quote(str(png)))
            coords=work/'selected.pdb';call('coordinates '+shlex.quote(str(coords))+' displayed');assert coords.is_file()
            call('record start viewport');session.pump(.5);call('record stop');clip=work/'live.gif';call('record save '+shlex.quote(str(clip)));assert clip.is_file()
            turn=work/'turn.gif';call('movie '+shlex.quote(str(turn))+' y 4 10 pixels');assert turn.is_file()
            checks.append('transparent and terminal PNG, coordinates, live recording and turntable export')
            call('backup now');assert (work/'state'/'trajcli'/'latest-session.pvstate.json.gz').exists()
            extra=work/'extra.xtc';shutil.copy2(fixture.ReaderTests.xtc,extra);call('append '+shlex.quote(str(extra)));assert call('state')['frames']==initial['frames']*2
            call('reopen '+shlex.quote(str(saved)));assert call('state')['frames']==initial['frames'] and call('state')['frame']==7
            top=ROOT/'examples/1UBQ.pdb';call('open '+shlex.quote(str(top)));assert call('state')['frame'] is None
            bad('open /definitely/not/a/structure');assert call('state')['frame'] is None
            checks.append('backup, append, in-place saved-source reopening and transactional replacement')
            session.send('/pro');session.wait('> projection');session.send('\t');session.send('p');session.wait('perspective');session.send('\t\r');session.wait('OK');assert call('state')['camera']['projection']=='Perspective'
            session.send('projection \t');session.wait('orthographic');session.send('\t');session.wait('perspective');session.send('\x1b[Z');session.wait('orthographic');session.send('\x15set axes-position top-l\t\r');session.wait('OK');assert call('get axes-position')=='TopLeft'
            session.send('\x1b');checks.append('argument completion, ghost suffix, forward and reverse cycling')
        print(json.dumps({'status':'passed','checks':checks}))
    finally:
        if session:session.close()
        fixture.ReaderTests.tearDownClass()
if __name__=='__main__':main()
