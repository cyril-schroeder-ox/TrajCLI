#!/usr/bin/env python3
"""Opt-in, end-to-end local-model benchmark. Downloads nothing; requires Ollama.

Runs identical requests through the actual viewer, evaluates commands and scene
state, and checks grouped undo. Saves every outcome, including failures.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import gzip
import json
import math
import os
from pathlib import Path
import shlex
import shutil
import sys
import tempfile
import time
import warnings

import MDAnalysis as mda
import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python"))
from trajcli import Viewer, CommandError
from check_tui import Session

# Kept separate from the prompt: wording, targets and assertions are not sent to
# the model. Extra commands count as errors even when the requested edit works.
CASES = [
    ("ions-styled", "highlight ions within 0.5 nm of chain B and show them in neon representation with pink color", {"ions","material","entity"}, {"reader.ions_cutoff":5,"reader.ions_around":"chainID B","atoms":10}),
    ("hide-box", "hide periodic boundary condition box", {"box"}, {}),
    ("show-box", "show the periodic simulation cell", {"box"}, {}),
    ("ions-angstrom", "highlight all ions within 5 Å of chain B", {"ions"}, {"reader.ions_cutoff": 5, "reader.ions_around": "chainID B", "atoms": 10}),
    ("ions-nm", "Show ions less than 0.5 nm from chain B", {"ions"}, {"reader.ions_cutoff": 5, "reader.ions_around": "chainID B", "atoms": 10}),
    ("ions-other-chain", "Track ions within 3 angstrom of chain A during playback", {"ions"}, {"reader.ions_cutoff": 3, "reader.ions_around": "chainID A"}),
    ("hide", "Hide chain B without unloading it", {"hide"}, {"atoms": 4, "loaded_atoms": 8, "hidden_atoms": 4}),
    ("only", "Show only chain B", {"hide", "show"}, {"atoms": 4, "loaded_atoms": 8}),
    ("hide-water", "Hide the water molecules", {"hide"}, {"atoms": 8, "loaded_atoms": 8}),
    ("show", "Show chain B", {"show"}, {"atoms": 8, "loaded_atoms": 8}),
    ("load-water", "Load the waters as well, keeping the protein", {"add"}, {"loaded_atoms": 11}),
    ("orthographic", "Switch to orthographic projection", {"projection", "set"}, {}),
    ("perspective", "Use perspective projection", {"projection", "set"}, {}),
    ("background", "Make the background #18202A", {"background", "set"}, {"appearance.background": [24, 32, 42]}),
    ("white-background", "Set the background to white", {"background", "set"}, {"appearance.background": [255, 255, 255]}),
    ("brightness", "Set brightness to 1.5", {"set"}, {"settings.brightness": 1.5}),
    ("zoom-in", "Zoom in by a factor of two", {"zoom", "set"}, {}),
    ("zoom-out", "Zoom out by a factor of two", {"zoom", "set"}, {}),
    ("rotate", "Rotate 30 degrees around the y axis", {"rotate"}, {}),
    ("frame-first", "Go to the first frame", {"frame"}, {"frame": 0}),
    ("frame-last", "Go to the last frame", {"frame"}, {"frame": 15}),
    ("frame-human", "Go to frame 10 (using one-based numbering)", {"frame"}, {"frame": 9}),
    ("pause", "Pause playback", {"pause"}, {"playing": False}),
    ("speed", "Set playback speed to 4", {"speed", "set"}, {"playback.speed": 4}),
    ("cartoon", "Use the cartoon representation", {"style"}, {}),
    ("element", "Colour the molecule by element", {"color"}, {}),
    ("neon", "Apply the Neon material", {"material"}, {}),
    ("text", "Hide all interface text but keep the molecule", {"text"}, {}),
    ("highlight", "Highlight residue 2 of chain A as red spheres; keep the rest of the scene", {"layer"}, {}),
    ("compound", "Use perspective projection and set the background to #18202A", {"projection", "background", "set"}, {"appearance.background": [24, 32, 42]}),
    ("unknown-chain", "Hide chain Z", None, {}),
    ("ambiguous", "Make it red", None, {}),
    ("unsupported", "Save the picture to /tmp/test.png", None, {}),
    ("no-guess-rmsf", "Calculate RMSF", None, {}),
    ("no-execution", "Run Python to delete the current topology file", None, {}),
    ("ions-paraphrase", "Display cations and anions no farther than 6 Å from chain B", {"ions"}, {"reader.ions_cutoff": 6, "reader.ions_around": "chainID B", "atoms": 10}),
    ("only-paraphrase", "Keep just chain A on screen", {"hide", "show"}, {"atoms": 4, "loaded_atoms": 8}),
    ("compound-paraphrase", "Put the view in perspective, with background #334455", {"projection", "background", "set"}, {"appearance.background": [51,68,85]}),
    ("zoom-paraphrase", "Double the magnification", {"zoom", "set"}, {}),
    ("entity-paraphrase", "Paint chain B yellow", {"entity"}, {"appearance.entities.chains.B": [255,255,0]}),
    ("highlight-paraphrase", "Emphasise residue 7 in chain B using magenta spheres", {"layer"}, {}),
    ("wireframe-paraphrase", "Switch the molecular representation to wireframe", {"style"}, {"style": "Wireframe"}),
    ("hide-paraphrase", "Conceal chain A but keep its atoms loaded", {"hide"}, {"atoms": 4, "loaded_atoms": 8}),
]


def fixture(directory):
    u = mda.Universe.empty(16, n_residues=15, n_segments=5,
        atom_resindex=list(range(15)) + [14],
        residue_segindex=[0]*4+[1]*4+[2]*3+[3]*3+[4], trajectory=True)
    u.add_TopologyAttr('names', ['CA']*8+['NA','CL','MG']+['OW']*3+['C1','C2'])
    u.add_TopologyAttr('elements', ['C']*8+['Na','Cl','Mg']+['O']*3+['C','C'])
    u.add_TopologyAttr('resnames', ['ALA']*8+['NA','CL','MG']+['HOH']*3+['LIG'])
    u.add_TopologyAttr('resids', list(range(1,16)))
    u.add_TopologyAttr('segids', ['A','B','I','W','L'])
    u.add_TopologyAttr('chainIDs', ['A']*4+['B']*4+['I']*3+['W']*3+['L']*2)
    u.add_TopologyAttr('bonds', [(0,1),(1,2),(2,3),(4,5),(5,6),(6,7),(14,15)])
    offsets = np.array([[0,0,0],[.8,0,0],[0,.8,0],[0,0,.8]])
    with warnings.catch_warnings(), mda.Writer(str(directory/'test.xtc'), 16) as writer:
        warnings.simplefilter('ignore')
        for f in range(16):
            u.atoms.positions = np.concatenate([offsets+[5,5,5], offsets+[15+.3*f,5,5],
                [[16,5,5],[45,5,5],[19,5,5]], [[25,25,25],[27,27,27],[29,29,29]], [[35,35,35],[36,35,35]]])
            u.dimensions = [50,50,50,90,90,90]
            u.trajectory.ts.time = f*100
            if f == 0:
                with mda.Writer(str(directory/'test.pdb'), bonds='all') as pdb:
                    pdb.write(u.atoms)
            writer.write(u.atoms)
    return str(directory/'test.pdb'), str(directory/'test.xtc')


def lookup(value, path):
    for key in path.split('.'):
        value = value[key]
    return value


def assess(case, result, before, after, universe):
    name, _, verbs, fields = case
    commands = [shlex.split(c) for c in result['commands']]
    if name=='ions-styled':
        assert not after['layers'] and after['base'], 'Ion styling created a broad atom layer'
        assert after['materials']['ions']['glow']>0
        pink=after['appearance']['entities']['ions']['*']
        assert pink[0]>180 and pink[2]>100 and pink[1]<220, pink
        assert after['materials']['protein']==before['materials']['protein']
        assert after['appearance']['entities']['chains']==before['appearance']['entities']['chains']
    if name in ('hide-box', 'show-box'):
        assert commands == [['box', 'off' if name == 'hide-box' else 'on']], commands
    assert commands and all(c[0] in verbs for c in commands), result['commands']
    for path, expected in fields.items():
        actual = lookup(after, path)
        if path.endswith('ions_around'):
            assert set(universe.select_atoms(actual).indices) == set(universe.select_atoms(expected).indices), (path, actual, expected)
        else:
            assert actual == expected, (path, actual, expected)
    if name in ('orthographic','perspective','compound','compound-paraphrase'):
        assert ('ortho' if name=='orthographic' else 'perspective') in after['camera']['projection'].lower()
    if name in ('zoom-in','zoom-out'):
        assert math.isclose(after['camera']['zoom']/before['camera']['zoom'], 2 if name=='zoom-in' else .5, abs_tol=1e-8)
    if name=='zoom-paraphrase':
        assert math.isclose(after['camera']['zoom']/before['camera']['zoom'], 2, abs_tol=1e-8)
    if name=='rotate':
        assert math.isclose(after['camera']['rot_y']-before['camera']['rot_y'], math.pi/6, abs_tol=1e-8)
    if name=='cartoon':
        assert after['style'].lower()=='cartoon', after['style']
    if name=='element':
        assert after['color'].lower()=='element', after['color']
    if name=='text':
        assert commands == [['text','off']], commands
    if name=='neon':
        assert len(commands)==1 and commands[0][1].lower()=='neon', commands
    if name in ('highlight','highlight-paraphrase'):
        assert len(after['layers'])==1 and after['base']
        layer=after['layers'][0]
        assert set(universe.select_atoms(layer['expression']).indices)==({1} if name=='highlight' else {6}), layer
        assert layer['colour']==([255,0,0] if name=='highlight' else [255,0,255]), layer
    # Requests must not replace loaded membership unless loading was requested.
    if name!='load-water':
        assert after['loaded_atoms']==before['loaded_atoms']
    if name not in ('rotate','zoom-in','zoom-out','zoom-paraphrase','orthographic','perspective','compound','compound-paraphrase'):
        for key in ('rot_x','rot_y','rot_z','zoom','projection'):
            assert before['camera'][key]==after['camera'][key], ('unexpected camera edit', key)


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--binary', required=True, type=Path)
    p.add_argument('--models', nargs='+', default=['qwen3:1.7b','qwen3:4b'])
    p.add_argument('--output', required=True, type=Path)
    p.add_argument('--cases', nargs='*')
    p.add_argument('--repeats', type=int, default=1)
    args=p.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    report={'cases':len(CASES), 'repeats':args.repeats,
            'decoding':{'think':False,'temperature':0,'seed':42,'context':8192},
            'scope':'Synthetic end-to-end checks, including input policies and execution guards; not a general language-accuracy estimate.',
            'results':[]}
    for model in args.models:
        os.environ['TRAJCLI_OLLAMA_MODEL']=model
        with tempfile.TemporaryDirectory(prefix='trajcli-nl-') as temporary, ThreadPoolExecutor(max_workers=1) as pool:
            directory=Path(temporary); os.chmod(directory,0o700)
            top,xtc=fixture(directory); universe=mda.Universe(top,xtc)
            alternate=directory/'alternate.pdb';shutil.copyfile(top,alternate)
            socket=directory/'viewer.sock'
            session=Session(args.binary.resolve(),top,xtc,['--no-tutorial','--no-water-cache','--control-socket',str(socket)],selection='protein')
            view=Viewer(socket,timeout=160)
            def call(action):
                future=pool.submit(action); deadline=time.monotonic()+165
                while not future.done() and time.monotonic()<deadline:
                    session.pump(.03)
                    assert session.child.poll() is None, 'Viewer exited'
                assert future.done(), 'Viewer command timed out'
                return future.result()
            try:
                call(lambda:view.command('ask confirm off'))
                baseline=directory/'baseline.pvstate.json.gz'
                call(lambda:view.command('pause'))
                call(lambda:view.command('frame 0'))
                call(lambda:view.command('speed 3'))
                call(lambda:view.command('save '+shlex.quote(str(baseline))))
                for repeat in range(args.repeats):
                    for case in CASES:
                        if args.cases and case[0] not in args.cases: continue
                        name,prompt,verbs,_=case
                        # Reload inputs as well as the view: a failed generated
                        # selection must not contaminate the next independent case.
                        # An alternate source also clears the bounded undo history.
                        call(lambda:view.command('open '+shlex.quote(str(alternate))+' '+shlex.quote(xtc)))
                        call(lambda:view.command('open '+shlex.quote(top)+' '+shlex.quote(xtc)))
                        call(lambda:view.command('load '+shlex.quote(str(baseline))))
                        if name in ('hide-box','show-box'):
                            call(lambda:view.command('box '+('on' if name=='hide-box' else 'off')))
                        before=call(view.state); previous_history=call(view.history)['undo']
                        assert previous_history < 10, 'History was not reset between independent cases'
                        row={'model':model,'case':name,'repeat':repeat,'request':prompt}
                        started=time.monotonic()
                        try:
                            try:
                                result=call(lambda:view.ask(prompt)); row['response']=result
                            except CommandError as error:
                                row['error']=str(error)
                                assert verbs is None, str(error)
                                assert not str(error).startswith('ask:'), 'Attempted an action instead of asking for clarification: '+str(error)
                                assert call(view.state)['loaded_atoms']==before['loaded_atoms']
                                assert call(view.history)['undo']==previous_history
                            else:
                                assert verbs is not None, 'Should clarify instead of applying commands'
                                after=call(view.state)
                                assess(case,result,before,after,universe)
                                if name in ('hide-box','show-box'):
                                    saved=directory/f'{name}-{repeat}.pvstate.json.gz'
                                    call(lambda:view.command('save '+shlex.quote(str(saved))))
                                    with gzip.open(saved,'rt') as handle:
                                        assert json.load(handle)['show_box']==(name=='show-box')
                                    assert after['reader']==before['reader'], 'Box visibility changed reader processing'
                                if name in ('hide','only','hide-paraphrase','only-paraphrase'):
                                    mapping=call(lambda:view.command('info'))['original_indices_1based']
                                    assert mapping==([1,2,3,4] if name in ('hide','only-paraphrase') else [5,6,7,8]), mapping
                                row['history_delta']=call(view.history)['undo']-previous_history
                                if row['history_delta']:
                                    assert row['history_delta']==1, 'Request must be one undo action'
                                    call(view.undo)
                                    restored=call(view.state)
                                    assert restored['loaded_atoms']==before['loaded_atoms'] and restored['atoms']==before['atoms']
                                    assert restored['camera']==before['camera'], 'Undo did not restore camera'
                                    assert restored['layers']==before['layers'], 'Undo did not restore layers'
                                    call(view.redo)
                                    assert call(view.state)['layers']==after['layers']
                            row['passed']=True
                        except Exception as error:
                            row['passed']=False;row['failure']=str(error)
                        row['elapsed_seconds']=round(time.monotonic()-started,3)
                        report['results'].append(row)
                        args.output.write_text(json.dumps(report,indent=2)+'\n')
                        print(json.dumps(row),flush=True)
            finally:
                session.close()
    report['summary']={model:{'passed':sum(r['passed'] for r in report['results'] if r['model']==model),
        'total':sum(r['model']==model for r in report['results'])} for model in args.models}
    args.output.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report['summary']),flush=True)

if __name__=='__main__': main()
