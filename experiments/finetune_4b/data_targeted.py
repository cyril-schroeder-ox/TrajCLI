"""Informal requests, explicit scope contrasts and independent compound holdouts.

Labels come from intent slots, never model output. Counts include parameter and
starting-state variations; they are not counts of independently written prompts.
"""
import argparse
from collections import Counter
import hashlib
import itertools
import json
from pathlib import Path
import random
import re
import shlex

import data as first
import data_overnight as previous

SEED = 512026
OPS = previous.OPS + ['unload_chain']
TRAIN_TEMPLATE_COUNT = 6
DEV_TEMPLATE_COUNT = 2


def named_colours():
    source = (first.ROOT/'src/colours_data.rs').read_text().split('pub const NAMED', 1)[-1]
    entries = re.findall(
        r'name:\s*"([^"]+)"\s*,\s*rgb:\s*\[\s*(\d+),\s*(\d+),\s*(\d+)\s*,?\s*\]',
        source,
    )
    aliases = []
    seen = set()

    def add(name, rgb):
        if (name, rgb) not in seen:
            aliases.append((name, rgb))
            seen.add((name, rgb))

    for name, *rgb in entries:
        value = '#'+''.join(f'{int(v):02X}' for v in rgb)
        if name.startswith('tab:'):
            continue
        add(name, value)
        for prefix in ('light', 'dark', 'pale', 'deep', 'medium', 'dim'):
            if name.startswith(prefix) and len(name) > len(prefix):
                add(prefix + ' ' + name[len(prefix):], value)
    assert len(entries) == 158
    return aliases


NAMED_COLOURS = named_colours()
NAMED_RGB = {rgb for _, rgb in NAMED_COLOURS}
COLOUR_OPERATIONS = {'chain_colour', 'two_colours', 'ion_colour', 'ion_bundle', 'layer_colour', 'highlight'}
STRESS_BUCKETS = {
    'compound_broad': {'target': 4, 'include': set(), 'exclude': {'unknown', 'ambiguous'}},
    'visibility_scope': {'target': 3, 'include': {'show', 'hide', 'only', 'unload_chain'}, 'exclude': {'unknown', 'ambiguous'}},
    'colour_aliases': {'target': 3, 'include': COLOUR_OPERATIONS, 'exclude': {'unknown', 'ambiguous'}},
    'ions_units': {'target': 3, 'include': {'ions', 'ion_bundle'}, 'exclude': {'unknown', 'ambiguous'}},
    'materials_layers': {'target': 3, 'include': {'material', 'ion_material', 'layer_colour', 'highlight'}, 'exclude': {'unknown', 'ambiguous'}},
    'clarifications': {'target': 3, 'include': {'unknown', 'ambiguous'}, 'exclude': set()},
    'layer_ion_highlight': {
        'target': 4,
        'require_all': {'highlight', 'layer_colour'},
        'include': {'ion_colour', 'ion_material', 'material', 'colour', 'two_colours'},
        'exclude': {'unknown', 'ambiguous', 'show', 'hide', 'only', 'unload_chain', 'ion_bundle'},
    },
}


def targeted_signatures(count, anchors, choices, seed, *, label):
    """Return exact anchors first, then fresh valid families around them."""
    rng = random.Random(seed)
    chosen = []
    seen = set()

    def add(signature):
        signature = tuple(sorted(signature))
        if signature not in seen and valid(signature):
            seen.add(signature)
            chosen.append(signature)

    for anchor in anchors:
        add(anchor)
        if len(chosen) >= count:
            return chosen[:count]

    attempts = 0
    while len(chosen) < count:
        attempts += 1
        assert attempts < 100000, f'Could not fill {label} training families'
        required = set(rng.choice(anchors))
        pool = [op for op in choices if op not in required]
        depth = rng.randrange(max(3, len(required)), 7)
        add(required | set(rng.sample(pool, depth - len(required))))
    return chosen


def colour_confusion_signatures(count=80):
    """Training-only families from the large-eval layer/ion/highlight failures."""
    anchors = [
        {'highlight', 'layer_colour', 'ion_colour'},
        {'highlight', 'layer_colour', 'ion_material'},
        {'highlight', 'layer_colour', 'colour'},
        {'highlight', 'layer_colour', 'two_colours'},
        {'highlight', 'layer_colour', 'material', 'ion_colour'},
        {'highlight', 'layer_colour', 'ion_material', 'colour'},
    ]
    choices = [op for op in OPS if op not in {'unknown', 'ambiguous', 'show', 'hide', 'only', 'unload_chain', 'ion_bundle'}]
    return targeted_signatures(count, anchors, choices, SEED + 17401, label='colour-confusion')


OLD_REGRESSION_ANCHORS = [
    {'box', 'ions', 'ion_material', 'ion_colour'},
    {'direction', 'loop', 'speed'},
    {'colour', 'hide'},
    {'highlight', 'ion_colour'},
    {'direction', 'ions', 'projection'},
    {'hide', 'loop', 'playback'},
    {'background', 'frame', 'hide', 'material', 'playback', 'rotate'},
    {'direction', 'hide', 'ions', 'loop'},
    {'direction', 'ions', 'only', 'rotate'},
    {'box', 'direction', 'hide', 'material', 'playback', 'zoom'},
    {'chain_colour', 'frame', 'ion_colour', 'pan', 'playback'},
    {'box', 'chain_colour', 'frame', 'loop', 'pan'},
    {'only'},
    {'loop', 'only'},
    {'colour', 'ion_colour', 'only'},
    {'box', 'direction', 'frame', 'ion_colour', 'only', 'projection'},
    {'ion_material', 'relative_frame', 'two_colours'},
    {'only', 'pan', 'relative_frame', 'text'},
    {'chain_colour', 'colour', 'highlight', 'style', 'zoom'},
    {'ion_colour', 'ion_material', 'projection', 'relative_frame', 'relative_speed'},
    {'chain_colour', 'ion_colour', 'pan', 'playback', 'relative_frame', 'rotate'},
]


def old_regression_signatures(count=120):
    """Training-only families mined from v6 regressions on old held-out panels."""
    choices = [op for op in OPS if op not in {'unknown', 'ambiguous', 'unload_chain'}]
    return targeted_signatures(count, OLD_REGRESSION_ANCHORS, choices, SEED + 29011, label='old-regression')


def chain_target(command):
    words = shlex.split(command)
    return re.search(r'chainID (\S+)', words[-1])[1]


def idempotent_visibility_or_toggle(row):
    hidden = {chain_target(command) for command in row.get('initial_commands', []) if command.startswith('hide ')}
    box = next((command.split()[1] == 'on' for command in reversed(row.get('initial_commands', [])) if command.startswith('box ')), True)
    loop = next((command.split()[1] == 'on' for command in reversed(row.get('initial_commands', [])) if command.startswith('loop ')), True)
    text = True
    for action in row['actions']:
        key = action['operation']
        command = action['commands'][0] if action['commands'] else ''
        if key == 'show' and chain_target(command) not in hidden:
            return True
        if key == 'hide' and chain_target(command) in hidden:
            return True
        if key == 'box' and command == f"box {'on' if box else 'off'}":
            return True
        if key == 'loop' and command == f"loop {'on' if loop else 'off'}":
            return True
        if key == 'text' and command == f"text {'on' if text else 'off'}":
            return True
    return False


def valid(signature):
    if 'unload_chain' in signature and set(signature) & {'show', 'hide', 'only', 'highlight', 'chain_colour', 'two_colours', 'ion_bundle'}:
        return False
    if 'show' in signature and set(signature) & {'highlight', 'layer_colour'}:
        return False
    return previous.valid(tuple('hide' if key == 'unload_chain' else key for key in signature))


def specifications(train_families=1000, holdout_families=60, colour_families=80, old_regression_families=120):
    rng = random.Random(SEED)
    used = set(previous.second.OLD)
    for bank in (previous.second.families(), previous.specifications()):
        for rows in bank.values():
            used.update(tuple(sorted(s)) for s in rows if len(s) > 1)
    result = {split: [] for split in ('dev', 'test', 'train')}
    for split in ('dev', 'test', 'train'):
        if split == 'train':
            result[split].extend((op,) for op in OPS)
            for signature in old_regression_signatures(old_regression_families):
                if signature not in result[split]:
                    used.add(signature)
                    result[split].append(signature)
            for signature in colour_confusion_signatures(colour_families):
                if signature not in used:
                    used.add(signature)
                    result[split].append(signature)
        size = train_families if split == 'train' else holdout_families
        attempts = 0
        while len(result[split]) < size:
            attempts += 1
            assert attempts < 1000000, 'Requested more disjoint compositions than available'
            depth = rng.randrange(2, 7)
            anchor = rng.choice(['only', 'chain_colour', 'ion_bundle', 'relative_frame', 'show',
                      'hide', 'two_colours', 'unload_chain', 'layer_colour', 'relative_speed',
                      'unknown', 'ambiguous'])
            others = [op for op in OPS if op not in (anchor, 'unknown', 'ambiguous')]
            signature = tuple(sorted([anchor] + rng.sample(others, depth - 1)))
            if signature not in used and valid(signature):
                used.add(signature)
                result[split].append(signature)
    return result




def stress_specifications(families_per_bucket=20, base=None):
    """Deterministic, stratified evaluation-only composition buckets."""
    rng = random.Random(SEED + 9301)
    used = set()
    if base is not None:
        for rows in base.values():
            used.update(rows)
    buckets = {}
    for bucket, rule in STRESS_BUCKETS.items():
        chosen = []
        attempts = 0
        while len(chosen) < families_per_bucket:
            attempts += 1
            assert attempts < 1000000, f'Could not fill stress bucket {bucket}'
            required = set(rule.get('require_all', ()))
            if rule['include']:
                required.add(rng.choice(sorted(rule['include'])))
            candidates = [op for op in OPS if op not in required and op not in rule['exclude']]
            depth = rng.randrange(max(rule['target'], len(required), 2), 7)
            signature = tuple(sorted(required | set(rng.sample(candidates, depth - len(required)))))
            if signature not in used and set(signature) >= set(rule.get('require_all', ())) and valid(signature):
                used.add(signature)
                chosen.append(signature)
        buckets[bucket] = chosen
    return buckets

def wording(key, commands, scene, rng, split):
    words = [shlex.split(c) for c in commands]
    last = words[-1] if words else []
    value = last[-1] if last else ''
    def colour(code):
        aliases = [name for name, rgb in NAMED_COLOURS if rgb == code]
        return rng.choice(aliases) if aliases and rng.random() < .8 else code
    if key in ('chain_colour', 'ion_colour', 'highlight', 'layer_colour'):
        value = colour(value)
    chain = lambda text: re.search(r'chainID (\S+)', text)[1]
    target = chain(last[-1]) if key in ('show', 'hide', 'only', 'unload_chain') else ''
    if key == 'chain_colour':
        target = last[2]
        bank = [f'chain {target} {value}', f'paint chain {target} {value}', f'{target} should be {value}',
                f'change chain {target} colour to {value}', f'{value} for chain {target}', f'colour {target} {value}',
                f'make {target} {value}', f'can you recolour chain {target} to {value}',
                f'put {value} on chain {target}', f'give chain {target} {value}']
    elif key == 'only':
        bank = [f'just chain {target}', f'only show {target}', f'hide everything except chain {target}',
                f'chain {target} only', f'show me just {target}', f'keep only {target} visible',
                f'nothing on screen but chain {target}', f'can you isolate chain {target}',
                f'just want chain {target} showing', f'leave chain {target} up by itself']
    elif key == 'show':
        bank = [f'show chain {target} too', f'bring {target} back', f'let me see {target} as well',
                f'unhide chain {target}', f'put {target} back on screen', f'chain {target} visible please',
                f'reveal {target}', f'show chain {target}', f'i need chain {target} showing',
                f'put {target} back in the picture']
    elif key == 'hide':
        bank = [f'hide chain {target}', f'get {target} off screen', f'dont show chain {target}',
                f'hide {target} for now', f'chain {target} invisible please', f'take chain {target} out of the picture',
                f'make {target} disappear', f'can you turn chain {target} off',
                f'i dont want to see {target}', f'remove {target} from the view']
    elif key == 'unload_chain':
        bank = [f'unload chain {target}', f'remove {target} from loaded atoms', f'unload {target} from the model',
                f'drop chain {target} from the loaded selection', f'stop loading chain {target}', f'get chain {target} out of memory',
                f'chain {target} should be unloaded', f'remove the loaded atoms of chain {target}',
                f'please unload {target}', f'discard chain {target} from the loaded set']
    elif key in ('ions', 'ion_bundle'):
        distance = float(words[0][1]); target = chain(words[0][2])
        distance = f'{distance/10:g} nm' if rng.random() < .5 else f'{distance:g} ang'
        details = f' {colour(words[2][-1])} {words[1][-1]}' if key == 'ion_bundle' else ''
        bank = [f'ions near {target} {distance}{details}', f'show ions {distance} from chain {target}{details}',
                f'ions within {distance} of {target}{details}', f'highlight ions around {target} within {distance}{details}',
                f'{target} nearby ions cutoff {distance}{details}', f'gimme ions close to chain {target} radius {distance}{details}',
                f'any ions within {distance} of chain {target}{details}', f'highlight the ions near {target} radius {distance}{details}',
                f'i want ions {distance} round chain {target}{details}', f'put ions on within {distance} of {target}{details}']
    elif key == 'two_colours':
        a, b = [list(w) for w in words]
        a[-1], b[-1] = colour(a[-1]), colour(b[-1])
        bank = [f'{a[2]} {a[-1]} and {b[2]} {b[-1]} pls', f'paint {a[2]} {a[-1]} paint {b[2]} {b[-1]}',
                f'chain {a[2]} gets {a[-1]} chain {b[2]} gets {b[-1]}', f'{a[-1]} for {a[2]} {b[-1]} for {b[2]}',
                f'make {a[2]} {a[-1]} and {b[2]} {b[-1]}', f'can u colour {a[2]} {a[-1]} and {b[2]} {b[-1]}',
                f'just colours {a[2]} {a[-1]} {b[2]} {b[-1]}', f'two colour tweaks chain {a[2]} {a[-1]} chain {b[2]} {b[-1]}',
                f'put {a[-1]} on {a[2]} then {b[-1]} on {b[2]}', f'{b[2]} wants {b[-1]} and {a[2]} wants {a[-1]} keep both where they are']
    elif key == 'relative_frame':
        delta = int(value) - scene['frame']; amount = abs(delta)
        direction = 'forward' if delta > 0 else 'back'
        frames = 'frame' if amount == 1 else 'frames'
        snapshots = 'snapshot' if amount == 1 else 'snapshots'
        bank = [f'{amount} {frames} {direction}', f'go {direction} {amount} {frames}', f'step {direction} by {amount}',
                f'skip {direction} {amount}', f'move {amount} {frames} {direction}', f'{direction} another {amount} {frames}',
                f'rewind {amount}' if direction == 'back' else f'advance {amount}',
                f'{amount} {snapshots} {direction}', f'jump {direction} by {amount} {frames}',
                f'move {direction} by {amount} {frames}']
    elif key == 'relative_speed':
        bank = ['double the playback speed', 'double movie speed', 'play it 2x as fast', 'speed times 2',
                'make playback twice as quick', 'current movie speed x2', 'speed this up 2x',
                'twice as fast please', 'take this playback speed and double it', 'use two times the speed we have now']
    elif key == 'last_frame':
        bank = ['last frame', 'jump to the end', 'final snapshot', 'show the last frame',
                'go to the final frame', 'put it on the final frame', 'end of the trajectory',
                'take me to the final snapshot', 'i want the last available frame', 'lets see the trajectorys last frame']
    elif key == 'layer_colour':
        bank = [f'marker {value}', f'paint marker {value}', f'colour the marker {value}',
                f'marker layer colour {value}', f'make the marker {value}', f'can you make marker {value}',
                f'put {value} on marker', f'change marker to {value}',
                f'the marker thats there should be {value}', f'keep marker but use {value} for it']
    elif key in ('box', 'text', 'loop'):
        noun = {'box': 'box outline', 'text': 'ui text', 'loop': 'looping'}[key]
        if key == 'loop':
            bank = ([f'stop rather than wrap at the end', f'dont wrap at the end', f'loop off', f'turn looping off', f'no looping', f'play once then stop', f'no wraparound', f'keep it from looping', f'looping should be off', f'play to the end and stop']
                    if value == 'off' else
                    [f'wrap to the beginning at the end', f'loop on', f'turn looping on', f'keep looping', f'wrap around', f'repeat playback', f'wrap when it reaches the end', f'keep wrapping playback', f'looping should be on', f'repeat at the end'])
        else:
            bank = [f'{noun} {value}', f'turn {noun} {value}', f'{noun} {value} pls', f'{noun} needs to be {value}',
                    f'switch {noun} {value}', f'i want {noun} {value}', f'flip {noun} {value} please',
                    f'lets have {noun} {value}', f'set {noun} {value} for me', f'{noun} should be {value}']
    elif key == 'projection':
        bank = [f'{value}', f'camera {value}', f'go {value}', f'projection {value}', f'make the view {value}',
                f'use {value}', f'{value} camera please', f'lets see it in {value}',
                f'i want the {value} projection', f'switch this view over to {value}']
    elif key == 'background':
        bank = [f'bg {value}', f'background {value} pls', f'backdrop {value}', f'make the background {value}', f'{value} behind everything',
                f'can u set bg {value}', f'canvas {value}', f'put {value} in the background', f'i want {value} as the backdrop', f'use {value} for the empty space']
    elif key == 'rotate':
        axis, angle = last[1:]
        bank = [f'rotate {axis} {angle} deg', f'turn {angle} deg around {axis}', f'{angle} degrees on {axis}', f'rotate by {angle} round {axis}',
                f'{axis} rotation {angle}', f'can u turn it {angle} degrees about {axis}', f'spin view {angle} deg on {axis}',
                f'give it {angle} degrees round {axis}', f'camera turn {axis} {angle} degrees', f'lets rotate {angle} degrees round the {axis} axis']
    elif key == 'zoom':
        bank = [f'zoom {value}x', f'{value} times the zoom', f'zoom by {value}', f'magnification x{value}', f'scale zoom by {value}',
                f'can u zoom {value} times', f'zoom times {value} pls', f'lets multiply zoom by {value}', f'make magnification {value} times this', f'take current zoom times {value}']
    elif key == 'pan':
        x, y = last[1:]
        bank = [f'pan {x} {y}', f'move view x {x} y {y}', f'pan by {x} and {y}', f'shift view {x} horizontal {y} vertical',
                f'camera pan x={x} y={y}', f'can u pan {x} horizontally {y} vertically', f'add pan {x} {y}', f'pan offset ({x} {y}) pls',
                f'shift the camera by x {x} and y {y}', f'lets move the view {x} across and {y} vertically']
    elif key == 'style':
        bank = [f'{value} view pls', f'draw protein as {value}', f'base style {value}', f'make the molecule {value}', f'use {value} representation',
                f'can u switch protein to {value}', f'{value} for the base molecule', f'lets use the {value} style', f'i want the base view drawn as {value}', f'swap underlying representation to {value}']
    elif key == 'colour':
        bank = [f'colour by {value}', f'{value} colouring pls', f'color scheme {value}', f'molecular colours from {value}', f'use {value} colours',
                f'can u colour it by {value}', f'{value} for the colour scheme', f'lets use {value} coloring', f'base colours should reflect {value}', f'i want molecular colouring based on {value}']
    elif key in ('material', 'ion_material'):
        noun = 'ions' if key == 'ion_material' else 'everything'
        bank = [f'{noun} material {value}', f'{value} finish on {noun}', f'give {noun} {value}', f'{noun} in {value} pls',
                f'use {value} material for {noun}', f'can u put {value} on {noun}', f'just change {noun} finish to {value}',
                f'lets make {noun} use {value}', f'i want {value} as the material for {noun}', f'swap the finish of {noun} to {value}']
        if key == 'ion_material':
            bank = [f'ions with the {value} finish', f'{value} ions', f'{value} material on the ion overlay', f'nearby ions in {value}', f'give the ions {value} only', f'ion spheres should use {value}'] + bank
    elif key == 'ion_colour':
        bank = [f'ions {value}', f'paint ions {value}', f'ion colour {value}', f'{value} for all ions pls', f'make ion spheres {value}',
                f'can u colour ions {value}', f'just recolour ions {value}', f'lets have {value} ions', f'i want ions to be {value}', f'use {value} on ion spheres leave protein alone']
    elif key == 'frame':
        number = int(value) + 1
        bank = [f'zero based frame {value}', f'position the trajectory at zero-based frame {value}',
                f'frame {number}, counting the first as one', f'jump directly to frame {number}, counting the first as one',
                f'go to frame {number}', f'show frame {number}', f'frame {number}',
                f'jump to snapshot {number}', f'put it on frame {number}', f'trajectory frame {number}']
    elif key == 'speed':
        bank = [f'speed {value}', f'movie speed {value} pls', f'playback speed to {value}', f'use speed {value}', f'make speed setting {value}',
                f'can u set playback speed {value}', f'{value} on the speed setting', f'lets change speed to {value}', f'i want trajectory speed {value}', f'put movie speed at {value}']
    elif key == 'direction':
        bank = ([f'move backwards through frames', f'choose reverse as the playback direction'] if value == 'reverse' else [f'advance forwards through frames', f'choose forward as the playback direction'])
        bank += [f'playback direction {value}', f'movie direction {value}', f'direction {value} pls', f'frame order {value}', f'use {value} direction',
                 f'can u set direction {value}', f'change direction to {value}', f'lets use {value} direction']
    elif key == 'playback':
        bank = ['pause', 'stop the movie', 'freeze playback', 'hold this frame', 'pause it pls', 'can u stop playback',
                'keep it paused', 'lets stop the animation', 'i want the movie paused here', 'hold on this frame stop playing']
    elif key == 'highlight':
        target = chain(words[0][-1]); resid = re.search(r'resid (\d+)', words[0][-1])[1]
        bank = [f'highlight {target} residue {resid} {value} spheres', f'{value} spheres on chain {target} res {resid}',
                f'mark residue {resid} in {target} with {value} spheres', f'add {value} sphere overlay {target} residue {resid}',
                f'chain {target} res {resid} {value} sphere highlight pls', f'can u highlight residue {resid} on {target} {value} spheres',
                f'just add {value} spheres over {target} residue {resid}', f'lets mark {target} res {resid} as {value} spheres',
                f'i want a {value} sphere highlight on chain {target} residue {resid}', f'keep this view and overlay {value} spheres at {target} residue {resid}']
    elif key == 'unknown':
        missing = rng.choice([c for c in 'QRSTUVWXYZ' if c not in scene['selection_values']['chainID']])
        bank = [f'hide chain {missing}', f'only show {missing}', f'paint chain {missing} pink',
                f'show chain {missing}', f'bring chain {missing} back', f'just chain {missing} on screen',
                f'use {missing} as the only visible chain', f'make {missing} visible',
                f'i want {missing} coloured blue', f'take chain {missing} off screen']
    elif key == 'ambiguous':
        bank = ['colour one of the chains pink', 'ions near a chain please', 'change the material', 'highlight some residues',
                'make a chain red', 'can u highlight nearby ions', 'one chain should be green', 'lets change a chain colour',
                'i want ions near the molecule but havent picked a distance', 'give a chain another colour havent chosen which']
    else:
        raise AssertionError(key)
    if split == 'train':
        choices = bank[:TRAIN_TEMPLATE_COUNT]
    elif split == 'dev':
        choices = bank[TRAIN_TEMPLATE_COUNT:TRAIN_TEMPLATE_COUNT + DEV_TEMPLATE_COUNT]
    else:
        choices = bank[TRAIN_TEMPLATE_COUNT + DEV_TEMPLATE_COUNT:]
    assert choices
    return rng.choice(choices)


def inject_named_colours(action, rng, colour=None):
    if action['operation'] not in COLOUR_OPERATIONS:
        return
    if colour is None:
        if rng.random() < .45:
            return
        colour = rng.choice(sorted(NAMED_RGB))
    commands = []
    for command in action['commands']:
        if re.search(r'#[0-9A-Fa-f]{6}\b', command):
            command = re.sub(r'#[0-9A-Fa-f]{6}\b', colour, command, count=1)
        commands.append(command)
    action['commands'] = commands


def informal(text, rng):
    """Only alter language; never change distances, signs, colours or identifiers."""
    case = rng.random()
    if case < .40: text = text.lower()
    elif case < .42: text = text.upper()
    elif case < .50: text = ' '.join(w.capitalize() if rng.random() < .3 else w for w in text.split())
    if rng.random() < .35:
        text = re.sub(r'(?<!\d)[,;.!?](?!\d)', '', text)
    if rng.random() < .08:
        typos = {'the': 'teh', 'please': 'pls', 'colour': 'colur', 'color': 'colr', 'within': 'wihtin', 'background': 'backgroud', 'chain': 'cahin'}
        text = re.sub(r'\b\w+\b', lambda m: typos.get(m[0].lower(), m[0]) if rng.random() < .18 else m[0], text)
    return re.sub(r'\s+', ' ', text).strip()


def join_request(parts, rng):
    parts = list(parts)
    if not parts:
        return ''
    rng.shuffle(parts)
    if len(parts) == 1:
        text = parts[0]
    elif len(parts) == 2:
        text = rng.choice([
            f'{parts[0]} and {parts[1]}',
            f'{parts[0]}; {parts[1]}',
            f'{parts[0]}, also {parts[1]}',
        ])
    else:
        glue = rng.choice([', ', '; ', '. '])
        text = glue.join(parts[:-1]) + rng.choice([', and ', '; also ', '. also ']) + parts[-1]
    if rng.random() < .18:
        text = rng.choice(['please ', 'ok ', 'hey ', '']) + text
    return text


def make_row(split, signature, index, nonce=0, names=None, forced_colour=None):
    names = names or previous.second.named_colours()
    mapped = tuple('hide' if op == 'unload_chain' else op for op in signature)
    for attempt in range(200):
        row = previous.make_row(split, mapped, index, nonce + 520000 + attempt * 1000, names)
        if not idempotent_visibility_or_toggle(row):
            break
    else:
        raise AssertionError(f'Could not avoid idempotent setup for {split} {signature}')
    rng = random.Random(f'targeted:{split}:{signature}:{index}:{nonce}')
    for action in row['actions']:
        if 'unload_chain' in signature and action['operation'] == 'hide':
            action['operation'] = 'unload_chain'
            action['commands'] = [c.replace('hide ', 'remove ', 1) for c in action['commands']]
        inject_named_colours(action, rng, forced_colour)
        action['text'] = wording(action['operation'], action['commands'], row['scene'], rng, split)
    text = join_request([a['text'] for a in row['actions']], rng)
    row['request'] = informal(text, rng)
    row['family'] = '+'.join(signature)
    if row['gold']['commands']:
        row['gold']['commands'] = [c for a in row['actions'] for c in a['commands']]
    first.language.validate_plan(row['gold'])
    first.language.validate_commands(row['gold'], dict(prompt=row['request'], scene=row['scene']))
    # Surface variation must preserve literal numerical and colour slots.
    literals = lambda s: re.findall(r'#[0-9a-f]{6}\b|(?<!\w)-?\d+(?:\.\d+)?(?!\w)', s, re.I)
    assert [s.lower() for s in literals(text)] == [s.lower() for s in literals(row['request'])]
    return row


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--output', type=Path, required=True)
    p.add_argument('--train-families', type=int, default=1000)
    p.add_argument('--variants', type=int, default=100)
    p.add_argument('--holdout-families', type=int, default=60)
    p.add_argument('--colour-families', type=int, default=80,
                   help='extra training families focused on highlight/layer/ion colour confusions')
    p.add_argument('--old-regression-families', type=int, default=120,
                   help='extra training families focused on v6 regressions on old held-out panels')
    p.add_argument('--stress-families', type=int, default=20,
                   help='families per stratified large-eval bucket; use 0 to skip stress files')
    p.add_argument('--stress-variants', type=int, default=20)
    args = p.parse_args()
    assert args.train_families >= len(OPS) + args.colour_families + args.old_regression_families and args.variants > 0 and args.holdout_families > 0
    assert args.stress_families >= 0 and args.stress_variants > 0
    args.output.mkdir(parents=True, exist_ok=True)
    previous.SCENES.update(json.loads((first.ROOT/'experiments/finetune_4b/fixtures/scene-templates.json').read_text()))
    reference = first.context(); names = named_colours()
    specs = specifications(args.train_families, args.holdout_families, args.colour_families, args.old_regression_families)
    manifest = dict(seed=SEED, provenance='Deterministic intent labels and manually written informal phrase banks; no model-generated labels',
                    limitations='Synthetic two-chain scenes; parameter/state variants are not independent linguistic templates. Shared primitive semantics; disjoint compound families and split-specific clause wording.',
                    training_templates_per_operation=TRAIN_TEMPLATE_COUNT, heldout_templates_per_operation=DEV_TEMPLATE_COUNT,
                    targeted_colour_families=args.colour_families,
                    targeted_old_regression_families=args.old_regression_families,
                    source_sha256={p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in [Path(__file__), Path(previous.__file__), first.ROOT/'src/natural_language.py']}, splits={})
    other_requests = set()
    colour_sequence = itertools.cycle(sorted(NAMED_RGB))
    def write_rows(split, signatures, variants, mode):
        counts = Counter(); actions = Counter(); seen = set(); requests = set()
        path = args.output/f'{split}.jsonl'
        rows = []
        with path.open('w') as output:
            for fi, signature in enumerate(signatures):
                for i in range(variants):
                    forced_colour = None
                    if split == 'train' and set(signature) & COLOUR_OPERATIONS:
                        forced_colour = next(colour_sequence)
                    for nonce in range(1000):
                        row = make_row('test' if mode != 'primary' else split, signature, i, nonce, names, forced_colour)
                        key = json.dumps([row['request'].casefold(), row['scene'], row['gold']], sort_keys=True)
                        fingerprint = hashlib.sha256(key.encode()).hexdigest()
                        normalized = re.sub(r'\s+', ' ', row['request'].casefold()).strip()
                        if fingerprint not in seen and normalized not in other_requests:
                            break
                    else:
                        raise AssertionError(('duplicate pair', split, signature, i))
                    seen.add(fingerprint); requests.add(normalized)
                    row['id'] = f'v4-{split}-{fi:04d}-{i:03d}'
                    row['bucket'] = mode
                    row['prompt'] = first.payload_messages(row, reference)
                    row['completion'] = [dict(role='assistant', content=json.dumps(row['gold'], separators=(',', ':')))]
                    line = json.dumps(row, ensure_ascii=False, separators=(',', ':'))+'\n'
                    output.write(line); rows.append(line)
                    counts['rows'] += 1
                    counts['clarification'] += not bool(row['gold']['commands'])
                    actions[len(signature)] += 1
                if mode == 'primary' and (fi + 1) % 50 == 0:
                    print(json.dumps(dict(split=split, families=fi+1, rows=counts['rows'])), flush=True)
        manifest['splits'][split] = dict(counts, sha256=hashlib.file_digest(path.open('rb'), 'sha256').hexdigest(),
                                         unique_normalized_requests=len(requests),
                                         families=['+'.join(s) for s in signatures], requested_actions=dict(actions))
        other_requests.update(requests)
        return rows

    for split in ('dev', 'test', 'train'):
        write_rows(split, specs[split], args.variants if split == 'train' else 10, 'primary')
    if args.stress_families:
        stress = stress_specifications(args.stress_families, specs)
        large_eval = []
        for bucket, signatures in stress.items():
            rows = write_rows(f'stress_{bucket}', signatures, args.stress_variants, bucket)
            large_eval.extend(rows)
        path = args.output/'large_eval.jsonl'
        path.write_text(''.join(large_eval))
        manifest['splits']['large_eval'] = dict(
            rows=len(large_eval),
            sha256=hashlib.file_digest(path.open('rb'), 'sha256').hexdigest(),
            unique_normalized_requests=len({json.loads(line)['request'].casefold() for line in large_eval}),
            families=[family for signatures in stress.values() for family in ['+'.join(s) for s in signatures]],
            buckets={bucket: len(signatures) * args.stress_variants for bucket, signatures in stress.items()},
        )
    (args.output/'manifest.json').write_text(json.dumps(manifest, indent=2)+'\n')
    (args.output/'reference.json').write_text(json.dumps(reference, indent=2)+'\n')
    print(json.dumps({s:{k:v for k,v in d.items() if k!='families'} for s,d in manifest['splits'].items()}, indent=2))


if __name__ == '__main__': main()
