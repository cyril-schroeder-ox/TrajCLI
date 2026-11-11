#!/usr/bin/env python3
"""Interleaved complete-paint potential re-entry timing in isolated PTYs.

Run beside trajectories inside a CPU allocation. Local font switching, SSH
setup and queueing are excluded. Molecular screen cells must stay identical.
"""
import argparse, codecs, fcntl, hashlib, json, os, pty, select, statistics, struct, subprocess, sys, tempfile, termios, time
from pathlib import Path
import pyte

def measure(binary, topology, trajectory, select_atoms, folder, repeats):
    master,slave=pty.openpty();fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack('HHHH',36,120,0,0))
    screen=pyte.Screen(120,36);stream=pyte.Stream(screen);decoder=codecs.getincrementaldecoder('utf8')()
    env=dict(os.environ,TERM='xterm-256color',TRAJCLI_NO_TUTORIAL='1',XDG_CONFIG_HOME=str(folder/'config'),XDG_STATE_HOME=str(folder/'state'),XDG_CACHE_HOME=str(folder/'cache'),OPENBLAS_NUM_THREADS='1',OMP_NUM_THREADS='1')
    env.pop('NO_COLOR',None)
    cmd=[str(binary),str(topology),'--python',sys.executable,'--threads','2','--color','electrostatic','--materials',str(folder/'materials.json'),'--export-dir',str(folder)]
    if trajectory:cmd+=['--trajectory',str(trajectory),'--no-water-cache']
    if select_atoms:cmd+=['--select',select_atoms]
    started=time.perf_counter();process=subprocess.Popen(cmd,stdin=slave,stdout=slave,stderr=slave,start_new_session=True,env=env,cwd=folder);os.close(slave)
    def pump(seconds=.01):
        end=time.perf_counter()+seconds
        while time.perf_counter()<end:
            if select.select([master],[],[],.005)[0]:
                try:data=os.read(master,1<<20)
                except OSError:return
                if not data:return
                stream.feed(decoder.decode(data))
    def wait(text):
        end=time.perf_counter()+180
        while time.perf_counter()<end:
            pump()
            if text in '\n'.join(screen.display):return
            if process.poll() is not None:break
        raise AssertionError(text+'\n'+'\n'.join(screen.display))
    def molecular():
        # Exclude changing title/header/status/footer and colour-menu text.
        cells=[[(c.data,c.fg,c.bg,c.bold,c.italics,c.underscore)
                for x in range(screen.columns) for c in [screen.buffer[y][x]]]
               for y in range(2,screen.lines-2)]
        return hashlib.sha256(json.dumps(cells,separators=(',',':')).encode()).hexdigest()
    try:
        wait('quit');wait('Potential (');first=time.perf_counter()-started;pump(.1);expected=molecular();samples=[]
        for _ in range(repeats):
            os.write(master,b'c');wait('Nucleotide');pump(.02)
            start=time.perf_counter();os.write(master,b'ccccccccD');wait('Viewer settings');elapsed=time.perf_counter()-start
            os.write(master,b'\x1b');
            end=time.perf_counter()+10
            while 'Viewer settings' in '\n'.join(screen.display) and time.perf_counter()<end:pump()
            pump(.1);assert 'Potential (' in '\n'.join(screen.display),'Unexpected colouring cycle length'
            assert molecular()==expected,'Molecular cells changed on identical-frame potential re-entry'
            samples.append(elapsed)
        os.write(master,b'\x18');process.wait(timeout=5)
        return dict(first_paint_s=first,reentry_s=samples,identical_molecular_cells=True)
    finally:
        if process.poll() is None:process.kill();process.wait()
        os.close(master)

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--baseline',required=True,type=Path);p.add_argument('--binary',required=True,type=Path);p.add_argument('--topology',required=True,type=Path);p.add_argument('--trajectory',type=Path);p.add_argument('--select');p.add_argument('--rounds',type=int,default=3);p.add_argument('--repeats',type=int,default=3);p.add_argument('--output',required=True,type=Path);a=p.parse_args()
    binaries={'baseline':a.baseline.resolve(),'current':a.binary.resolve()};samples={k:[] for k in binaries}
    with tempfile.TemporaryDirectory(prefix='trajcli-colour-benchmark-') as temp:
        for round in range(a.rounds):
            for kind in (('baseline','current') if round%2==0 else ('current','baseline')):
                folder=Path(temp)/f'{round}-{kind}';folder.mkdir()
                samples[kind].append(measure(binaries[kind],a.topology.resolve(),a.trajectory.resolve() if a.trajectory else None,a.select,folder,a.repeats))
    result=dict(scope='Actual release executables; complete potential re-entry paint plus settings acknowledgement; unchanged default representation and quality. Isolated PTYs exclude local font/Automation, SSH and scheduling.',binaries={k:dict(path=str(v),sha256=hashlib.sha256(v.read_bytes()).hexdigest()) for k,v in binaries.items()},topology=str(a.topology),samples=samples,median_reentry_s={k:statistics.median(v for r in rows for v in r['reentry_s']) for k,rows in samples.items()},all_molecular_cells_equal=all(r['identical_molecular_cells'] for rows in samples.values() for r in rows))
    a.output.parent.mkdir(parents=True,exist_ok=True);a.output.write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(result['median_reentry_s']))
if __name__=='__main__':main()
