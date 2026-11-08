"""Rasterize our bundled geometric font into fixed 8x16 recording glyphs."""
from pathlib import Path
import struct
from fontTools.ttLib import TTFont
from fontTools.pens.pointInsidePen import PointInsidePen
root=Path(__file__).resolve().parents[1]
font=TTFont(root/'assets/fonts/ProteinViewGeometry-Regular.ttf')
glyphs=font.getGlyphSet();data=bytearray(b'PVGF\x01\x08\x10\x00')
for code,name in sorted(font.getBestCmap().items()):
 rows=[]
 for y in range(16):
  row=0
  for x in range(8):
   pen=PointInsidePen(glyphs,((x+.5)*75,900-(y+.5)*75),evenOdd=False)
   glyphs[name].draw(pen)
   if pen.getResult():row|=1<<x
  rows.append(row)
 data.extend(struct.pack('<I',code));data.extend(rows)
path=root/'assets/fonts/record-glyphs.bin';path.write_bytes(data)
print(f'{len(font.getBestCmap())} geometric glyphs; {len(data)} bytes')
