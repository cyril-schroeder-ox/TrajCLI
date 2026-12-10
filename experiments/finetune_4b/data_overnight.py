"""Original scope-contrast examples, compact requests, and varied scene states.

Old test sets are spent regression data. New compound test compositions exclude
all previous splits. Primitive single-operation tasks share semantics, but use
new requests and split-specific wording. No model generates training labels.
"""
import argparse
from collections import Counter
import copy
import hashlib
import itertools
import json
from pathlib import Path
import random
import re
import shlex

import data as first
import data_compound as second

EXTRA = ['ion_bundle','two_colours','relative_frame','relative_speed','last_frame','layer_colour']
OPS = second.OPS+EXTRA+['unknown','ambiguous']
SEED = 391062
SCENES = {}


def valid(signature):
    keys=set(signature)
    if len(keys&{'frame','relative_frame','last_frame'})>1:return False
    if {'speed','relative_speed'}<=keys or {'two_colours','chain_colour'}<=keys:return False
    if keys&{'chain_colour','two_colours'} and keys&{'hide','show','only'}:return False
    if 'ion_bundle' in keys and keys&{'ions','ion_material','ion_colour','material','highlight','hide','only','chain_colour','two_colours','colour','style'}:return False
    replaced=(keys-{'ion_bundle','two_colours','relative_frame','relative_speed','last_frame','layer_colour'})
    for key,primitive in [('ion_bundle','ions'),('two_colours','chain_colour'),('relative_frame','frame'),('relative_speed','speed'),('last_frame','frame'),('layer_colour','chain_colour')]:
        if key in keys:replaced.add(primitive)
    return second.valid(replaced)


def specifications():
    rng=random.Random(SEED);old=set(second.OLD)
    for rows in second.families().values():old.update(rows)
    result={name:[] for name in ('test','dev','train')};used=set(old)
    # Single-operation tests measure new wording/state, not unseen composition.
    singles=['ion_bundle','chain_colour','only','show','relative_frame','layer_colour']
    for split in ('test','dev'):
        result[split]=[(key,) for key in singles]
        for depth in range(2,7):
            for family in range(6):
                for _ in range(100000):
                    # Include scope and packed-ion tasks across action counts.
                    anchor=['ion_bundle','chain_colour','only','two_colours','relative_frame',rng.choice(['unknown','ambiguous'])][family]
                    remaining=[k for k in OPS if k not in ('unknown','ambiguous',anchor)]
                    signature=tuple(sorted([anchor]+rng.sample(remaining,depth-1)))
                    if valid(signature) and signature not in used:break
                else:raise AssertionError((split,depth,family))
                used.add(signature);result[split].append(signature)
    # 31 single tasks and 270 compound families, 30 variants each = 9,030.
    result['train']=[(key,) for key in OPS]
    for depth in range(2,7):
        chosen=[]
        while len(chosen)<54:
            index=len(chosen)
            anchor=['ion_bundle','chain_colour','only','show','two_colours','relative_frame','relative_speed','layer_colour',rng.choice(['unknown','ambiguous'])][index%9]
            others=[k for k in OPS if k not in ('unknown','ambiguous',anchor)]
            signature=tuple(sorted([anchor]+rng.sample(others,depth-1)))
            if valid(signature) and signature not in used:
                used.add(signature);chosen.append(signature)
        result['train'].extend(chosen)
    assert len(OPS)==31 and len(result['train'])==301
    assert all(len(result[k])==36 for k in ('dev','test'))
    for a,b in itertools.combinations(result,2):
        assert not {s for s in result[a] if len(s)>1}&{s for s in result[b] if len(s)>1}
    return result


def starting_scene(left,right,rng,need_layer):
    frame=rng.randrange(1,8);speed=rng.choice([1,2,3,4,5])
    style=rng.choice(['tube','wireframe','backbone'])
    palette=rng.choice(['Element','Residue charge','Hydrophobicity'])
    color_command={'Element':'element','Residue charge':'charge','Hydrophobicity':'hydrophobicity'}[palette]
    hidden=rng.choice([None,None,left,right])
    # Existing layers remain valid when their atoms are visible.
    if need_layer:hidden=None
    layer=need_layer or (hidden is None and rng.random()<.5)
    setup=['pause',f'frame {frame}',f'speed {speed}',f'style {style}',f'color {color_command}',
           f'background #{rng.randrange(8,65):02X}2035',
           f'projection {rng.choice(["orthographic","perspective"])}',
           f'rotate z {rng.choice([-40,-15,20,35])}',f'zoom {rng.choice([.7,.9,1.2,1.4])}',
           f"entity chain {left} #36A9CC",f"entity chain {right} #B279C8",'material apply protein Satin',
           'box '+rng.choice(['on','off']),'loop '+rng.choice(['on','off']),
           'direction '+rng.choice(['forward','reverse'])]
    if hidden:setup.append(f"hide 'chainID {hidden}'")
    if layer:setup.extend([f"layer add marker spheres 'chainID {left} and resid 2'",'layer color marker #62B5D9'])
    scene=copy.deepcopy(SCENES.get('/'.join((left,right)),first.scene(left,right)))
    scene.update(atoms=4 if hidden else 8,frame=frame,style={'tube':'Tube','wireframe':'Wireframe','backbone':'Backbone'}[style],color=palette,
                 playback=dict(speed=speed,playing=False,stride=1),layers=['marker'] if layer else [])
    if hidden:scene['chains']=[c for c in scene['chains'] if not c.startswith(hidden+':') and c!=hidden]
    for group in scene['groups']:
        if group['loaded']==8:group['visible']=4 if hidden else 8
        elif group['label'] in (f'Chain {hidden}',f'Segment {hidden}'):group['visible']=0
    return setup,scene


def phrases(key,commands,scene,rng,split,names):
    """Render independently parameterized intent slots; audit below checks labels."""
    tokens=[shlex.split(c) for c in commands];last=tokens[-1] if tokens else []
    chain=lambda words:re.search(r'chainID (\S+)',words)[1]
    colour=lambda code:rng.choice([code]+[name for name,rgb in names if rgb==code])
    if key in ('show','hide','only','chain_colour'):
        target=last[2] if key=='chain_colour' else chain(last[-1])
        if key=='chain_colour':
            value=colour(last[-1])
            banks=[
                [f'make only the colour of chain {target} {value}; leave the other chains visible as they are',f'paint chain {target} {value} without changing which chains are shown',f'change chain {target} to {value}, keeping everything else in place'],
                [f'give chain {target} a {value} colour; the visibility of both chains must stay unchanged'],
                [f'chain {target} should be {value}; do not conceal or reveal any other chains',f'just recolour chain {target} {value}, leaving the displayed chains alone']]
        elif key=='only':
            banks=[[f'keep only chain {target} on screen, with the other atoms still loaded',f'leave chain {target} visible and hide the rest, retaining their data',f'only show chain {target}, not the other chain; do not unload either'],
                   [f'the display should contain chain {target} alone, with loaded membership unchanged'],
                   [f'leave chain {target} alone on screen, but retain all other loaded atoms',f'I want just chain {target} visible, with no atoms unloaded']]
        elif key=='show':
            banks=[[f'show chain {target} too; do not hide anything',f'make chain {target} visible without changing the other chain',f'bring back chain {target} and keep everything else on screen'],
                   [f'ensure chain {target} can be seen, retaining visibility of all other chains'],
                   [f'reveal chain {target}; every other chain should keep its present visibility',f'add chain {target} to the visible view, leaving the others untouched']]
        else:
            banks=[[f'hide only chain {target}, retaining its loaded atoms',f'keep chain {target} loaded but take it out of the picture',f'make chain {target} invisible without changing loaded membership'],
                   [f'do not display chain {target}, but retain its atom data'],
                   [f'conceal chain {target}; its data must remain loaded',f'chain {target} should disappear from view without being unloaded']]
    elif key=='ion_bundle':
        cutoff=float(tokens[0][1]);target=chain(tokens[0][2]);finish=tokens[1][-1];value=colour(tokens[2][-1])
        distance=f'{cutoff/10:g} nm' if rng.random()<.5 else f'{cutoff:g} Å'
        banks=[[f'highlight ions within {distance} of chain {target} as {value} {finish} spheres',f'I want {value} ions in the {finish} material within {distance} of chain {target}, leaving the protein alone',f'show nearby ions up to {distance} from chain {target}, coloured {value} with the {finish} finish'],
               [f'use {finish} and {value} for ions no farther than {distance} from chain {target}; retain the protein appearance'],
               [f'give me {value} {finish} ions around chain {target}, limited to {distance}, without restyling protein',f'the ions within {distance} of chain {target} should have a {finish} finish and a {value} colour']]
    elif key=='two_colours':
        a,b=tokens;c1=colour(a[-1]);c2=colour(b[-1]);left,right=a[2],b[2]
        banks=[[f'make chain {left} {c1} and chain {right} {c2}; keep visibility unchanged',f'colour chains {left} and {right} {c1} and {c2}, respectively',f'give {c1} to chain {left}, and {c2} to chain {right}'],
               [f'assign {c1} to chain {left} while chain {right} gets {c2}'],
               [f'chain {left} needs {c1}; chain {right} needs {c2}; neither should change visibility',f'recolour chain {right} {c2} and chain {left} {c1}, preserving the view']]
    elif key=='relative_frame':
        delta=int(last[-1])-scene['frame'];amount=abs(delta);direction='forward' if delta>0 else 'backward'
        banks=[[f'move {direction} by {amount} frames from the current frame',f'go {amount} frames {direction} from where we are now',f'advance {amount} frames' if delta>0 else f'go back {amount} frames'],
               [f'offset the present trajectory frame {direction} by {amount}'],
               [f'step {amount} trajectory frames {direction} relative to now',f'from this frame, skip {amount} frames {direction}']]
    elif key=='relative_speed':
        factor=int(last[-1])/scene['playback']['speed']
        banks=[[f'multiply the current playback speed by {factor:g}',f'make the movie speed {factor:g} times the current setting',f'change playback speed by a factor of {factor:g}'],
               [f'set the speed to {factor:g} times its present value'],
               [f'the trajectory should play at {factor:g} times the speed setting it has now',f'scale the present movie speed by {factor:g}']]
    elif key=='last_frame':
        banks=[['go to the last frame','show the final trajectory frame','jump to the end frame'],['display the last available frame'],['put the trajectory on its final stored frame','jump to the final snapshot in the trajectory']]
    elif key=='layer_colour':
        value=colour(last[-1])
        banks=[[f'recolour the existing marker layer {value}',f'make layer marker {value} without adding a new layer',f'change the colour of marker to {value}'],
               [f'the marker layer already exists; give it colour {value}'],
               [f'use {value} on the layer named marker, keeping that same layer',f'update marker to {value}; preserve the layer selection']]
    elif key=='unknown':
        missing=rng.choice([c for c in 'QRSTUVWXYZ' if c not in scene['selection_values']['chainID']])
        banks=[[f'hide chain {missing}',f'colour chain {missing} red',f'show chain {missing} only'],[f'make absent chain {missing} visible'],[f'conceal chain {missing} without unloading anything',f'give chain {missing} a pink colour']]
    elif key=='ambiguous':
        banks=[['colour a protein chain pink, but I have not specified which one','highlight ions near a chain without specifying which chain or distance','set a molecular material, but I have not chosen a finish'],
               ['one chain needs a colour change, but the target is unspecified'],
               ['make a protein chain orange; I have not picked the chain','highlight ions near the protein, with no distance supplied']]
    else:
        # Explicit but conversational alternatives for unchanged primitive syntax.
        value=last[-1] if last else ''
        if key in ('box','text','loop'):
            noun={'box':'simulation-cell outline','text':'interface text','loop':'trajectory looping'}[key]
            banks=[[f'{noun} {value}',f'switch {noun} {value}',f'please turn {noun} {value}'],[f'I need {noun} {value}'],[f'put {noun} {value} for me',f'change {noun} to {value}']]
        elif key=='projection':banks=[[f'{value} projection please',f'make the camera {value}',f'use a {value} view'],[f'select {value} projection'],[f'can the projection be {value}',f'switch camera projection into {value}']]
        elif key=='background':banks=[[f'background {value}',f'put {value} behind everything',f'make the backdrop {value}'],[f'canvas colour {value} please'],[f'the empty canvas should be {value}',f'please replace the backdrop colour with {value}']]
        elif key=='rotate':
            axis,angle=last[1:];banks=[[f'rotate {angle} degrees around {axis}',f'a {angle} degree turn about {axis}',f'turn the view {angle} degrees on {axis}'],[f'rotate by {angle} degrees on the {axis} axis'],[f'give the camera a turn of {angle} degrees about {axis}',f'apply {angle} degrees of rotation around {axis}']]
        elif key=='zoom':banks=[[f'zoom by {value} times',f'multiply magnification by {value}',f'enlarge by {value} times'],[f'use a zoom multiplier of {value}'],[f'change zoom by a factor of {value}',f'scale the current magnification {value} times']]
        elif key=='pan':
            x,y=last[1:];banks=[[f'pan {x} horizontally and {y} vertically',f'shift the camera by ({x}, {y}) using pan',f'add pan offsets ({x}, {y})'],[f'pan by x={x} and y={y}'],[f'translate the view horizontally {x} and vertically {y}',f'apply camera pan ({x}, {y})']]
        elif key=='style':banks=[[f'use {value} for the protein representation',f'make the base style {value}',f'draw the base molecule as {value}'],[f'base molecular representation {value}'],[f'change the underlying drawing style to {value}',f'the base molecule should use {value} geometry']]
        elif key=='colour':banks=[[f'colour by {value}',f'use {value} colouring',f'switch the molecular palette to {value}'],[f'choose the {value} colour scheme'],[f'base the molecular colouring on {value}',f'assign the {value} molecular palette']]
        elif key=='material':banks=[[f'global material {value}',f'apply {value} overall',f'give the whole scene the {value} material'],[f'overall molecular finish {value}'],[f'use the {value} material across the scene',f'change the global molecular finish to {value}']]
        elif key=='ion_material':banks=[[f'ions in {value}, with the protein finish unchanged',f'give the ions {value} material',f'apply {value} to the ion spheres only'],[f'the ion material should be {value}'],[f'put {value} on ions while retaining protein materials',f'give just the ion spheres a {value} finish']]
        elif key=='ion_colour':
            value=colour(value);banks=[[f'make the ions {value}',f'colour all ion elements {value}',f'use {value} as the default ion colour'],[f'default ion colour {value}'],[f'the default colour for ions should be {value}',f'recolour the ion spheres {value}, keeping protein colours']]
        elif key=='ions':
            distance=float(last[1]);target=chain(last[2]);unit=f'{distance/10:g} nm' if rng.random()<.5 else f'{distance:g} Å'
            banks=[[f'ions within {unit} of chain {target}',f'show ions nearer than {unit} to chain {target}',f'track ions out to {unit} around chain {target}'],[f'nearby ions, radius {unit}, reference chain {target}'],[f'include ions up to {unit} from chain {target}',f'around chain {target}, display ions inside a {unit} cutoff']]
        elif key=='frame':
            number=int(value)+1;banks=[[f'go to frame {number} (one-based)',f'display frame {number}, counting from 1',f'zero-based frame {value}'],[f'frame {number}, where the first is number 1'],[f'choose snapshot {number} using one-based frame numbers',f'set frame index {value} (zero-based)']]
        elif key=='speed':banks=[[f'playback speed {value}',f'set the movie speed to {value}',f'use speed {value} for the trajectory'],[f'movie speed setting {value}'],[f'change the trajectory speed value to {value}',f'give playback a speed setting of {value}']]
        elif key=='direction':banks=[[f'playback direction {value}',f'make the movie go {value}',f'use {value} for playback'],[f'trajectory direction {value}'],[f'the playback direction needs to be {value}',f'set the movie direction {value}']]
        elif key=='playback':banks=[['pause the movie','stop playback','hold the current frame'],['freeze trajectory playback'],['leave the trajectory paused','stop the animation for now']]
        elif key=='highlight':
            target=chain(tokens[0][-1]);resid=re.search(r'resid (\d+)',tokens[0][-1])[1];value=colour(value)
            banks=[[f'highlight residue {resid} on chain {target} with {value} spheres, keeping the base view',f'add {value} spheres over chain {target} residue {resid}',f'mark chain {target}, residue {resid}, using {value} spheres'],[f'overlay {value} spheres at residue {resid} in chain {target}'],[f'emphasise residue {resid} of chain {target} in a {value} spherical overlay',f'keep the base molecule and add {value} spheres for chain {target} residue {resid}']]
        else:raise AssertionError(key)
    return rng.choice(banks[{'train':0,'dev':1,'test':2}[split]])


def make_row(split,signature,index,nonce,names):
    rng=random.Random(f'overnight:{split}:{signature}:{index}:{nonce}')
    primitives=tuple(k for k in signature if k not in EXTRA)
    source=second.row('train',primitives,index,nonce+1000,names)
    left,right=source['scene']['chains']
    setup,scene=starting_scene(left,right,rng,'layer_colour' in signature)
    # Force visible loaded targets for non-ion sphere layers.
    if 'highlight' in signature:
        setup,scene=starting_scene(left,right,rng,True)
    by_key={a['operation']:a['commands'] for a in source['actions']}
    # New held-out requests may use A/B; no meaning is assigned to identifier letters.
    target=rng.choice([left,right]);cutoff=rng.randrange(23,99)/10
    c1,c2=rng.sample(names,2);finish=rng.choice(['Neon','Glossy','Satin','Unlit'])
    by_key.update(ion_bundle=[f"ions {cutoff:g} 'chainID {target}'",f'material apply ions {finish}',f"entity ion '*' {c1[1]}"],
        two_colours=[f'entity chain {left} {c1[1]}',f'entity chain {right} {c2[1]}'],
        relative_frame=[f"frame {scene['frame']+rng.choice([-1,1,2,3])}"],
        relative_speed=[f"speed {scene['playback']['speed']*2}"],last_frame=['frame 15'],layer_colour=[f'layer color marker {c1[1]}'])
    if 'playback' in by_key:by_key['playback']=['pause']
    order=list(signature);rng.shuffle(order)
    actions=[dict(operation=key,commands=by_key[key],text=phrases(key,by_key[key],scene,rng,split,names)) for key in order]
    prefixes={'train':['','please ','could you ','I need this view: ','for the molecule: '],
              'dev':['For my view, '],'test':['In this scene, ','Can you make these changes: ']}[split]
    joiner=rng.choice(['; ', ', and ', '. Then '])
    request=rng.choice(prefixes)+joiner.join(a['text'] for a in actions)+rng.choice(['.',' please.','. Leave unrelated settings unchanged.'])
    negative=bool(set(signature)&{'unknown','ambiguous'})
    plan=[] if negative else [c for a in actions for c in a['commands']]
    row=dict(family='+'.join(signature),request=request,scene=scene,fixture_chains=[left,right],initial_commands=setup,actions=actions,
             requested_actions=len(signature),gold=dict(commands=plan,clarification='Which available target or missing parameter should I use?' if negative else ''))
    audit(row,names)
    return row


def audit(row,names):
    first.language.validate_plan(row['gold'])
    assert row['gold']['commands']==([] if any(a['operation'] in ('unknown','ambiguous') for a in row['actions']) else [c for a in row['actions'] for c in a['commands']])
    assert row['scene']['frame'] in range(16) and row['scene']['playback']['playing'] is False
    for a in row['actions']:
        key,text,commands=a['operation'],a['text'],a['commands']
        assert text in row['request']
        words=[shlex.split(c) for c in commands]
        if key in ('chain_colour','two_colours','ion_colour','ion_bundle','layer_colour','highlight'):
            for command in words:
                if command[0]=='entity' or command[:2]==['layer','color']:
                    code=command[-1];alternatives=[code]+[n for n,v in names if v==code]
                    assert any(re.search(r'(?<!\w)'+re.escape(v)+r'(?!\w)',text,re.I) for v in alternatives),(text,command)
                    if command[:2]==['entity','chain']:assert re.search(r'\b'+re.escape(command[2])+r'\b',text)
            if key=='chain_colour':assert all(w[0]=='entity' for w in words),'Colour-only request changes visibility'
        if key in ('ions','ion_bundle'):
            distance=re.search(r'(\d+(?:\.\d+)?)\s*(nm|Å)',text);assert distance,text
            assert abs(float(words[0][1])-float(distance[1])*(10 if distance[2]=='nm' else 1))<1e-8
            target=re.search(r'chainID (\S+)',words[0][2])[1];assert re.search(r'chain '+target+r'\b',text)
        if key=='ion_bundle':assert words[1][-1] in text and len(commands)==3
        if key in ('show','hide','only'):
            target=re.search(r'chainID (\S+)',words[-1][-1])[1];assert re.search(r'chain '+target+r'\b',text),(text,commands)
            assert len(commands)==(2 if key=='only' else 1)
        if key=='relative_frame':
            delta=int(words[0][1])-row['scene']['frame'];assert str(abs(delta)) in text
            assert ('back' in text)==(delta<0) and int(words[0][1]) in range(16)
        if key=='relative_speed':assert float(words[0][1])==row['scene']['playback']['speed']*2
        if key=='layer_colour':assert 'marker' in row['scene']['layers']


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--output',type=Path,required=True)
    parser.add_argument('--replay',type=Path,required=True)
    parser.add_argument('--scene-templates',type=Path,required=True)
    args=parser.parse_args();args.output.mkdir(parents=True,exist_ok=True)
    SCENES.update(json.loads(args.scene_templates.read_text()))
    reference=first.context();names=second.named_colours();specs=specifications();output={};seen=set()
    old_splits=[p for p in args.replay.parent.glob('*.jsonl')]
    for path in old_splits:
        for line in path.read_text().splitlines():seen.add(re.sub(r'\s+',' ',json.loads(line)['request'].casefold()).strip())
    replay=[json.loads(l) for l in args.replay.read_text().splitlines()]
    selected=random.Random(SEED).sample(replay,2970)
    for split in ('train','dev','test'):
        records=[]
        for fi,signature in enumerate(specs[split]):
            for i in range(30 if split=='train' else 10):
                for nonce in range(10000):
                    row=make_row(split,signature,i,nonce,names)
                    normalized=re.sub(r'\s+',' ',row['request'].casefold()).strip()
                    if normalized not in seen:break
                else:raise AssertionError(('duplicate',split,signature,i))
                seen.add(normalized);row['id']=f'v3-{split}-{fi:03d}-{i:02d}'
                row['prompt']=first.payload_messages(row,reference)
                row['completion']=[dict(role='assistant',content=json.dumps(row['gold'],separators=(',',':')))]
                records.append(row)
        if split=='train':
            for source in selected:
                row=copy.deepcopy(source);row['id']='v3-replay-'+source['id'];records.append(row)
            random.Random(SEED).shuffle(records)
        output[split]=records
    assert [len(output[k]) for k in ('train','dev','test')]==[12000,360,360]
    manifest=dict(seed=SEED,provenance='Original manually authored intent templates and deterministic labels; 2970 old training records replayed; no teacher model',
        limitations='Single operations share semantics across splits; compound sets and new clause wording are split-specific; synthetic two-chain scenes',
        replay_sha256=hashlib.sha256(args.replay.read_bytes()).hexdigest(),
        scene_templates_sha256=hashlib.sha256(args.scene_templates.read_bytes()).hexdigest(),splits={})
    for split,rows in output.items():
        path=args.output/f'{split}.jsonl';path.write_text(''.join(json.dumps(row,ensure_ascii=False)+'\n' for row in rows))
        manifest['splits'][split]=dict(rows=len(rows),sha256=hashlib.sha256(path.read_bytes()).hexdigest(),families=sorted({r['family'] for r in rows}),
            requested_actions=dict(sorted(Counter(r['requested_actions'] for r in rows).items())),clarification=sum(not r['gold']['commands'] for r in rows),
            varied_initial_states=sum(bool(r.get('initial_commands')) for r in rows))
    (args.output/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    (args.output/'reference.json').write_text(json.dumps(reference,indent=2)+'\n')
    print(json.dumps({k:{n:v for n,v in d.items() if n!='families'} for k,d in manifest['splits'].items()},indent=2))


if __name__=='__main__':main()
