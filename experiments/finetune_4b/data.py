"""Original synthetic SFT examples and a frozen compositional holdout.

No model generates labels. Test records are written separately from train/dev.
"""
import argparse
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import random
import re
import sys
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("trajcli_language", ROOT / "src/natural_language.py")
language = importlib.util.module_from_spec(spec)
spec.loader.exec_module(language)


def context():
    source = (ROOT / "src/commands.rs").read_text().split("pub const HELP:", 1)[1].split("\n];", 1)[0]
    commands = [(name, json.loads('"' + syntax + '"')) for name, syntax in
                re.findall(r'\(\s*"([^"]+)"\s*,\s*"((?:[^"\\]|\\.)*)"\s*,?\s*\)', source)]
    assert len(commands) == 78
    rust = (ROOT / "src/natural_language.rs").read_text()
    allowed = re.findall(r'"([^"]+)"', rust.split('const ALLOWED:', 1)[1].split('];', 1)[0])
    extra = re.findall(r'"([^"]+)"', rust.split('.chain([', 1)[1].split('])', 1)[0])
    keys = (ROOT / "src/command_settings.rs").read_text().split('pub const KEYS:', 1)[1].split('];', 1)[0]
    return dict(command_reference=[syntax for name, syntax in commands if name in allowed] + extra,
                setting_keys=re.findall(r'"([^"]+)"', keys))


def scene(left="A", right="B"):
    groups = [
        dict(label="Protein", expression="protein", count=8, loaded=8, visible=8),
        dict(label="Water", expression="water", count=3, loaded=0, visible=0),
        dict(label=f"Chain {left}", expression=f"chainID {left}", count=4, loaded=4, visible=4),
        dict(label=f"Chain {right}", expression=f"chainID {right}", count=4, loaded=4, visible=4),
    ]
    return json.loads(json.dumps(dict(
        atoms=8, loaded_atoms=8, chains=[left, right], groups=groups,
        groups_truncated=False, layers=[], frame=0, frames=16,
        playback=dict(speed=3, playing=False, stride=1), style="NewCartoon", color="Chain",
        computed_properties=[], materials=["Matte", "Translucent matte", "Soft matte", "Satin", "Glossy", "Neon", "Unlit"],
        selection_values=dict(chainID=[left, right, "I", "L", "W"], segid=[left, right, "I", "L", "W"],
                              element=["C", "Cl", "Mg", "Na", "O"], resname=["ALA", "NA", "CL", "MG", "HOH", "LIG"],
                              resid=[str(i) for i in range(1, 17)], name=["CA", "NA", "CL", "MG", "OW", "C1", "C2"])
    ), sort_keys=True))


def training_case(family, i, dev=False):
    """32 training task families; held-out combinations below are never used."""
    left, right = [("C", "D"), ("E", "F"), ("G", "H"), ("J", "K"), ("X", "Y")][i % 5]
    chain = right if i % 2 else left
    color = ["#22CCEE", "#E8B64C", "#CC77AA", "#88CC55"][i % 4]
    style = ["cartoon", "wireframe", "tube", "backbone"][i % 4]
    material = ["Neon", "Glossy", "Satin", "Matte"][i % 4]
    n = [2, 4, 6, 8, 10, 12][i % 6]
    cutoff = [3, 4, 5, 6, 7, 8][i % 6]
    axis = "xyz"[i % 3]
    on = "on" if i % 2 else "off"
    expression = f"chainID {chain}"
    pick = lambda train, valid: (valid if dev else train[i % len(train)])
    cases = [
        ("box", pick([f"Turn the cell outline {on}.", f"Set visibility of the periodic box to {on}."], f"The unit-cell border should be {on}."), [f"box {on}"]),
        ("projection", pick(["Choose orthographic projection.", "Change the camera to perspective."], "Set the camera projection to orthographic."), ["projection " + ("orthographic" if dev or i % 2 == 0 else "perspective")]),
        ("background", pick([f"Give the background the colour {color}.", f"Use {color} behind the molecule."], f"Replace the backdrop with {color}."), [f"background {color}"]),
        ("rotate", pick([f"Turn the view {n} degrees about {axis}.", f"Apply a {n}-degree rotation around the {axis} axis."], f"Rotate around {axis} by {n} degrees."), [f"rotate {axis} {n}"]),
        ("zoom", pick(["Magnify the scene twofold.", "Reduce the magnification to half."], "Make the view twice as large."), ["zoom " + ("2" if dev or i % 2 == 0 else "0.5")]),
        ("pan", f"Pan by {n} horizontally and 0 vertically.", [f"pan {n} 0"]),
        ("style", pick([f"Display the molecule as {style}.", f"Use {style} for the base molecular representation."], f"Switch the base style to {style}."), [f"style {style}"]),
        ("colour", pick(["Colour by hydrophobicity.", "Use element-based molecular colours."], "Apply the residue-charge colour scheme."), ["color " + ("charge" if dev else "hydrophobicity" if i % 2 == 0 else "element")]),
        ("material", f"Use {material} as the overall material.", [f"material '{material}'"]),
        ("ions", pick([f"Show ions closer than {cutoff} angstrom to chain {chain}.", f"Track ions within {cutoff/10:g} nm of chain {chain}."], f"Display monatomic ions up to {cutoff} Å from chain {chain}."), [f"ions {cutoff} '{expression}'"]),
        ("ion-material", f"Set the material of ion spheres to {material} without changing the protein.", [f"material apply ions '{material}'"]),
        ("ion-colour", f"Set the default colour for ion elements to {color}; retain specific overrides.", [f"entity ion '*' {color}"]),
        ("show", f"Make chain {chain} visible, keeping the other displayed chain.", [f"show '{expression}'"]),
        ("hide", f"Conceal chain {chain} but retain its loaded atoms.", [f"hide '{expression}'"]),
        ("only", f"Leave only chain {chain} visible without unloading atoms.", ["hide all", f"show '{expression}'"]),
        ("playback", "Start trajectory playback." if i % 2 else "Pause the trajectory.", ["play" if i % 2 else "pause"]),
        ("frame", f"Go to saved frame {n}, counting the first frame as one.", [f"frame {n-1}"]),
        ("speed", f"Set the playback speed to {min(n,10)}.", [f"speed {min(n,10)}"]),
        ("loop", f"Turn playback looping {on}.", [f"loop {on}"]),
        ("direction", "Set reverse playback direction." if i % 2 else "Set forward playback direction.", ["direction reverse" if i % 2 else "direction forward"]),
        ("text", f"Turn the viewer's interface text {on} while preserving the molecule.", [f"text {on}"]),
        ("highlight", f"Add a {color} sphere highlight for residue 2 in chain {left}, retaining the base view.", [f"layer add site spheres 'chainID {left} and resid 2'", f"layer color site {color}"]),
        ("chain-colour", f"Use {color} for chain {chain}.", [f"entity chain {chain} {color}"]),
        ("ion-style", f"Display ions within {cutoff} Å of chain {chain} using {material} and colour {color}.", [f"ions {cutoff} '{expression}'", f"material apply ions '{material}'", f"entity ion '*' {color}"]),
        ("projection-background", f"Use orthographic projection on a {color} background.", ["projection orthographic", f"background {color}"]),
        ("pause-frame", f"Pause and go to one-based frame {n}.", ["pause", f"frame {n-1}"]),
        ("rotate-pan", f"Rotate {n} degrees around {axis}, then pan horizontally by 2.", [f"rotate {axis} {n}", "pan 2 0"]),
        ("style-colour", f"Use {style} and colour the molecule by element.", [f"style {style}", "color element"]),
        ("visibility-box", f"Hide chain {chain} without unloading it, and turn the box outline off.", [f"hide '{expression}'", "box off"]),
        ("ions-background", f"Show ions within {cutoff} Å of chain {chain} and use background {color}.", [f"ions {cutoff} '{expression}'", f"background {color}"]),
        ("unknown", "Hide chain Z.", []),
        ("ambiguous", "Make it green.", []),
    ]
    name, prompt, commands = cases[family]
    # Dev uses independent templates for the single-template families too.
    if dev:
        prompt = "For the current scene: " + prompt + " Keep unrelated settings."
    clarification = ("Which available chain should be hidden?" if name == "unknown" else "Which molecular object should be coloured?") if not commands else ""
    return dict(id=f"{'dev' if dev else 'train'}-{family:02d}-{i:03d}", family=name,
                request=prompt, scene=scene(left, right), gold=dict(commands=commands, clarification=clarification))


def heldout_case(family, i):
    """New compositions, wording, identifiers and intermediate distances."""
    chain = "A" if i % 2 == 0 else "B"
    other = "B" if chain == "A" else "A"
    cutoff = [3.5, 4.5, 6.5, 7.5, 8.5, 9.5][i]
    color = ["#ED91C3", "#4FB8DA", "#BEA7F0", "#F2CA65", "#83D9B5", "#F3A38B"][i]
    frame = [3, 5, 7, 9, 11, 15][i]
    angle = [15, 25, 35, 45, 55, 65][i]
    style = ["tube", "wireframe", "cartoon"][i % 3]
    material = ["Neon", "Satin", "Glossy"][i % 3]
    common = f"ions {cutoff:g} 'chainID {chain}'"
    ion_style = [common, f"material apply ions {material}", f"entity ion '*' {color}"]
    cases = [
        ("ions-style-box", f"I want {color} ions with the {material} finish within {cutoff/10:g} nm of chain {chain}; remove the cell border too, leaving the protein alone.", ion_style + ["box off"]),
        ("projection-rotation-zoom", f"Use perspective, turn {angle} degrees around z, and enlarge the molecule by 1.5 times.", ["projection perspective", f"rotate z {angle}", "zoom 1.5"]),
        ("style-colour-background", f"Give me an element-coloured {style} view against {color}.", [f"style {style}", "color element", f"background {color}"]),
        ("visibility-frame-pause", f"Stop the movie at frame {frame} (first frame is 1), and take chain {chain} off screen without unloading it; keep chain {other}.", ["pause", f"frame {frame-1}", f"hide 'chainID {chain}'"]),
        ("highlight-frame-pause", f"At the paused one-based frame {frame}, mark residue 2 of chain A with {color} spheres on top of the current representation.", ["pause", f"frame {frame-1}", "layer add site spheres 'chainID A and resid 2'", f"layer color site {color}"]),
        ("speed-direction-loop", f"Use speed {i+2}, move backwards through the trajectory, and stop rather than wrap at the end.", [f"speed {i+2}", "direction reverse", "loop off"]),
        ("box-projection-text", ["I need an orthographic molecule-only view with the periodic-cell outline hidden.", "Remove the on-screen text and cell edges, and make the camera orthographic.", "Hide the cell border and all interface writing; keep an orthographic molecular view.", "Show just the molecule in orthographic projection, without the periodic box or UI text.", "Use orthographic projection and suppress both text and the unit-cell frame.", "Turn off the box outline and interface labels, then use an orthographic camera."][i], ["box off", "projection orthographic", "text off"]),
        ("ions-style-playback", f"Freeze playback and disable looping; show {material} ions in {color} no farther than {cutoff:g} Å from chain {chain}.", ["pause", "loop off", *ion_style]),
        ("chain-colour-background-projection", f"Make chain {chain} {color}, set the backdrop to #18242F and choose perspective; don't restyle other chains.", [f"entity chain {chain} {color}", "background #18242F", "projection perspective"]),
        ("unknown-compound", f"Magnify by a factor of {1.25+.25*i:g} and hide chain Q; I mean Q specifically, not {chain}.", []),
    ]
    name, prompt, commands = cases[family]
    return dict(id=f"test-{family:02d}-{i:02d}", family=name, request=prompt,
                scene=scene(), gold=dict(commands=commands, clarification="Which available chain should be hidden?" if not commands else ""))


def payload_messages(row, reference):
    collected = []
    def post(base, path, payload, timeout):
        if path == "/api/show":
            return {}
        collected.append(copy.deepcopy(payload["messages"]))
        return dict(done=True, message=dict(content='{"commands":["pause"],"clarification":""}'))
    request = dict(reference, prompt="pause", scene=row["scene"])
    with patch.object(language, "post", side_effect=post):
        language.translate(request)
    messages = collected[0]
    messages[-1]["content"] = row["request"]
    return messages


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    reference = context()
    train = [training_case(f, i) for f in range(32) for i in range(20)]
    dev = [training_case(f, 100+i, True) for f in range(32) for i in range(2)]
    test = [heldout_case(f, i) for f in range(10) for i in range(6)]
    # Deduplicate repeated linguistic forms across parameter combinations.
    def unique(rows):
        seen=set();result=[]
        for row in rows:
            key=(row["family"],row["request"],json.dumps(row["scene"]))
            if key not in seen:result.append(row);seen.add(key)
        return result
    train=unique(train);dev=unique(dev);test=unique(test)
    normalize=lambda s:re.sub(r"\s+"," ",s.casefold()).strip()
    assert not {normalize(r["request"]) for r in train+dev} & {normalize(r["request"]) for r in test}
    assert not {r["family"] for r in train+dev} & {r["family"] for r in test}
    random.Random(6729).shuffle(train)
    manifest=dict(seed=6729,provenance="Original synthetic labels, written as deterministic command templates; no external corpus or model-generated labels",
                  evaluation="Compositional-family holdout; shared primitive operations and supplied command syntax are intentional; test prompts are not training inputs",
                  source_hashes={str(p.relative_to(ROOT)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [ROOT/'src/natural_language.py',ROOT/'src/commands.rs',ROOT/'src/natural_language.rs',Path(__file__)]},splits={})
    for name, rows in [("train",train),("dev",dev),("test",test)]:
        path=args.output/(name+'.jsonl')
        with path.open('w') as output:
            for row in rows:
                language.validate_plan(row['gold'])
                row['prompt']=payload_messages(row,reference)
                row['completion']=[dict(role='assistant',content=json.dumps(row['gold'],separators=(',',':')))]
                output.write(json.dumps(row,ensure_ascii=False)+'\n')
        manifest['splits'][name]=dict(rows=len(rows),families=sorted({r['family'] for r in rows}),sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    (args.output/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
    (args.output/'reference.json').write_text(json.dumps(reference,indent=2)+'\n')
    print(json.dumps(manifest['splits'],indent=2))


if __name__ == '__main__':
    main()
