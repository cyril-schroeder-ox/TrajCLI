"""Paired scene-state evaluation in private PTYs. Never controls desktop input."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import copy
import gzip
import hashlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import math
import os
from pathlib import Path
import shlex
import sys
import tempfile
import threading
import time
import urllib.request

ROOT=Path(__file__).resolve().parents[2]
sys.path[:0]=[str(ROOT/'scripts'),str(ROOT/'python')]
import MDAnalysis as mda
from check_natural_language import fixture
from check_tui import Session
from trajcli import Viewer,CommandError


def read_rows(path):
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def equal(left,right,path=''):
    if isinstance(left,(int,float)) and not isinstance(left,bool) and isinstance(right,(int,float)) and not isinstance(right,bool):
        return [] if math.isclose(left,right,rel_tol=1e-6,abs_tol=1e-6) else [(path,left,right)]
    if isinstance(left,dict) and isinstance(right,dict):
        if left.keys()!=right.keys():return [(path+'.keys',list(left),list(right))]
        return sum((equal(left[k],right[k],path+'.'+k) for k in left),[])
    if isinstance(left,list) and isinstance(right,list) and len(left)==len(right):
        return sum((equal(a,b,path+f'[{i}]') for i,(a,b) in enumerate(zip(left,right))),[])
    return [] if left==right else [(path,left,right)]


def clean(value):
    if isinstance(value,dict):return {k:clean(v) for k,v in value.items() if k not in ('revision','next_id')}
    if isinstance(value,list):return [clean(v) for v in value]
    return value


class Relay:
    """Capture model proposals/repair calls while using the real local Ollama."""
    def __init__(self,endpoint):
        self.records=[];self.requests=[];self.oracle=None;owner=self
        class Handler(BaseHTTPRequestHandler):
            def log_message(self,*args):pass
            def do_POST(self):
                raw=self.rfile.read(int(self.headers['Content-Length']));payload=json.loads(raw)
                if self.path=='/api/chat':owner.requests.append(copy.deepcopy(payload))
                started=time.monotonic()
                try:
                    if owner.oracle is not None:
                        value={} if self.path=='/api/show' else dict(done=True,message=dict(content=json.dumps(owner.oracle)))
                        body=json.dumps(value).encode()
                    else:
                        request=urllib.request.Request(endpoint.rstrip('/')+self.path,raw,{'Content-Type':'application/json'})
                        with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(request,timeout=130) as result:body=result.read()
                    if self.path=='/api/chat':owner.records.append(dict(model=payload['model'],seconds=time.monotonic()-started,response=json.loads(body)))
                    self.send_response(200);self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
                except Exception as error:
                    body=json.dumps({'error':str(error)}).encode();self.send_response(502);self.end_headers();self.wfile.write(body)
        self.server=ThreadingHTTPServer(('127.0.0.1',0),Handler)
        threading.Thread(target=self.server.serve_forever,daemon=True).start()
        self.url='http://127.0.0.1:'+str(self.server.server_port)
    def close(self):self.server.shutdown();self.server.server_close()


class Harness:
    def __init__(self,binary,directory,pair=('A','B')):
        self.root=directory;self.pool=ThreadPoolExecutor(1)
        top,xtc=fixture(directory)
        u=mda.Universe(top,xtc)
        if pair!=('A','B'):
            ids=list(u.atoms.chainIDs);segments=list(u.segments.segids)
            ids=[pair[0] if x=='A' else pair[1] if x=='B' else x for x in ids]
            segments=[pair[0] if x=='A' else pair[1] if x=='B' else x for x in segments]
            u.atoms.chainIDs=ids;u.segments.segids=segments
            top=str(directory/'renamed.pdb')
            with mda.Writer(top,bonds='all') as writer:writer.write(u.atoms)
        self.u=mda.Universe(top,xtc)
        self.top=top;self.xtc=xtc;self.alternate=directory/'alternate.pdb'
        self.alternate.write_bytes(Path(top).read_bytes())
        self.socket=directory/'viewer.sock'
        self.session=Session(binary,top,xtc,['--no-tutorial','--no-water-cache','--control-socket',str(self.socket)],selection='protein')
        self.view=Viewer(self.socket,timeout=165)
        self.command('ask confirm off');self.command('pause');self.command('frame 0');self.command('speed 3');self.command('box on')
        self.baseline=directory/'baseline.pvstate.json.gz'
        self.command('save '+shlex.quote(str(self.baseline)))
        self.sequence=0
    def call(self,function):
        future=self.pool.submit(function);deadline=time.monotonic()+175
        while not future.done() and time.monotonic()<deadline:
            self.session.pump(.025)
            if self.session.child.poll() is not None and not future.done():
                time.sleep(.02)
                assert future.done(),'Viewer exited'
        assert future.done(),'Viewer operation timed out'
        return future.result()
    def command(self,text):return self.call(lambda:self.view.command(text))
    def reset(self):
        self.command('open '+shlex.quote(str(self.alternate))+' '+shlex.quote(self.xtc))
        self.command('open '+shlex.quote(self.top)+' '+shlex.quote(self.xtc))
        self.command('load '+shlex.quote(str(self.baseline)))
        self.command('text on');self.command('box on')
    def prepare(self,row):
        self.reset()
        for command in row.get('initial_commands',[]):self.command(command)
    def signature(self):
        state=self.command('state');info=self.command('info');self.sequence+=1
        path=self.root/f'probe-{self.sequence}.pvstate.json.gz'
        self.command('save '+shlex.quote(str(path)))
        with gzip.open(path,'rt') as handle:saved=json.load(handle)
        path.unlink()
        self.session.pump(.08)
        result={k:clean(state[k]) for k in ['atoms','loaded_atoms','hidden_atoms','style','color','render','appearance','materials','camera','base','frame','playing','reader','playback','settings']}
        for key in ('ions_around','fit','group_a','group_b','image_reference'):
            if result['reader'] and isinstance(result['reader'].get(key),str):
                result['reader'][key]=list(map(int,self.u.select_atoms(result['reader'][key]).indices))
        result['original_indices']=info['original_indices_1based']
        result['box_visible']=saved['show_box']
        result['interface_text']=any('TrajCLI' in line for line in self.session.screen.display[:3])
        layers=[]
        for original in state['layers']:
            layer=clean(original);layer.pop('id',None);layer.pop('name',None)
            layer['expression']=list(map(int,self.u.select_atoms(layer['expression']).indices))
            layers.append(layer)
        result['layers']=sorted(layers,key=lambda v:json.dumps(v,sort_keys=True))
        return result
    def close(self):
        try:self.command('quit')
        except Exception:pass
        try:self.session.child.wait(timeout=8)
        except Exception:self.session.child.terminate();self.session.child.wait(timeout=8)
        os.close(self.session.master);self.pool.shutdown(wait=True)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--binary',type=Path,required=True);p.add_argument('--data',type=Path,required=True)
    p.add_argument('--model',default='qwen3:4b');p.add_argument('--output',type=Path,required=True)
    p.add_argument('--validate-gold',action='store_true');p.add_argument('--endpoint',default='http://127.0.0.1:11434')
    controls=p.add_mutually_exclusive_group();controls.add_argument('--oracle',action='store_true');controls.add_argument('--noop',action='store_true')
    controls.add_argument('--wrong',action='store_true',help='Deliberately incorrect rotation, for negative scoring controls')
    p.add_argument('--calibrate',action='store_true',help='Use one case per family for harness controls')
    p.add_argument('--resume',action='store_true',help='Preserve completed rows after an interrupted run')
    args=p.parse_args();args.output.parent.mkdir(parents=True,exist_ok=True)
    rows=read_rows(args.data);manifest_path=args.data.parent/'manifest.json'
    manifest=json.loads(manifest_path.read_text());split=args.data.stem
    assert hashlib.sha256(args.data.read_bytes()).hexdigest()==manifest['splits'][split]['sha256']
    if args.validate_gold or all('fixture_chains' in r for r in rows):
        rows.sort(key=lambda r:tuple(r.get('fixture_chains',r['scene']['chains'])))
    if args.calibrate:rows=list({r['family']:r for r in reversed(rows)}.values())[::-1]
    report=dict(model=args.model,data_sha256=manifest['splits'][split]['sha256'],binary_sha256=hashlib.sha256(args.binary.read_bytes()).hexdigest(),rows=[],mode='gold-validation' if args.validate_gold else 'held-out evaluation')
    if args.resume and args.output.exists():
        saved=json.loads(args.output.read_text())
        assert all(saved[key]==report[key] for key in ('model','data_sha256','binary_sha256','mode'))
        expected={row['id']:row for row in rows};done={row['id'] for row in saved['rows']}
        assert len(done)==len(saved['rows']) and done<=expected.keys()
        assert all(all(row[key]==expected[row['id']][key] for key in ('request','family')) for row in saved['rows'])
        report=saved;report.pop('summary',None)
        rows=[row for row in rows if row['id'] not in done]
        print(json.dumps(dict(resumed_rows=len(done),remaining_rows=len(rows))),flush=True)
    relay=None
    if not args.validate_gold:
        relay=Relay(args.endpoint);os.environ['TRAJCLI_OLLAMA_URL']=relay.url;os.environ['TRAJCLI_OLLAMA_MODEL']=args.model
    try:
        with tempfile.TemporaryDirectory(prefix='trajcli-sft-eval-') as temporary:
            directory=Path(temporary);harness=None;pair=None
            try:
                for row in rows:
                    desired_pair=tuple(row.get('fixture_chains',row['scene']['chains']))
                    if desired_pair!=pair:
                        if harness:harness.close()
                        pair=desired_pair;folder=directory/('-'.join(pair)+'-'+str(len(report['rows'])));folder.mkdir(mode=0o700)
                        harness=Harness(args.binary.resolve(),folder,pair)
                        if not (args.validate_gold or args.oracle or args.noop or args.wrong):
                            harness.call(lambda:harness.view.ask('pause playback'))
                    h=harness
                    if args.validate_gold and split in ('train','dev'):
                        item={k:row[k] for k in ['id','family','request']}
                        try:
                            h.command('pause')
                            h.command('load '+shlex.quote(str(h.baseline)))
                            h.command('text on')
                            for command in row.get('initial_commands',[])+row['gold']['commands']:h.command(command)
                            item['passed']=True
                        except Exception as error:item.update(passed=False,failure=str(error))
                        report['rows'].append(item)
                        args.output.write_text(json.dumps(report,indent=2)+'\n')
                        print(json.dumps({k:item.get(k) for k in ['id','family','passed','failure']}),flush=True)
                        continue
                    h.prepare(row);before=h.signature()
                    item={k:row[k] for k in ['id','family','request']};item['passed']=False
                    try:
                        if row['gold']['commands']:
                            for command in row['gold']['commands']:h.command(command)
                            target=h.signature()
                        else:target=before
                        if args.validate_gold:
                            item['passed']=True
                        else:
                            h.prepare(row);count=h.command('history')['undo'];index=len(relay.records);started=time.monotonic()
                            if args.oracle:relay.oracle=row['gold']
                            if args.noop:relay.oracle=dict(commands=['pause'],clarification='')
                            if args.wrong:relay.oracle=dict(commands=['rotate z 1'],clarification='')
                            try:item['result']=h.call(lambda:h.view.ask(row['request']))
                            except CommandError as error:item['error']=str(error)
                            item['elapsed_seconds']=time.monotonic()-started
                            traces=copy.deepcopy(relay.records[index:]);item['model_calls']=len(traces);item['repair_calls']=max(0,len(traces)-1)
                            if args.oracle and row.get('initial_commands'):
                                actual=json.loads(relay.requests[-1]['messages'][0]['content'].split('REFERENCE AND SCENE (data):\n')[1])['scene']
                                assert not equal(row['scene'],actual), 'Training context mismatch: '+str(equal(row['scene'],actual)[:4])
                            item['inference_seconds']=sum(t['seconds'] for t in traces)
                            item['proposals']=[t['response'].get('message',{}) for t in traces]
                            observed=h.signature();differences=equal(target,observed)
                            if not row['gold']['commands']:
                                plans=[]
                                for t in traces:
                                    try:plans.append(json.loads(t['response']['message']['content']))
                                    except (KeyError,ValueError):pass
                                assert plans and plans[-1].get('commands')==[] and plans[-1].get('clarification','').strip(),'Expected model clarification, not a guard-blocked command'
                            else:assert 'result' in item,item.get('error','No command result')
                            assert not differences,str(differences[:8])
                            history=h.command('history')['undo']-count
                            assert history in (0,1),f'History split into {history} actions'
                            if history:
                                h.command('undo');assert not equal(before,h.signature()),'Undo did not restore the scene'
                            item['passed']=True;item['history_delta']=history
                    except Exception as error:
                        item['failure']=str(error)
                    report['rows'].append(item)
                    args.output.write_text(json.dumps(report,indent=2)+'\n')
                    print(json.dumps({k:item.get(k) for k in ['id','family','passed','failure','elapsed_seconds','repair_calls']}),flush=True)
            finally:
                if harness:harness.close()
    finally:
        if relay:relay.close()
    report['summary']=dict(passed=sum(r['passed'] for r in report['rows']),total=len(report['rows']))
    args.output.write_text(json.dumps(report,indent=2)+'\n');print(json.dumps(report['summary']),flush=True)


if __name__=='__main__':main()
