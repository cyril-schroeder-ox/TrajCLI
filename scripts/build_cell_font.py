"""Construct every glyph from circles and rectangles; no source font is loaded."""
from pathlib import Path
import json,re
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont
root=Path(__file__).resolve().parents[1];out=root/'outputs';out.mkdir(exist_ok=True)
W=600;ASC=900;DESC=-300;H=ASC-DESC
# CoreText rounds -300/1000 to slightly beyond -3 px at 10 pt.
# A one-unit metric inset keeps Terminal from rounding that to four pixels.
METRIC_DESC=-299
patterns={
'A':['01110','10001','10001','11111','10001','10001','10001'],
'B':['11110','10001','10001','11110','10001','10001','11110'],
'C':['01111','10000','10000','10000','10000','10000','01111'],
'D':['11110','10001','10001','10001','10001','10001','11110'],
'E':['11111','10000','10000','11110','10000','10000','11111'],
'F':['11111','10000','10000','11110','10000','10000','10000'],
'G':['01111','10000','10000','10111','10001','10001','01111'],
'H':['10001','10001','10001','11111','10001','10001','10001'],
'I':['11111','00100','00100','00100','00100','00100','11111'],
'J':['00111','00010','00010','00010','00010','10010','01100'],
'K':['10001','10010','10100','11000','10100','10010','10001'],
'L':['10000','10000','10000','10000','10000','10000','11111'],
'M':['10001','11011','10101','10101','10001','10001','10001'],
'N':['10001','11001','10101','10011','10001','10001','10001'],
'O':['01110','10001','10001','10001','10001','10001','01110'],
'P':['11110','10001','10001','11110','10000','10000','10000'],
'Q':['01110','10001','10001','10001','10101','10010','01101'],
'R':['11110','10001','10001','11110','10100','10010','10001'],
'S':['01111','10000','10000','01110','00001','00001','11110'],
'T':['11111','00100','00100','00100','00100','00100','00100'],
'U':['10001','10001','10001','10001','10001','10001','01110'],
'V':['10001','10001','10001','10001','10001','01010','00100'],
'W':['10001','10001','10001','10101','10101','11011','10001'],
'X':['10001','10001','01010','00100','01010','10001','10001'],
'Y':['10001','10001','01010','00100','00100','00100','00100'],
'Z':['11111','00001','00010','00100','01000','10000','11111'],
'0':['01110','10001','10011','10101','11001','10001','01110'],
'1':['00100','01100','00100','00100','00100','00100','01110'],
'2':['01110','10001','00001','00010','00100','01000','11111'],
'3':['11110','00001','00001','01110','00001','00001','11110'],
'4':['00010','00110','01010','10010','11111','00010','00010'],
'5':['11111','10000','10000','11110','00001','00001','11110'],
'6':['01110','10000','10000','11110','10001','10001','01110'],
'7':['11111','00001','00010','00100','01000','01000','01000'],
'8':['01110','10001','10001','01110','10001','10001','01110'],
'9':['01110','10001','10001','01111','00001','00001','01110'],
'.':['00000','00000','00000','00000','00000','00100','00100'],
',':['00000','00000','00000','00000','00100','00100','01000'],
':':['00000','00100','00100','00000','00100','00100','00000'],
';':['00000','00100','00100','00000','00100','00100','01000'],
'-':['00000','00000','00000','11111','00000','00000','00000'],
'_':['00000','00000','00000','00000','00000','00000','11111'],
'+':['00000','00100','00100','11111','00100','00100','00000'],
'=':['00000','00000','11111','00000','11111','00000','00000'],
'/':['00001','00001','00010','00100','01000','10000','10000'],
'\\':['10000','10000','01000','00100','00010','00001','00001'],
'|':['00100']*7,
'(' :['00010','00100','01000','01000','01000','00100','00010'],
')' :['01000','00100','00010','00010','00010','00100','01000'],
'[' :['01110','01000','01000','01000','01000','01000','01110'],
']' :['01110','00010','00010','00010','00010','00010','01110'],
'<' :['00001','00010','00100','01000','00100','00010','00001'],
'>' :['10000','01000','00100','00010','00100','01000','10000'],
'?' :['01110','10001','00001','00010','00100','00000','00100'],
'!' :['00100','00100','00100','00100','00100','00000','00100'],
'"' :['01010','01010','00000','00000','00000','00000','00000'],
"'" :['00100','00100','00000','00000','00000','00000','00000'],
'*' :['00000','10101','01110','11111','01110','10101','00000'],
'#' :['01010','11111','01010','01010','11111','01010','00000'],
'%' :['11001','11010','00100','01000','10110','00110','00000'],
'&' :['01100','10010','10100','01000','10101','10010','01101'],
'@' :['01110','10001','10111','10101','10111','10000','01110'],
'$' :['00100','01111','10100','01110','00101','11110','00100'],
'^' :['00100','01010','10001','00000','00000','00000','00000'],
'~' :['00000','00000','01001','10110','00000','00000','00000'],
'`' :['01000','00100','00000','00000','00000','00000','00000'],
'{' :['00010','00100','00100','01000','00100','00100','00010'],
'}' :['01000','00100','00100','00010','00100','00100','01000'],
}
patterns.update({'a': ['00000', '00000', '01110', '00001', '01111', '10001', '01111'], 'b': ['10000', '10000', '10110', '11001', '10001', '10001', '11110'], 'c': ['00000', '00000', '01111', '10000', '10000', '10000', '01111'], 'd': ['00001', '00001', '01101', '10011', '10001', '10001', '01111'], 'e': ['00000', '00000', '01110', '10001', '11111', '10000', '01111'], 'f': ['00110', '01001', '01000', '11100', '01000', '01000', '01000'], 'g': ['00000', '00000', '01111', '10001', '10001', '01111', '00001', '01110'], 'h': ['10000', '10000', '10110', '11001', '10001', '10001', '10001'], 'i': ['00100', '00000', '01100', '00100', '00100', '00100', '01110'], 'j': ['00010', '00000', '00110', '00010', '00010', '00010', '10010', '01100'], 'k': ['10000', '10000', '10010', '10100', '11000', '10100', '10010'], 'l': ['01100', '00100', '00100', '00100', '00100', '00100', '01110'], 'm': ['00000', '00000', '11010', '10101', '10101', '10101', '10101'], 'n': ['00000', '00000', '10110', '11001', '10001', '10001', '10001'], 'o': ['00000', '00000', '01110', '10001', '10001', '10001', '01110'], 'p': ['00000', '00000', '11110', '10001', '10001', '11110', '10000', '10000'], 'q': ['00000', '00000', '01111', '10001', '10001', '01111', '00001', '00001'], 'r': ['00000', '00000', '10110', '11001', '10000', '10000', '10000'], 's': ['00000', '00000', '01111', '10000', '01110', '00001', '11110'], 't': ['01000', '01000', '11100', '01000', '01000', '01001', '00110'], 'u': ['00000', '00000', '10001', '10001', '10001', '10011', '01101'], 'v': ['00000', '00000', '10001', '10001', '10001', '01010', '00100'], 'w': ['00000', '00000', '10001', '10001', '10101', '10101', '01010'], 'x': ['00000', '00000', '10001', '01010', '00100', '01010', '10001'], 'y': ['00000', '00000', '10001', '10001', '10001', '01111', '00001', '01110'], 'z': ['00000', '00000', '11111', '00010', '00100', '01000', '11111']})
def rect(p,x0,y0,x1,y1):
 p.moveTo((round(x0),round(y0)));p.lineTo((round(x0),round(y1)));p.lineTo((round(x1),round(y1)));p.lineTo((round(x1),round(y0)));p.closePath()
def dot(p,cx,cy,r):
 p.moveTo((cx+r,cy));p.qCurveTo((cx+r,cy+r),(cx,cy+r));p.qCurveTo((cx-r,cy+r),(cx-r,cy));p.qCurveTo((cx-r,cy-r),(cx,cy-r));p.qCurveTo((cx+r,cy-r),(cx+r,cy));p.closePath()
glyphs={};cmap={};metrics={}
def add(cp,pen):
 name='.notdef' if cp is None else f'cell{cp:05x}';glyph=pen.glyph();glyph.recalcBounds(None);glyphs[name]=glyph;metrics[name]=(W,getattr(glyph,'xMin',0))
 if cp is not None:cmap[cp]=name
p=TTGlyphPen(None);rect(p,70,0,530,700);rect(p,130,60,470,640);add(None,p)
for cp in range(32,127):
 p=TTGlyphPen(None)
 if cp!=32:
  # Text is also geometric, using an original five-column stroke grid.
  pattern=patterns.get(chr(cp),patterns['?'])
  for y,row in enumerate(pattern):
   for x,on in enumerate(row):
    if on=='1':rect(p,50+x*100,600-y*100,150+x*100,700-y*100)
 add(cp,p)
for code in range(256):
 p=TTGlyphPen(None)
 for row,bits in enumerate(((1,8),(2,16),(4,32),(64,128))):
  for col,bit in enumerate(bits):
   if code&bit:dot(p,150+col*300,750-row*300,126)
 add(0x2800+code,p)
symbols=re.findall(r"'([^']+)'",(root/'src/render/octant.rs').read_text());assert len(symbols)==256
for code,symbol in enumerate(symbols):
 if symbol==' ':continue
 p=TTGlyphPen(None)
 for row in range(4):
  for col in range(2):
   if code&(1<<(row*2+col)):rect(p,col*300,600-row*300,(col+1)*300,900-row*300)
 add(ord(symbol),p)
# UI borders and separators, also built from rectangular strokes.
connections={0x2500:('l','r'),0x2502:('u','d'),0x251c:('u','d','r'),0x2524:('u','d','l'),0x256d:('d','r'),0x256e:('d','l'),0x2570:('u','r'),0x256f:('u','l'),0x252c:('l','r','d'),0x2534:('l','r','u'),0x253c:('l','r','u','d')}
for cp,dirs in connections.items():
 p=TTGlyphPen(None)
 if 'l' in dirs:rect(p,0,270,330,330)
 if 'r' in dirs:rect(p,270,270,600,330)
 if 'u' in dirs:rect(p,270,270,330,ASC)
 if 'd' in dirs:rect(p,270,DESC,330,330)
 add(cp,p)
fb=FontBuilder(1000,isTTF=True);fb.setupGlyphOrder(list(glyphs));fb.setupCharacterMap(cmap);fb.setupGlyf(glyphs);fb.setupHorizontalMetrics(metrics)
fb.setupHorizontalHeader(ascent=ASC,descent=METRIC_DESC,lineGap=0)
fb.setupNameTable({'familyName':'ProteinView Geometry','styleName':'Regular','uniqueFontIdentifier':'ProteinViewGeometry-Regular-1.002','fullName':'ProteinView Geometry Regular','psName':'ProteinViewGeometry-Regular','version':'Version 1.002'})
fb.setupOS2(sTypoAscender=ASC,sTypoDescender=METRIC_DESC,sTypoLineGap=0,usWinAscent=ASC,usWinDescent=-METRIC_DESC)
fb.setupPost(isFixedPitch=1);fb.setupMaxp()
font_path=out/'ProteinViewGeometry-Regular.ttf';fb.font['head'].fontRevision=1.002;fb.save(font_path)
f=TTFont(font_path);m=f.getBestCmap();assert all(c in m for c in range(32,127));assert all(c in m for c in range(0x2800,0x2900));assert all(ord(c) in m for c in symbols)
assert all(width==W for width,lsb in f['hmtx'].metrics.values())
report={'font':font_path.name,'source_font':None,'construction':'circles and rectangles; text uses a geometric 5x7 grid','ascii_glyphs':95,'braille_patterns':256,'octant_patterns':256,'monospace_advance':W,'units_per_em':1000,'ascent':ASC,'descent':METRIC_DESC,'line_gap':0,'vertical_dot_pitch':300}
(out/'ProteinViewGeometry-validation.json').write_text(json.dumps(report,indent=2)+'\n')
(out/'ProteinViewGeometry-README.txt').write_text('ProteinView Geometry\n\nEvery glyph is constructed from circles and rectangles; no source font is used.\nBraille uses a uniform 2 x 4 dot grid across character boundaries. Octants use\nsolid 2 x 4 rectangles. Text is an original geometric 5 x 7 stroke grid.\n\nInstall the TTF using Font Book. In Terminal: Settings > Profiles > Text >\nFont > Change, select ProteinView Geometry. Start with 16 or 20 pt and standard\nline spacing. Keep --render braille, or use --render octant for solid subcells.\nThe remote viewer does not need a font installation; glyphs are drawn locally.\n\nThis font has been checked structurally and rendered locally. Its final\nappearance in your Terminal profile still needs verification after selection.\n\nYou may use, modify and redistribute this geometrically generated font freely.\n')
print(json.dumps(report,indent=2))
