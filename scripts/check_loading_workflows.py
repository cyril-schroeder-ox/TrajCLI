#!/usr/bin/env python3
"""PTY regression: empty/static launch, sampled loading and transactional replacement."""
import argparse,gzip,importlib.util,json,os,shutil,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ESC,DOWN,UP,HOME='\x1b','\x1b[B','\x1b[A','\x1b[H'
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    p=argparse.ArgumentParser();p.add_argument('--binary',required=True,type=Path);args=p.parse_args();binary=args.binary.resolve()
    gallery=module('gallery',ROOT/'scripts/build_showcase.py');fixtures=module('fixtures',ROOT/'tests/trajectory/test_reader.py').ReaderTests
    fixtures.setUpClass();session=None;checks=[]
    def open_menu(top,traj='',step=1,append=False):
        session.send('\x0f');session.wait('Open molecule / append trajectories')
        if append:session.send('\x1b[C')
        session.send(DOWN+'\x15'+str(top)+DOWN+'\x15'+str(traj)+DOWN+'\x15'+str(step)+'\r')
        session.wait('Review files — loading order');session.wait('Load every '+str(step)+' source frame')
    def saved(name):
        session.send('S\x0e'+name+'\r');session.wait('Saved proteinview-views/'+name+'.pvstate.json.gz');session.send(ESC)
        return json.loads(gzip.decompress((Path(session.temporary.name)/'proteinview-views'/(name+'.pvstate.json.gz')).read_bytes()))
    try:
        session=gallery.TerminalCapture(binary,None,'braille',python=os.sys.executable,columns=207,rows=54)
        session.wait('Ctrl+O: open topology');session.send('S\x0eempty\r');session.wait('Missing topology');session.send(ESC);session.send(ESC)
        open_menu(fixtures.top,fixtures.xtc,3);session.send('\r');session.wait('1/6');session.send('t6\r');session.wait('6/6');session.wait('test.xtc:16')
        state=saved('sampled');assert state['playback']['frame']==5;assert state['reader']['config']['trajectory_steps']==[3]
        assert state['reader']['frame']==5
        checks.append('empty launch, sampled in-app load, 1-based seek and raw source frame labels')
        # Append a different sampling interval, keeping the old six frames intact.
        second=fixtures.root/'menu-second.xtc';shutil.copyfile(fixtures.xtc,second)
        open_menu(fixtures.top,second,5,append=True);session.send('\r');session.wait('Trajectories loaded');session.send(ESC);session.wait('6/10')
        session.send('t10\r');session.wait('menu-second.xtc:16')
        session.send('L'+HOME+' ');session.send(ESC)
        appended=saved('appended');assert not appended['render_options']['base_visible'];assert appended['reader']['config']['trajectory_steps']==[3,5]
        checks.append('append uses its own sampling interval without changing previously loaded frames')
        # Cancelling replacement keeps all existing session settings.
        top=ROOT/'examples/1BNA.pdb'
        open_menu(top);session.send('\r');session.wait('Save the current complete session');session.send(DOWN*2+'\r');session.wait('Review files');session.send(ESC);session.send(ESC)
        after=saved('cancelled');assert after['source']==appended['source'];assert after['reader']==appended['reader']
        # Save and replace. The rolling backup must be complete before a new session is committed.
        open_menu(top);session.send('\r');session.wait('Save the current complete session');session.send('\r');session.wait('DNA/RNA: Tube/Slab')
        backup=Path(session.temporary.name)/'state/proteinview/latest-session.pvstate.json.gz'
        backup_state=json.loads(gzip.decompress(backup.read_bytes()));assert backup_state['reader']==appended['reader'];assert backup_state['camera']==appended['camera']
        fresh=saved('replacement');assert fresh['reader'] is None;assert fresh['layers']==[];assert fresh['render_options']['base_visible'];assert (Path(session.temporary.name)/'proteinview-views'/fresh['source']['topology']).resolve()==top.resolve()
        checks.append('Cancel preserves exact session; Save writes complete rolling backup before topology-only replacement with fresh selections')
        # Invalid inputs fail transactionally after discard approval.
        bad=fixtures.root/'invalid.pdb';bad.write_text('not a structure\n')
        open_menu(bad);session.send('\r');session.wait('Save the current complete session');session.send(DOWN+'\r');session.wait('Load failed');session.send(ESC)
        retained=saved('failed');assert retained['source']==fresh['source'];assert retained['camera']==fresh['camera']
        checks.append('invalid replacement leaves the current molecule and camera usable')
        session.close();session=None
        # CLI sampling selects six frames, rather than merely changing playback stride.
        result=subprocess.run([str(binary),fixtures.top,'--trajectory',fixtures.xtc,'--load-stride','3','--frame','5','--trajectory-info','--python',os.sys.executable],capture_output=True,text=True,check=True)
        value=json.loads(result.stdout);assert value['frames']==6;assert value['frame']==5;assert value['time_ps']==1500
        checks.append('CLI --load-stride changes available frame count and preserves source time')
        print(json.dumps({'status':'passed','checks':checks}))
    finally:
        if session:session.close()
        fixtures.tearDownClass()
if __name__=='__main__':main()
