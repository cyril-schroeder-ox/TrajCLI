#!/usr/bin/env python3
"""Add a denser 3x5 dot alphabet to the existing font without changing old glyphs.

Developer-only dependency: fontTools. Components reuse one circle instead of
storing outlines for every one of the 32,768 patterns. No build dependency is
needed by the viewer or terminal helper.
"""
import argparse
import hashlib
import json
from pathlib import Path
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.pointInsidePen import PointInsidePen

ROOT = Path(__file__).resolve().parents[1]
FILE = 'ProteinViewGeometryFineDots-Regular.ttf'
FAMILY = 'ProteinView Geometry Fine Dots'
POSTSCRIPT = 'ProteinViewGeometryFineDots-Regular'
START = 0xF0000


def build(source, output):
    font = TTFont(source, recalcTimestamp=False)
    original_order = font.getGlyphOrder().copy()
    order = original_order.copy()
    pen = TTGlyphPen(None)
    r = 84
    pen.moveTo((100+r, 0))
    for points in [((r,r),(0,r)),((-r,r),(-r,0)),((-r,-r),(0,-r)),((r,-r),(r,0))]:
        pen.qCurveTo(*[(x+100,y) for x,y in points])
    pen.closePath()
    font['glyf']['fineDot'] = pen.glyph()
    font['hmtx']['fineDot'] = (600, 100-r)
    order.append('fineDot')
    cmap = font.getBestCmap().copy()
    for mask in range(1 << 15):
        name = f'fine{mask:04x}'
        pen = TTGlyphPen(font['glyf'])
        for bit in range(15):
            if mask & (1 << bit):
                pen.addComponent('fineDot', (1,0,0,1,(bit%3)*200,780-(bit//3)*240))
        glyph = pen.glyph()
        glyph.recalcBounds(font['glyf'])
        font['glyf'][name] = glyph
        font['hmtx'][name] = (600, getattr(glyph,'xMin',0))
        order.append(name)
        cmap[START+mask] = name
    font.setGlyphOrder(order)
    for table in font['cmap'].tables:
        if table.format == 12:
            table.cmap = cmap.copy()
    for platform, encoding in [(0,4),(3,10)]:
        if any((t.platformID,t.platEncID,t.language) == (platform,encoding,0) for t in font['cmap'].tables):
            continue
        table = CmapSubtable.newSubtable(12)
        table.platformID, table.platEncID, table.language = platform, encoding, 0
        table.cmap = cmap.copy()
        font['cmap'].tables.append(table)
    labels = {1:FAMILY,3:POSTSCRIPT+'-1.003',4:FAMILY+' Regular',5:'Version 1.003',6:POSTSCRIPT,16:FAMILY,18:FAMILY+' Regular'}
    for name in font['name'].names:
        if name.nameID in labels:
            name.string = labels[name.nameID].encode(name.getEncoding())
    output = Path(output)
    output.parent.mkdir(parents=True,exist_ok=True)
    font['head'].fontRevision = 1.003
    font.save(output)
    with TTFont(output) as fine, TTFont(source) as base:
        for name in original_order:
            assert base['glyf'][name].compile(base['glyf']) == fine['glyf'][name].compile(fine['glyf']), name
            assert base['hmtx'][name] == fine['hmtx'][name], name
        for table, fields in [('hhea',['ascent','descent','lineGap']),('OS/2',['sTypoAscender','sTypoDescender','sTypoLineGap','usWinAscent','usWinDescent'])]:
            for field in fields:
                assert getattr(base[table],field) == getattr(fine[table],field)
        assert all(width == 600 for width,_ in fine['hmtx'].metrics.values())
        assert all(cp in fine.getBestCmap() for cp in range(START,START+(1<<15)))
        # Fifteen individual masks keep PNG/GIF exports font-independent without
        # embedding a full glyph atlas or the TTF in the viewer binary.
        glyphs = fine.getGlyphSet()
        masks = bytearray()
        for bit in range(15):
            name = fine.getBestCmap()[START+(1<<bit)]
            for y in range(16):
                row = 0
                for x in range(8):
                    pen = PointInsidePen(glyphs,((x+.5)*75,900-(y+.5)*75),evenOdd=False)
                    glyphs[name].draw(pen)
                    if pen.getResult():row |= 1<<x
                masks.append(row)
    output.with_name('fine-dot-masks.bin').write_bytes(masks)
    report = dict(font=output.name,sha256=hashlib.sha256(output.read_bytes()).hexdigest(),base_sha256=hashlib.sha256(Path(source).read_bytes()).hexdigest(),unchanged_original_glyphs=len(original_order),grid=[3,5],original_grid=[2,4],patterns=1<<15,density_ratio=15/8,advance=600,ascent=900,descent=-299,font_bytes=output.stat().st_size,recording_masks_bytes=len(masks))
    output.with_suffix('.validation.json').write_text(json.dumps(report,indent=2)+'\n')
    return report


if __name__ == '__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output',type=Path,default=ROOT/'assets/fonts'/FILE)
    args=parser.parse_args()
    print(json.dumps(build(ROOT/'assets/fonts/ProteinViewGeometry-Regular.ttf',args.output)))
