#!/usr/bin/env python3
"""Create the glow comparison using actual headless viewer renders (Pillow, dev only)."""
import argparse
import json
import subprocess
import tempfile
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[1]
BACKGROUND = (18, 18, 18)
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--binary', required=True, type=Path)
parser.add_argument('--output', type=Path, default=ROOT / 'assets/showcase/glow.png')
args = parser.parse_args()
args.output.parent.mkdir(parents=True, exist_ok=True)
matte = dict(ambient=.5, diffuse=.5, specular=0, shininess=32, opacity=1, glow=0)
materials = [matte, dict(matte, ambient=.65, diffuse=.35, glow=.7)]
canvas = Image.new('RGB', (1600, 660), BACKGROUND)
draw = ImageDraw.Draw(canvas)
fonts = [Path('/System/Library/Fonts/Menlo.ttc'), Path('/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf')]
font = next((ImageFont.truetype(str(p), 24) for p in fonts if p.exists()), ImageFont.load_default())
with tempfile.TemporaryDirectory(prefix='trajcli-glow-') as temporary:
    folder = Path(temporary)
    for panel, (name, material) in enumerate(zip(['Matte', 'Neon · glow 0.70'], materials)):
        library = dict(version=1, active={target:material for target in ['protein','ligands','ions','surface']}, selected=['Matte']*4, helix_width=1, sheet_width=1, surface_spacing=2, custom={})
        config = folder / 'materials.json'
        config.write_text(json.dumps(library))
        image_path = folder / f'{panel}.png'
        command = [str(args.binary.resolve()),str(ROOT/'examples/1UBQ.pdb'),'--snapshot',str(image_path),'--snapshot-width','800','--snapshot-height','600','--mode','newcartoon','--quality','high','--materials',str(config),'--snapshot-hide-ligands','--snapshot-transparent','--no-box']
        for residue in range(1,77):
            command += ['--residue-color',f'A:{residue}=03EDF9']
        subprocess.run(command, cwd=ROOT, check=True, capture_output=True)
        rgba = Image.open(image_path).convert('RGBA')
        bg = Image.new('RGBA',rgba.size,(*BACKGROUND,255))
        bg.alpha_composite(rgba)
        canvas.paste(bg,(panel*800,60))
        draw.text((panel*800+30,22),name,font=font,fill='#f2ecff')
canvas.save(args.output,optimize=True)
manifest = dict(source='examples/1UBQ.pdb',source_id='1UBQ',representation='newcartoon',quality='high',colour='#03EDF9',background=list(BACKGROUND),materials=materials,render_size=[800,600],pbc_box=False,generated_by='scripts/build_glow_showcase.py',method='Two viewer-rendered transparent PNGs composited on a dark background; no molecular pixels are drawn by Pillow')
args.output.with_suffix('.json').write_text(json.dumps(manifest,indent=2)+'\n')
print(args.output)
