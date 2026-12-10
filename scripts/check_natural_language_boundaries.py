#!/usr/bin/env python3
"""Check language execution and cancellation against a controlled local HTTP peer.

No model installation is needed. Model accuracy is tested separately by
check_natural_language.py against actual Ollama models.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shlex
import sys
import tempfile
import threading
import time

from check_natural_language import fixture
from check_tui import Session
ROOT=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(ROOT/'python'))
from trajcli import Viewer,CommandError


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--binary',type=Path,required=True)
    args=parser.parse_args()
    waiting=threading.Event(); release=threading.Event(); requests=[]
    class Handler(BaseHTTPRequestHandler):
        def log_message(self,*args): pass
        def do_POST(self):
            payload=json.loads(self.rfile.read(int(self.headers['Content-Length'])))
            requests.append((self.path,payload))
            response={}
            if self.path=='/api/chat':
                prompt=payload['messages'][-1]['content']
                retry='\nThis is a retry.' in prompt
                prompt=prompt.split('\nThis is a retry.',1)[0]
                plans={
                    "don't rotate; set the background":['background #123456'],
                    'compound':['projection perspective','background #18202A'],
                    'highlight':['layer add site spheres "chainID A and resid 2"','layer color site #FF0000'],
                    'only':['hide all','show "chainID B"'],
                    'forbidden':['background #FFFFFF','source /tmp/never.traj'],
                    'invalid':['background #FFFFFF','zoom NaN'],
                    'unknown':['hide "chainID Z"'],
                    'pause':['pause'],
                    'bad-selection':['background #ABCDEF','hide "not_a_real_selection_token"'],
                }
                if prompt=='wait': waiting.set(); release.wait(20)
                plan={'commands':plans.get(prompt,['pause']),'clarification':''}
                if retry and prompt=='compound':
                    assert payload['options']['seed']>42 and payload['options']['temperature']>0
                    plan={'commands':['projection perspective','background #556677'],'clarification':''}
                if prompt=='clarify': plan={'commands':[],'clarification':'Which chain?'}
                if prompt=='malformed': plan={'commands':['pause'],'clarification':'Which chain?'}
                response={'done':True,'message':{'content':json.dumps(plan)}}
            raw=json.dumps(response).encode()
            self.send_response(200); self.send_header('Content-Length',str(len(raw))); self.end_headers()
            try:self.wfile.write(raw)
            except (BrokenPipeError,ConnectionResetError):pass
    server=ThreadingHTTPServer(('127.0.0.1',0),Handler)
    threading.Thread(target=server.serve_forever,daemon=True).start()
    os.environ['TRAJCLI_OLLAMA_URL']='http://127.0.0.1:'+str(server.server_port)
    os.environ['TRAJCLI_OLLAMA_MODEL']='local-test-model'
    checks=[]
    try:
        with tempfile.TemporaryDirectory(prefix='trajcli-nl-boundary-') as temporary, ThreadPoolExecutor(2) as pool:
            directory=Path(temporary);os.chmod(directory,0o700)
            marker=directory/'language-interpreter-used'
            interpreter=directory/'language-python'
            interpreter.write_text('#!'+sys.executable+'\nimport os,sys\nfrom pathlib import Path\nPath('+repr(str(marker))+').touch()\nos.execv('+repr(sys.executable)+',['+repr(sys.executable)+',*sys.argv[1:]])\n')
            interpreter.chmod(0o700)
            os.environ['TRAJCLI_LANGUAGE_PYTHON']=str(interpreter)
            top,xtc=fixture(directory); path=directory/'viewer.sock'
            session=Session(args.binary.resolve(),top,xtc,['--no-tutorial','--no-water-cache','--control-socket',str(path)],selection='protein')
            view=Viewer(path,timeout=30)
            def pump(future):
                deadline=time.monotonic()+35
                while not future.done() and time.monotonic()<deadline:
                    session.pump(.02)
                    assert session.child.poll() is None,'Viewer exited'
                assert future.done(),'Operation hung'
                return future.result()
            def call(function): return pump(pool.submit(function))
            def command(text): return call(lambda:view.command(text))
            def bad(prompt):
                try:call(lambda:view.ask(prompt))
                except CommandError:return
                raise AssertionError('Unexpected acceptance: '+prompt)
            try:
                before=command('state')
                assert command('ask confirm')['confirmation'] is True
                count=command('history')['undo']
                result=call(lambda:view.ask('compound'))
                assert result['preview'] is True
                session.wait('Proposed commands (not applied):')
                text='\n'.join(session.screen.display)
                assert 'projection perspective' in text and '"commands"' not in text and '"preview"' not in text
                assert command('state')['appearance']==before['appearance']
                assert command('history')['undo']==count
                session.wait('Did you mean this?')
                assert 'projection perspective; background #18202A' in '\n'.join(session.screen.display)
                session.send('\x7f'*6+'334455\r')
                session.wait('Applied commands:')
                assert '"commands"' not in '\n'.join(session.screen.display)
                assert command('state')['appearance']['background']==[51,68,85]
                assert command('history')['undo']==count+1
                command('undo');assert command('state')['camera']==before['camera']
                assert command('state')['appearance']==before['appearance']
                result=call(lambda:view.ask('compound'));session.wait('Did you mean this?')
                session.send('\x1b')
                try:command('ask apply')
                except CommandError:pass
                else:raise AssertionError('Esc did not discard the review')
                assert command('state')['appearance']==before['appearance']
                result=call(lambda:view.ask('compound'))
                applied=command('ask apply');assert applied['preview'] is False
                assert command('state')['appearance']['background']==[24,32,42]
                command('undo');session.send('\x1b')
                command('ask confirm off')
                assert command('ask confirm')['confirmation'] is False
                checks.append('default preview changes nothing; edited commands, Enter, Esc, API apply and execution toggle work')
                result=call(lambda:view.ask("don't rotate; set the background"))
                assert result['commands']==['background #123456']
                assert command('state')['appearance']['background']==[18,52,86]
                command('undo')
                checks.append('raw language preserves apostrophes and punctuation')
                count=command('history')['undo']
                call(lambda:view.ask('compound'))
                assert command('history')['undo']==count+1
                command('undo');state=command('state')
                assert state['camera']==before['camera'] and state['appearance']==before['appearance']
                command('redo');assert command('state')['appearance']['background']==[24,32,42]
                command('undo')
                call(lambda:view.ask('highlight'));state=command('state')
                assert state['layers'][0]['colour']==[255,0,0]
                command('undo');assert command('state')['layers']==[]
                command('redo');assert command('state')['layers'][0]['colour']==[255,0,0]
                command('undo')
                checks.append('multi-command appearance and selections undo/redo together')
                call(lambda:view.ask('only'))
                assert command('info')['original_indices_1based']==[5,6,7,8]
                command('undo');assert command('state')['atoms']==8
                command('redo');assert command('info')['original_indices_1based']==[5,6,7,8]
                command('undo')
                checks.append('multiple membership changes retain the first undo and final redo state')
                for prompt in ['forbidden','invalid','unknown','clarify','malformed']:
                    initial=command('state'); count=command('history')['undo']
                    bad(prompt);state=command('state')
                    assert state['appearance']==initial['appearance'] and state['atoms']==initial['atoms']
                    assert command('history')['undo']==count
                checks.append('invalid plans and clarification do not partially execute')
                count=command('history')['undo']
                call(lambda:view.run(['ask compound','zoom 2']))
                assert command('history')['undo']==count+2
                command('undo');assert command('state')['appearance']['background']==[24,32,42]
                command('undo');assert command('state')['appearance']==before['appearance']
                checks.append('language requests do not absorb following script commands into undo')
                bad('bad-selection');command('undo')
                assert command('state')['appearance']==before['appearance']
                command('show all');assert command('state')['atoms']==8
                checks.append('runtime failure remains undoable and viewer accepts later commands')
                future=pool.submit(view.ask,'wait')
                deadline=time.monotonic()+10
                while not waiting.is_set() and time.monotonic()<deadline:session.pump(.02)
                assert waiting.is_set()
                command('ask cancel');release.set()
                try:pump(future)
                except CommandError:pass
                else:raise AssertionError('Cancelled request returned success')
                command('projection orthographic')
                checks.append('cancellation interrupts translation and releases the command queue')
                # Test actual keyboard submission, not just the socket.
                command('ask confirm on')
                initial=command('state');count=command('history')['undo']
                call(lambda:view.ask('compound'));session.wait('Did you mean this?')
                session.send('\x12');session.wait('background #556677')
                assert command('state')['appearance']==initial['appearance']
                assert command('history')['undo']==count
                command('ask apply');assert command('state')['appearance']['background']==[85,102,119]
                command('undo');assert command('state')['appearance']==initial['appearance']
                command('ask confirm off')
                call(lambda:view.ask('compound'));state=command('state')
                result=command('ask retry')
                assert result['preview'] is True and result['commands'][-1]=='background #556677'
                assert command('state')['appearance']==state['appearance']
                command('ask cancel');command('undo');session.send('\x1b')
                checks.append('Ctrl+R and ask retry reuse the request, vary sampling, preserve state and always require review')
                command('ask confirm on');command('ask mode on');session.wait('Ask >')
                session.send('compound\r');session.wait('Did you mean this?')
                session.send('\r');session.wait('Applied commands:');session.wait('Ask >')
                assert command('state')['appearance']['background']==[24,32,42]
                command('undo');command('ask mode off');session.send('\x1b')
                command('ask mode on');session.wait('Ask >');session.send('\x1b')
                session.send('/');session.send('projection orthographic\r')
                assert command('state')['camera']['projection'].lower()=='orthographic'
                session.send('\x1b');command('ask confirm off')
                checks.append('persistent ask mode accepts repeated requests, reviews literal commands and exits with mode off or Esc')
                session.send('/');session.send("ask don't rotate; set the background\r")
                deadline=time.monotonic()+10
                while time.monotonic()<deadline:
                    session.pump(.05)
                    if '#123456' in '\n'.join(session.screen.display):break
                else:raise AssertionError('Command bar did not show the translated commands')
                session.send('\x1b')
                assert command('state')['appearance']['background']==[18,52,86]
                checks.append('command bar executes language requests and displays generated commands')
                for path,payload in requests:
                    if path=='/api/chat':
                        content=payload['messages'][0]['content']
                        assert top not in content and xtc not in content
                        assert '"positions"' not in content and '"source"' not in content
                checks.append('model context omits source paths and coordinate arrays')
                assert marker.is_file(), 'Language worker ignored its local interpreter override'
                checks.append('language worker uses the local interpreter independently of the reader interpreter')
            finally:release.set();session.close()
    finally:server.shutdown();server.server_close()
    print(json.dumps({'status':'passed','checks':checks},indent=2))
if __name__=='__main__':main()
