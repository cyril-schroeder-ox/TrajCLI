#!/usr/bin/env python3
"""Real PTY checks for nested help, shared fuzzy finders and reviewed appends."""
import argparse,gzip,importlib.util,json,os,shutil,sys,subprocess,pty,select,time
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
ESC,UP,DOWN,LEFT,RIGHT='\x1b','\x1b[A','\x1b[B','\x1b[D','\x1b[C'
def module(name,path):
    spec=importlib.util.spec_from_file_location(name,path);m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--binary',type=Path,required=True);binary=parser.parse_args().binary.resolve()
    f=module('fixture',ROOT/'tests/trajectory/test_reader.py');tui=module('tui',ROOT/'scripts/check_tui.py')
    f.ReaderTests.setUpClass();folder=f.ReaderTests.root;previous=Path.cwd();os.chdir(folder);session=None;checks=[]
    second=folder/'replicate-2.xtc';shutil.copyfile(f.ReaderTests.xtc,second)
    def see(text):session.wait(text)
    def screen():return '\n'.join(session.screen.display)
    def save(name):
        session.send('S\x0e'+name+'\r');see('Saved trajcli-views/'+name+'.pvstate.json.gz');session.send(ESC)
        return json.loads(gzip.decompress((folder/('trajcli-views/'+name+'.pvstate.json.gz')).read_bytes()))
    try:
        session=tui.Session(binary,f.ReaderTests.top,f.ReaderTests.xtc);session.resize(207,54);session.pump(.4)
        session.send('\x07');see('TrajCLI guide - topics')
        assert screen().index('Camera framing')<screen().index('Download AlphaFold')
        assert 'trajcli --fetch P69905' not in screen()
        session.send('\r');see('Topics > Camera framing');see('Rotate left')
        session.send(ESC);see('Enter/Right: details')
        session.send('\x06alphafold');see('matches');see('AlphaFold');session.send('\r');see('Topics >');see('AlphaFold')
        session.send(ESC);session.send(ESC)
        checks.append('compact orientation-first topic overview, nested details, global fuzzy help and reliable Esc back navigation')
        session.send('E\r');see('> Named colours')
        lines=session.screen.display;assert next(i for i,l in enumerate(lines) if 'Named colours /' in l)<next(i for i,l in enumerate(lines) if 'Hex:' in l)
        session.send('\r'+'lght sky bl');see('lightskyblue');session.send('\r');see('#87CEFA');session.send(ESC);session.send(ESC)
        session.send('E\x06chn a');see('Find colour targets');session.send('\r');see('> Chain A');session.send(ESC)
        session.send('G\x06chn a');see('Find groups');session.send('\r');see('Chain A');session.send(ESC)
        session.send('L\x0eprotein'+DOWN+'Trace'+DOWN+'\x06tub');see('Find representations');session.send('\r');see('Representation: Tube')
        session.send(DOWN+'\x06neon');see('Find materials');session.send('\r');see('Material preset: Neon');session.send('\r');see('Trace | Tube')
        session.send('\x06trc');see('Find layers');session.send('\r');see('Trace | Tube');session.send(ESC)
        session.send('M\x06Protein defaults\r\r\x06neon');see('Find material controls');session.send('\r');see('Preset: Neon');session.send(ESC);see('Materials by group');session.send(ESC)
        session.send('D\x06bckp intrvl');see('Find settings');session.send('\r');see('> Backup interval');session.send(ESC)
        session.send('H\x06trnsprnt');see('Find PNG options');session.send('\r');see('> Transparent');session.send(ESC)
        session.send('V\x06frms pr trn');see('Find recording options');session.send('\r');see('> Frames per turn');session.send(ESC)
        checks.append('named colours precede hex; fuzzy colours, targets, groups, layers, representation/material choices, material controls, settings and export options')
        before=save('before-append')
        session.send('\x0f');see('Open molecule / append trajectories')
        session.send(RIGHT+DOWN+'\x15ignored-topology.pdb');see(str(folder/'test.pdb'))
        session.send(DOWN+str(folder/'replicate-?.xtc')+'\r');see('Review files');see('replicate-2.xtc')
        assert '1/16' in screen() and '1/32' not in screen()
        session.send(ESC);see('Trajectory / pattern');session.send('\r');see('Review files')
        session.send('\r');see('Trajectories loaded');session.send(ESC);see('1/32')
        session.send('t17\r');see('17/32');see('replicate-2.xtc:1')
        after=save('after-append');assert after['camera']==before['camera'];assert len(after['source']['additional_trajectories'])==1
        assert after['layers']==before['layers'] and after['reader']['custom_groups']==before['reader']['custom_groups']
        session.send('S\x06aftr-appnd');see('Find saved views');session.send('\r');see('after-append.pvstate.json.gz');session.send(ESC)
        session.send('t1\r');see('1/32');session.send('S\x1b[H\x0f'+str(folder/'trajcli-views/after-append.pvstate.json.gz')+'\r');see('Exact view restored');session.send(ESC);see('17/32');see('replicate-2.xtc:1')
        checks.append('resolved input review precedes append; cancellation keeps 16 frames; confirmation appends 16 frames; source/local-frame header, camera/layers and complete ordered sources survive saved-view restore')
        session.send('\x0f'+RIGHT+DOWN*2+'no-such*.xtc\r');see('No trajectory files match');session.send(ESC);see('17/32')
        # Invalid replacement must leave the existing 32-frame view intact.
        import MDAnalysis as mda
        bad=folder/'bad-count.xtc';u=mda.Universe.empty(13,trajectory=True)
        with mda.Writer(str(bad),13) as writer:writer.write(u.atoms)
        session.send('\x0f'+DOWN*2+str(bad)+'\r');see('Review files');session.send('\r');see('Save the current complete session');session.send(DOWN+'\r');see('Load failed:');session.send(ESC);see('17/32')
        # Cancel from the save prompt, before a candidate can start loading.
        session.send('\x0f'+DOWN*2+str(second)+'\r');see('Review files')
        session.send('\r');see('Save the current complete session');session.send(DOWN*2+'\r');session.send(ESC);session.send(ESC);session.pump(.6);see('17/32')
        assert 'Open molecule / append trajectories' not in screen()
        # Successful replacement clears system-specific layers/groups, resets frames.
        session.send('\x0f'+DOWN*2+str(second)+'\r');see('Review files');session.send('\r');see('Save the current complete session');session.send(DOWN+'\r');see('1/16');see('replicate-2.xtc:1')
        replacement=save('replacement');assert not replacement['layers']
        assert not replacement['source']['additional_trajectories']
        assert Path(replacement['source']['trajectory']).name==second.name
        # Native static replacement, then append to that topology in the same process.
        session.send('\x0f'+DOWN+"\x15"+str(ROOT/'examples/1UBQ.pdb')+'\r');see('Review files');session.send('\r');see('Save the current complete session');session.send(DOWN+'\r');see('76 res')
        native=save('native-replacement');assert Path(native['source']['topology']).name=='1UBQ.pdb'
        session.send('\x0f'+ESC);see('76 res')
        checks.append('failed replacement preserves the current system; successful trajectory/native replacements reset source, frames and layers without restarting the viewer')
        session.send('\x0f'+'\x03');see('Quit TrajCLI?');session.send(ESC);session.send('\x18');session.pump(.2);assert session.child.wait(timeout=5)==0
        checks.append('unmatched patterns keep the current system usable; Esc returns from inputs; Ctrl+C prompts and Ctrl+X exits')
        # Metadata-only review runs before the reader is started. Rejected/non-TTY
        # batches can therefore safely include an incompatible trajectory.
        command=[str(binary),f.ReaderTests.top,f.ReaderTests.xtc,str(bad),'--python',sys.executable,'--trajectory-info']
        result=subprocess.run(command,stdin=subprocess.DEVNULL,capture_output=True,text=True,timeout=20)
        assert result.returncode and 'non-interactive loading' in result.stderr, result.stderr
        assert 'bad-count.xtc' in result.stderr and 'Traceback' not in result.stderr
        master,slave=pty.openpty()
        child=subprocess.Popen(command,stdin=slave,stdout=slave,stderr=slave);os.close(slave);raw=b''
        try:
            deadline=time.monotonic()+10
            while b'[y/N]' not in raw and time.monotonic()<deadline:
                if select.select([master],[],[],.1)[0]:raw+=os.read(master,65536)
            assert b'[y/N]' in raw and raw.index(b'test.xtc')<raw.index(b'bad-count.xtc')
            os.write(master,b'n\n');assert child.wait(timeout=5)==0
        finally:
            if child.poll() is None:child.kill();child.wait()
            os.close(master)
        accepted=subprocess.run([str(binary),f.ReaderTests.top,f.ReaderTests.xtc,str(second),'--yes','--python',sys.executable,'--trajectory-info'],capture_output=True,text=True,timeout=30)
        assert accepted.returncode==0,accepted.stderr
        info=json.loads(accepted.stdout);assert info['frames']==32 and info['topology_atoms']==14
        checks.append('CLI batches print exact order and require confirmation before reader initialization; decline exits cleanly; explicit --yes loads all 32 frames')
        print(json.dumps(dict(status='passed',checks=checks)))
    finally:
        if session is not None and session.child.poll() is None:session.close()
        elif session is not None:os.close(session.master)
        os.chdir(previous);f.ReaderTests.tearDownClass()
if __name__=='__main__':main()
