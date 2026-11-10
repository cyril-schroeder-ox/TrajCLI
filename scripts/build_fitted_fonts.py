#!/usr/bin/env python3
"""Fit graphics to integral Terminal cells at even sizes from 6 through 20 pt.

Developer-only fontTools dependency. The working 10 pt face is kept unchanged.
Text outlines stay unchanged; the graphics alphabet fills the rounded cell.
"""
import json
import math
from pathlib import Path

from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[1]


def circle(cx, cy, radius):
    pen = TTGlyphPen(None)
    pen.moveTo((round(cx + radius), round(cy)))
    for points in [((1, 1), (0, 1)), ((-1, 1), (-1, 0)),
                   ((-1, -1), (0, -1)), ((1, -1), (1, 0))]:
        pen.qCurveTo(*[(round(cx + x * radius), round(cy + y * radius)) for x, y in points])
    pen.closePath()
    return pen.glyph()


def build(size=12):
    assert size in range(6, 21, 2) and size not in (10, 20)
    filename = f"ProteinViewGeometryFineDots{size}-Regular.ttf"
    postscript = filename.removesuffix(".ttf")
    family = f"ProteinView Geometry Fine Dots {size}"
    width = math.ceil(size * .6)
    height = width * 2
    ascent = math.ceil(height * .75)
    descent = height - ascent
    cell_width = width * 1000 / size
    cell_height = height * 1000 / size
    top = ascent * 1000 / size
    # Inset metrics slightly so CoreText floating-point error cannot add a row.
    metric_ascent = math.floor(ascent * 1000 / size - 1)
    metric_descent = math.floor(descent * 1000 / size - 1)
    font = TTFont(ROOT / "assets/fonts/ProteinViewGeometryFineDots-Regular.ttf", recalcTimestamp=False)
    cmap = font.getBestCmap()
    glyphs = font["glyf"]
    source = font.getGlyphSet()
    font["hhea"].ascent, font["hhea"].descent = metric_ascent, -metric_descent
    font["OS/2"].sTypoAscender, font["OS/2"].sTypoDescender = metric_ascent, -metric_descent
    font["OS/2"].usWinAscent, font["OS/2"].usWinDescent = metric_ascent, metric_descent
    # Scale blocks and border strokes to reach the cell edges. Do not scale
    # letters retain their native design and point size.
    graphics = {name for cp, name in cmap.items()
                if cp >= 0x2500 and not 0x2800 <= cp <= 0x28ff and cp < 0xf0000}
    replacements = {}
    for name in graphics:
        pen = TTGlyphPen(None)
        source[name].draw(TransformPen(pen, (cell_width / 600, 0, 0, cell_height / 1200, 0, top - 900 * cell_height / 1200)))
        replacements[name] = pen.glyph()
    glyphs.glyphs.update(replacements)
    # Both alphabets fill the fitted cell; their pitches continue across rows.
    glyphs["fineDot"] = circle(100, 0, .42 * min(cell_width / 3, cell_height / 5))
    for mask in range(1 << 15):
        pen = TTGlyphPen(glyphs)
        for bit in range(15):
            if mask & (1 << bit):
                x = round((bit % 3 + .5) * (cell_width / 3)) - 100
                y = round(top - (bit // 3 + .5) * (cell_height / 5))
                pen.addComponent("fineDot", (1, 0, 0, 1, x, y))
        glyphs[cmap[0xf0000 + mask]] = pen.glyph()
    for mask in range(256):
        pen = TTGlyphPen(None)
        for row, bits in enumerate(((1, 8), (2, 16), (4, 32), (64, 128))):
            for col, bit in enumerate(bits):
                if mask & bit:
                    g = circle((col + .5) * (cell_width / 2), top - (row + .5) * (cell_height / 4), .42 * min(cell_width / 2, cell_height / 4))
                    g.draw(pen, glyphs)
        glyphs[cmap[0x2800 + mask]] = pen.glyph()
    for name in font.getGlyphOrder():
        glyph = glyphs[name]
        glyph.recalcBounds(glyphs)
        font["hmtx"][name] = (math.floor(cell_width - 1), getattr(glyph, "xMin", 0))
    labels = {1: family, 3: postscript + "-1.001", 4: family + " Regular",
              5: "Version 1.001", 6: postscript, 16: family, 18: family + " Regular"}
    for name in font["name"].names:
        if name.nameID in labels:
            name.string = labels[name.nameID].encode(name.getEncoding())
    font["head"].fontRevision = 1.001
    output = ROOT / "assets/fonts" / filename
    font.save(output)
    return {"font": filename, "point_size": size, "cell_points": [width, height],
            "grid": [3, 5], "bytes": output.stat().st_size}


if __name__ == "__main__":
    print(json.dumps([build(size) for size in range(6, 21, 2) if size not in (10, 20)]))
