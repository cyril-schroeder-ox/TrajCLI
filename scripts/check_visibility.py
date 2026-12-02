#!/usr/bin/env python3
"""Check real Braille contrast and consistent published/rendered backgrounds."""
import argparse,hashlib,json,statistics,sys
from pathlib import Path
from PIL import Image
REPO=Path(__file__).resolve().parents[1]
sys.path.insert(0,str(REPO/'scripts'))
from build_showcase import TerminalCapture,rgb,BACKGROUND
from build_gallery_page import SECTIONS
p=argparse.ArgumentParser();p.add_argument('--binary',type=Path,required=True);p.add_argument('--report',type=Path);a=p.parse_args()
def luminance(c):
 v=[x/255 for x in c];v=[x/12.92 if x<=.04045 else ((x+.055)/1.055)**2.4 for x in v]
 return sum(x*y for x,y in zip(v,(.2126,.7152,.0722)))
def contrast(fg,bg):
 x,y=sorted((luminance(fg),luminance(bg)));return (y+.05)/(x+.05)
results=[]
for source,colour in [('1RNA.pdb','nucleotide'),('1UBQ.pdb','structure')]:
 s=TerminalCapture(a.binary,source,'braille',color=colour,python=sys.executable,columns=100,rows=36,extra=('--quality','low','--no-box'))
 try:
  s.pump(.2);values=[];backgrounds=set()
  for y in range(1,32):
   for x in range(1,99):
    c=s.screen.buffer[y][x]
    if len(c.data)==1 and 0x2801<=ord(c.data)<=0x28ff:
     fg=rgb(c.fg,(229,229,229));bg=rgb(c.bg,BACKGROUND);values.append(contrast(fg,bg));backgrounds.add(c.bg)
  assert values
  results.append(dict(source=source,cells=len(values),median_contrast=round(statistics.median(values),3),fraction_above_3=round(sum(v>=3 for v in values)/len(values),3),backgrounds=sorted(backgrounds)))
 finally:s.close()
images={}
for name in sorted({name for _,_,entries in SECTIONS for name,_ in entries}):
 with Image.open(REPO/'assets/showcase'/name) as image:
  for frame in {0, getattr(image,'n_frames',1)//2, getattr(image,'n_frames',1)-1}:
   image.seek(frame)
   images[f'{name}:{frame}']=list(image.convert('RGB').getpixel((0,0)))
failures=[]
for first,second in [('dna-braille.png','nucleotides.png'),('representations-terminal.png','representations.png')]:
 with Image.open(REPO/'assets/showcase'/first) as first_image, Image.open(REPO/'assets/showcase'/second) as second_image:
  if first_image.size!=second_image.size or first_image.width!=1280:failures.append(first+': comparison layouts differ')
for r in results:
 # Keep headroom above 3:1 for thin, anti-aliased dot glyphs.
 if r['median_contrast']<4:failures.append(r['source']+': median dot contrast below 4:1')
 if r['backgrounds']!=['121212']:failures.append(r['source']+': dot background is not explicit #121212')
if any(tuple(c)!=BACKGROUND for c in images.values()):failures.append('gallery dot/smooth backgrounds differ from #121212')
report=dict(binary=str(a.binary),binary_sha256=hashlib.sha256(a.binary.read_bytes()).hexdigest(),dot_contrast=results,gallery_backgrounds=images,failures=failures,status='failed' if failures else 'passed')
if a.report:a.report.write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps(report));raise SystemExit(bool(failures))
