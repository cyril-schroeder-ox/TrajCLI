"""Compound-request training, with disjoint development and fresh test compositions."""
import argparse
from collections import Counter
import hashlib
import itertools
import json
from pathlib import Path
import random
import re
import shlex

import data as previous

ROOT = previous.ROOT
OPS = ('box projection background rotate zoom pan style colour material ions '
       'ion_material ion_colour show hide only playback frame speed loop direction '
       'text highlight chain_colour').split()
CHANGED = set('background rotate zoom pan style colour material ions ion_material '
              'ion_colour hide only frame speed highlight chain_colour'.split())
PAIRS = [('C','D'),('E','F'),('G','H'),('J','K'),('M','N'),('O','P'),('R','S'),('T','U'),('V','X')]
OLD = [
    ('ions','ion_material','ion_colour','box'), ('projection','rotate','zoom'),
    ('style','colour','background'), ('playback','frame','hide'),
    ('playback','frame','highlight'), ('speed','direction','loop'),
    ('box','projection','text'), ('playback','loop','ions','ion_material','ion_colour'),
    ('chain_colour','background','projection'), ('unknown','zoom'),
    ('projection','background'), ('playback','frame'), ('rotate','pan'),
    ('style','colour'), ('hide','box'), ('ions','background'),
    ('ions','ion_material','ion_colour'),
]
OLD = {tuple(sorted(x)) for x in OLD}


def valid(ops):
    s = set(ops)
    if len(s & {'show','hide','only'}) > 1 or {'material','ion_material'} <= s:
        return False
    if 'highlight' in s and s & {'ions','hide','only'}:
        return False
    if {'unknown','ambiguous'} <= s:
        return False
    if 'ambiguous' in s and s & {'ions','show','hide','only','highlight','chain_colour'}:
        return False
    return bool(s & (CHANGED | {'unknown','ambiguous'}))


def families():
    rng = random.Random(873621)
    selected = {'test': [], 'dev': [], 'train': []}
    used = set()
    # Six genuinely new compositions at each length; one needs clarification.
    for split in ('test','dev'):
        for length in range(2,7):
            for negative in (False, False, False, False, False, True):
                candidates = []
                for _ in range(20000):
                    keys = rng.sample(OPS, length-int(negative))
                    if negative: keys.append(rng.choice(['unknown','ambiguous']))
                    key = tuple(sorted(keys))
                    if valid(key) and key not in used and key not in OLD:
                        candidates.append(key)
                        break
                assert candidates, (split,length,negative)
                selected[split].append(candidates[0]); used.add(candidates[0])
    selected['train'] = [(op,) for op in OPS+['unknown','ambiguous']]
    for length in range(2,7):
        required = sorted(key for key in OLD if len(key)==length)
        chosen = list(required)
        while len(chosen)<45:
            negative = sum('unknown' in x or 'ambiguous' in x for x in chosen)<5
            keys = rng.sample(OPS, length-int(negative))
            if negative:keys.append(rng.choice(['unknown','ambiguous']))
            key = tuple(sorted(keys))
            if valid(key) and key not in used and key not in chosen:
                chosen.append(key)
        selected['train'].extend(chosen);used.update(chosen)
    sets = {k:set(v) for k,v in selected.items()}
    assert all(not sets[a]&sets[b] for a,b in itertools.combinations(sets,2))
    assert len(selected['train'])==250 and len(selected['dev'])==len(selected['test'])==30
    return selected


def named_colours():
    source=(ROOT/'src/colours_data.rs').read_text().split('pub const NAMED',1)[-1]
    entries=re.findall(r'name:\s*"([^"]+)"\s*,\s*rgb:\s*\[\s*(\d+),\s*(\d+),\s*(\d+)\s*\]',source)
    table={}
    for name,r,g,b in entries:table.setdefault(name, '#'+''.join(f'{int(v):02X}' for v in (r,g,b)))
    names=['red','blue','cyan','yellow','magenta','pink','orange','purple']
    assert all(name in table for name in names)
    return [(name,table[name]) for name in names]


def row(split, signature, index, nonce, names):
    rng=random.Random(f'compound-v2:{split}:{signature}:{index}:{nonce}')
    left,right=('A','B') if split=='test' else rng.choice(PAIRS)
    targets={key:rng.choice([left,right]) for key in ['ions','chain_colour','show','hide','only','highlight']}
    ion_chain,colour_chain,show_chain,hide_chain,only_chain,highlight_chain=(targets[k] for k in ['ions','chain_colour','show','hide','only','highlight'])
    resid=2 if highlight_chain==left else 7
    missing=rng.choice([c for c in 'ABCDEFGHIJKLMNOPQRSTUVWXYZ' if c not in {left,right,'I','L','W'}])
    def choose_colour():
        if rng.random()<.4:return rng.choice(names)
        value='#'+''.join(f'{rng.randrange(70,250):02X}' for _ in range(3))
        return value,value
    (ion_word,ion_colour),(chain_word,chain_colour),(highlight_word,highlight_colour),(ambiguous_word,_)= [choose_colour() for _ in range(4)]
    background='#'+''.join(f'{rng.randrange(12,58):02X}' for _ in range(3))
    cutoff=rng.randrange(22,100)/10
    unit=rng.choice(['Å','angstroms','nm'])
    distance=f'{cutoff/10:g} nm' if unit=='nm' else f'{cutoff:g} {unit}'
    material=rng.choice(['Neon','Glossy','Satin','Unlit'])
    style=rng.choice(['tube','wireframe','backbone'])
    palette=rng.choice(['element','charge','hydrophobicity'])
    projection=rng.choice(['perspective','orthographic'])
    axis=rng.choice('xyz');angle=rng.choice([-75,-60,-45,-30,-15,10,20,35,50,65,80])
    zoom=rng.choice([.6,.75,1.2,1.4,1.6,1.8,2.25])
    dx=rng.choice([-8,-6,-4,2,4,6,8]);dy=rng.choice([-5,-3,0,3,5])
    frame=rng.randrange(1,16);numbering=rng.choice(['one','zero'])
    frame_text=f'frame {frame+1}, counting the first as one' if numbering=='one' else f'zero-based frame {frame}'
    speed=rng.choice([2,4,5,6,7,8,9,10])
    boxflag,textflag,loopflag=[rng.choice(['on','off']) for _ in range(3)]
    direction=rng.choice(['forward','reverse'])
    pause=split!='train' or len(signature)>1 or rng.random()<.5
    commands={
        'box':[f'box {boxflag}'], 'projection':[f'projection {projection}'],
        'background':[f'background {background}'], 'rotate':[f'rotate {axis} {angle}'],
        'zoom':[f'zoom {zoom:g}'], 'pan':[f'pan {dx} {dy}'], 'style':[f'style {style}'],
        'colour':[f'color {palette}'], 'material':[f'material {material}'],
        'ions':[f"ions {cutoff:g} 'chainID {ion_chain}'"],
        'ion_material':[f'material apply ions {material}'], 'ion_colour':[f"entity ion '*' {ion_colour}"],
        'show':[f"show 'chainID {show_chain}'"], 'hide':[f"hide 'chainID {hide_chain}'"],
        'only':['hide all',f"show 'chainID {only_chain}'"], 'playback':['pause' if pause else 'play'],
        'frame':[f'frame {frame}'], 'speed':[f'speed {speed}'], 'loop':[f'loop {loopflag}'],
        'direction':[f'direction {direction}'], 'text':[f'text {textflag}'],
        'highlight':[f"layer add site spheres 'chainID {highlight_chain} and resid {resid}'",f'layer color site {highlight_colour}'],
        'chain_colour':[f'entity chain {colour_chain} {chain_colour}'], 'unknown':[], 'ambiguous':[],
    }
    # Each split has its own clause vocabulary as well as disjoint compositions.
    phrases={
        'box':[f'turn the periodic box {boxflag}',f'set the cell outline to {boxflag}',f'switch the boundary-box outline {boxflag}',f'the simulation-cell edges should be {boxflag}',f'put unit-cell border visibility {boxflag}',f'change the cell-edge display to {boxflag}'],
        'projection':[f'use {projection} projection',f'choose a {projection} camera',f'set projection to {projection}',f'make the projection {projection}',f'I want {projection} camera geometry',f'show the view with {projection} projection'],
        'background':[f'use background {background}',f'set the backdrop to {background}',f'put {background} behind the molecule',f'the background should be {background}',f'change the canvas colour to {background}',f'give the empty background {background}'],
        'rotate':[f'rotate {angle} degrees about {axis}',f'turn around {axis} by {angle} degrees',f'apply a {angle}-degree rotation on {axis}',f'rotate the camera {angle} degrees around {axis}',f'make a turn of {angle} degrees around the {axis} axis',f'give the view a {angle}-degree turn about {axis}'],
        'zoom':[f'multiply the zoom by {zoom:g}',f'magnify by a factor of {zoom:g}',f'scale magnification by {zoom:g}',f'change zoom by the multiplier {zoom:g}',f'the view should have {zoom:g} times its current magnification',f'adjust magnification to {zoom:g} times the present value'],
        'pan':[f'pan by {dx} horizontally and {dy} vertically',f'apply pan offsets {dx}, {dy}',f'shift the view with pan x={dx} and y={dy}',f'pan the camera horizontally {dx}, vertically {dy}',f'add a screen translation of ({dx}, {dy})',f'move the camera centre using pan ({dx}, {dy})'],
        'style':[f'use the {style} base representation',f'draw the molecule in {style} style',f'switch the base view to {style}',f'the underlying molecular style should be {style}',f'change the base representation into {style}',f'represent the base molecule using {style}'],
        'colour':[f'colour the molecule by {palette}',f'apply {palette} colouring',f'use the {palette} molecular colour scheme',f'choose {palette} for molecular colouring',f'the molecular palette should be based on {palette}',f'assign molecular colours using {palette}'],
        'material':[f'use {material} as the overall material',f'apply the {material} material to the scene',f'set the global molecular material to {material}',f'the overall finish should be {material}',f'change the scene material to {material}',f'give the entire molecule the {material} finish'],
        'ions':[f'show ions within {distance} of chain {ion_chain}',f'track monatomic ions closer than {distance} to chain {ion_chain}',f'include nearby ions out to {distance} from chain {ion_chain}',f'display ions no farther than {distance} from chain {ion_chain}',f'add the ion overlay around chain {ion_chain} with radius {distance}',f'keep ions visible if they are at most {distance} from chain {ion_chain}'],
        'ion_material':[f'give only the ions the {material} material',f'use {material} on the ion spheres without restyling protein',f'apply the {material} finish specifically to ions',f'the ions alone should have material {material}',f'set the ion-sphere finish to {material}',f'retain the protein finish but make the ion material {material}'],
        'ion_colour':[f'colour the ions {ion_word}',f'set the default colour for all ion elements to {ion_word}',f'use {ion_word} for the ions without recolouring protein',f'the common ion colour should be {ion_word}',f'give all ion spheres the colour {ion_word}',f'make the default ion appearance {ion_word}'],
        'show':[f'show chain {show_chain} without hiding other chains',f'make chain {show_chain} visible as well',f'unhide chain {show_chain}, retaining other visible chains',f'reveal chain {show_chain} while keeping the other chain',f'bring chain {show_chain} back on screen without unloading anything',f'restore visibility of chain {show_chain} alongside the other chain'],
        'hide':[f'hide chain {hide_chain} without unloading atoms',f'conceal chain {hide_chain} but keep it loaded',f'turn off visibility of chain {hide_chain}',f'take chain {hide_chain} off screen while retaining its atoms',f'suppress the display of chain {hide_chain} without removing its data',f'keep chain {hide_chain} loaded but invisible'],
        'only':[f'show only chain {only_chain} without unloading other atoms',f'leave just chain {only_chain} visible',f'hide every chain except {only_chain}, retaining loaded atoms',f'limit displayed chains to {only_chain} without changing loaded membership',f'on screen keep chain {only_chain} alone while retaining all loaded atoms',f'conceal all other chains and display chain {only_chain}'],
        'playback':(['pause playback','stop the trajectory animation','hold playback paused','freeze the movie','keep trajectory animation stopped','leave the movie paused'] if pause else ['start playback','play the trajectory','resume the movie','let the animation run','start the trajectory movie','unpause playback']),
        'frame':[f'go to {frame_text}',f'display {frame_text}',f'move to saved {frame_text}',f'choose {frame_text}',f'position the trajectory at {frame_text}',f'jump directly to {frame_text}'],
        'speed':[f'set playback speed to {speed}',f'use trajectory speed {speed}',f'change the speed setting to {speed}',f'the playback-speed value should be {speed}',f'put the movie speed at {speed}',f'assign playback speed {speed}'],
        'loop':[f'turn looping {loopflag}',f'set trajectory looping {loopflag}',f'switch wraparound playback {loopflag}',f'put the playback loop setting {loopflag}',f'change movie looping to {loopflag}',('stop at the end rather than wrapping' if loopflag=='off' else 'wrap to the beginning at the end')],
        'direction':[f'set playback direction {direction}',f'use {direction} trajectory playback',f'change the movie direction to {direction}',f'the trajectory direction should be {direction}',f'choose {direction} as the playback direction',('move backwards through frames' if direction=='reverse' else 'advance forwards through frames')],
        'text':[f'turn interface text {textflag}',f'set on-screen viewer text {textflag}',f'switch UI labels and status text {textflag}',f'put textual interface visibility {textflag}',f'change the viewer writing to {textflag}',('show only molecular graphics, with all UI text hidden' if textflag=='off' else 'restore the viewer labels and status text')],
        'highlight':[f'add a {highlight_word} sphere highlight to residue {resid} of chain {highlight_chain}, preserving the base view',f'overlay residue {resid} in chain {highlight_chain} as {highlight_word} spheres',f'emphasise chain {highlight_chain} residue {resid} with {highlight_word} spheres on top of the molecule',f'mark residue {resid} of chain {highlight_chain} using a {highlight_word} sphere layer',f'keep the base drawing and superimpose {highlight_word} spheres on chain {highlight_chain} residue {resid}',f'create a {highlight_word} spherical overlay for residue {resid} in chain {highlight_chain}'],
        'chain_colour':[f'colour chain {colour_chain} {chain_word}',f'assign {chain_word} to chain {colour_chain} only',f'paint chain {colour_chain} with {chain_word}',f'the colour override for chain {colour_chain} should be {chain_word}',f'leave other chains alone and make chain {colour_chain} {chain_word}',f'use {chain_word} specifically for chain {colour_chain}'],
        'unknown':[f'hide chain {missing}',f'conceal chain {missing}, keeping its atoms loaded',f'make chain {missing} invisible',f'take chain {missing} out of the displayed view',f'do not show chain {missing}',f'leave the atoms of chain {missing} loaded but hide it'],
        'ambiguous':[f'colour one protein chain {ambiguous_word}, but I have not chosen which',f'paint an unspecified chain {ambiguous_word}',f'give a chain the colour {ambiguous_word}, with its identity still unspecified',f'make one of the protein chains {ambiguous_word} without a specified chain identifier',f'set {ambiguous_word} on a protein chain whose identity I have not provided',f'a protein chain needs {ambiguous_word}, but which chain has not been specified'],
    }
    choices=range(3) if split=='train' else [3] if split=='dev' else [4,5]
    order=list(signature);rng.shuffle(order)
    clauses=[phrases[key][rng.choice(list(choices))] for key in order]
    if split=='train':
        prefix=rng.choice(['','Please, ','For the current scene, ','In the viewer, ','I want you to ','Apply these changes: ','My requested edits are: ','Without other edits, '])
        request=prefix+'; '.join(clauses)+'.'
    elif split=='dev':request='The desired scene requires: '+', and '.join(clauses)+'.'
    else:request=rng.choice(["I'd like all of the following together: ",'Take care of every requested change: ','In one edit, '])+'; then '.join(clauses)+'.'
    negative='unknown' in signature or 'ambiguous' in signature
    plan=[command for key in order for command in commands[key]]
    if negative:plan=[]
    return dict(family='+'.join(signature),request=request,scene=previous.scene(left,right),
                actions=[dict(operation=k,text=text,commands=commands[k]) for k,text in zip(order,clauses)],
                requested_actions=len(signature),
                gold=dict(commands=plan,clarification=('Which available chain should I use?' if negative else '')))


def audit(record, names):
    """Check label values against the actual clause text, independently of rendering."""
    actions=record['actions'];available=record['scene']['chains']
    assert len(actions)==record['requested_actions']
    negative=any(a['operation'] in ('unknown','ambiguous') for a in actions)
    expected=[c for a in actions for c in a['commands']]
    assert record['gold']['commands']==([] if negative else expected)
    for action in actions:
        key,text,commands=action['operation'],action['text'],action['commands']
        assert text in record['request']
        if key in ('show','hide','only','ions','chain_colour','highlight','unknown'):
            match=re.search(r'\bchain ([A-Z])\b|\bexcept ([A-Z])\b|\bchains to ([A-Z])\b',text)
            assert match,(key,text)
            target=next(x for x in match.groups() if x)
            if key=='unknown':assert target not in available and not commands
            else:
                assert target in available
                command=commands[-1] if key=='only' else commands[0]
                if key=='chain_colour':assert shlex.split(command)[2]==target
                else:assert re.search(r'\bchainID '+re.escape(target)+r'\b',command),(text,command)
        if key=='ions':
            distance=re.search(r'(\d+(?:\.\d+)?)\s*(nm|Å|angstroms)',text)
            assert distance,text
            value=float(distance[1])*(10 if distance[2]=='nm' else 1)
            assert abs(float(shlex.split(commands[0])[1])-value)<1e-8
        if key=='frame':
            number=int(re.search(r'\bframe (\d+)\b',text)[1])
            wanted=number-1 if 'first as one' in text else number
            assert commands==[f'frame {wanted}'],(text,commands)
        if key in ('box','text','loop'):
            flag=re.search(r'(?<![-\w])(on|off)(?![-\w])',text)
            wanted=flag[1] if flag else 'off' if ('rather than wrapping' in text or 'hidden' in text) else 'on'
            assert commands==[key+' '+wanted],(text,commands)
        if key in ('ion_colour','chain_colour','highlight'):
            match=re.search(r'#[0-9A-F]{6}',text)
            colour=match[0] if match else next((value for name,value in names if re.search(r'\b'+name+r'\b',text)),None)
            assert colour and shlex.split(commands[-1])[-1]==colour,(text,commands)


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);args=p.parse_args()
    args.output.mkdir(parents=True,exist_ok=True)
    specs=families();names=named_colours();reference=previous.context();output={};all_requests=set()
    for split in ('train','dev','test'):
        records=[]
        for family_index,signature in enumerate(specs[split]):
            count=30 if split=='train' else 10
            for i in range(count):
                for nonce in range(10000):
                    record=row(split,signature,i,nonce,names)
                    normalized=re.sub(r'\s+',' ',record['request'].casefold()).strip()
                    if normalized not in all_requests:break
                else:raise AssertionError(('Cannot produce distinct request',split,signature,i))
                all_requests.add(normalized)
                record['id']=f'v2-{split}-{family_index:03d}-{i:02d}'
                audit(record,names)
                previous.language.validate_plan(record['gold'])
                assert len(record['gold']['commands'])<=12
                record['prompt']=previous.payload_messages(record,reference)
                record['completion']=[dict(role='assistant',content=json.dumps(record['gold'],separators=(',',':')))]
                records.append(record)
        if split=='train':random.Random(6729).shuffle(records)
        output[split]=records
    manifest=dict(seed=6729,provenance='Original deterministic synthetic clauses and command labels; no model-generated labels',
                  evaluation='Fresh disjoint operation-set compositions and split-specific clause wording; previous 60 cases are regression-only',
                  source_hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [Path(__file__),ROOT/'experiments/finetune_4b/data.py',ROOT/'src/natural_language.py',ROOT/'src/commands.rs',ROOT/'src/colours_data.rs']},splits={})
    for split,records in output.items():
        path=args.output/f'{split}.jsonl'
        path.write_text(''.join(json.dumps(r,ensure_ascii=False)+'\n' for r in records))
        manifest['splits'][split]=dict(rows=len(records),families=sorted({r['family'] for r in records}),
            sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
            requested_actions=dict(sorted(Counter(r['requested_actions'] for r in records).items())),
            clarification=sum(not r['gold']['commands'] for r in records))
    assert [len(output[s]) for s in ('train','dev','test')]==[7500,300,300]
    (args.output/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    (args.output/'reference.json').write_text(json.dumps(reference,indent=2)+'\n')
    print(json.dumps({s:{k:v for k,v in row.items() if k!='families'} for s,row in manifest['splits'].items()},indent=2))


if __name__=='__main__':main()
