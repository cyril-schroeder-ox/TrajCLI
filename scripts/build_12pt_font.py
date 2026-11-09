#!/usr/bin/env python3
"""Fit the geometric font to Terminal's integral 8 x 16 point cell at 12 pt.

Developer-only fontTools dependency. The working 10 pt face is kept unchanged.
Text outlines stay unchanged; the graphics alphabet fills the rounded cell.
"""
import json
from pathlib import Path

from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[1]
FILE = "ProteinViewGeometryFineDots12-Regular.ttf"
POSTSCRIPT = FILE.removesuffix(".ttf")
FAMILY = "ProteinView Geometry Fine Dots 12"


def circle(cx, cy, radius):
    pen = TTGlyphPen(None)
    pen.moveTo((round(cx + radius), round(cy)))
    for points in [((1, 1), (0, 1)), ((-1, 1), (-1, 0)),
                   ((-1, -1), (0, -1)), ((1, -1), (1, 0))]:
        pen.qCurveTo(*[(round(cx + x * radius), round(cy + y * radius)) for x, y in points])
    pen.closePath()
    return pen.glyph()


def build():
    font = TTFont(ROOT / "assets/fonts/ProteinViewGeometryFineDots-Regular.ttf", recalcTimestamp=False)
    cmap = font.getBestCmap()
    glyphs = font["glyf"]
    source = font.getGlyphSet()
    # At 12 pt, Terminal rounds 11.4 ascent + 3.588 descent to 12 + 4.
    # An advance just below 8 pt avoids floating-point ceil(8 + epsilon).
    font["hhea"].ascent, font["hhea"].descent = 950, -299
    font["OS/2"].sTypoAscender, font["OS/2"].sTypoDescender = 950, -299
    font["OS/2"].usWinAscent, font["OS/2"].usWinDescent = 950, 299
    # Scale blocks and border strokes to reach the cell edges. Do not scale
    # letters: 12 pt keeps their native design with a little more text spacing.
    graphics = {name for cp, name in cmap.items()
                if cp >= 0x2500 and not 0x2800 <= cp <= 0x28ff and cp < 0xf0000}
    replacements = {}
    for name in graphics:
        pen = TTGlyphPen(None)
        source[name].draw(TransformPen(pen, (10 / 9, 0, 0, 10 / 9, 0, 0)))
        replacements[name] = pen.glyph()
    glyphs.glyphs.update(replacements)
    # Cell top is y=1000, bottom=-333.333 in font units. Both alphabets
    # have identical pitch within a cell and across its boundaries.
    glyphs["fineDot"] = circle(100, 0, 93)
    for mask in range(1 << 15):
        pen = TTGlyphPen(glyphs)
        for bit in range(15):
            if mask & (1 << bit):
                x = round((bit % 3 + .5) * (2000 / 9)) - 100
                y = round(1000 - (bit // 3 + .5) * (800 / 3))
                pen.addComponent("fineDot", (1, 0, 0, 1, x, y))
        glyphs[cmap[0xf0000 + mask]] = pen.glyph()
    for mask in range(256):
        pen = TTGlyphPen(None)
        for row, bits in enumerate(((1, 8), (2, 16), (4, 32), (64, 128))):
            for col, bit in enumerate(bits):
                if mask & bit:
                    g = circle((col + .5) * (1000 / 3), 1000 - (row + .5) * (1000 / 3), 140)
                    g.draw(pen, glyphs)
        glyphs[cmap[0x2800 + mask]] = pen.glyph()
    for name in font.getGlyphOrder():
        glyph = glyphs[name]
        glyph.recalcBounds(glyphs)
        font["hmtx"][name] = (666, getattr(glyph, "xMin", 0))
    labels = {1: FAMILY, 3: POSTSCRIPT + "-1.000", 4: FAMILY + " Regular",
              5: "Version 1.000", 6: POSTSCRIPT, 16: FAMILY, 18: FAMILY + " Regular"}
    for name in font["name"].names:
        if name.nameID in labels:
            name.string = labels[name.nameID].encode(name.getEncoding())
    font["head"].fontRevision = 1.0
    output = ROOT / "assets/fonts" / FILE
    font.save(output)
    return {"font": FILE, "point_size": 12, "cell_points": [8, 16],
            "grid": [3, 5], "bytes": output.stat().st_size}


if __name__ == "__main__":
    print(json.dumps(build()))
