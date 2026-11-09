#!/usr/bin/env python3
"""Show the same real molecular viewport with Braille and the denser 3x5 dot grid.

Development only: Pillow, fontTools and pyte. No fonts need to be installed.
"""
import argparse
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from fontTools.ttLib import TTFont
from build_showcase import TerminalCapture, rgb, ROOT, BACKGROUND


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    capture = TerminalCapture(args.binary.resolve(), "4HHB.pdb", "braille", columns=90, rows=36)
    try:
        capture.pump(.3)
        fonts = [("Braille: 2 x 4 dots per cell", "ProteinViewGeometry-Regular.ttf"),
                 ("FineDots: 3 x 5 dots per cell", "ProteinViewGeometryFineDots-Regular.ttf")]
        width, height = 90 * 12, 36 * 24
        canvas = Image.new("RGB", (2 * width + 60, height + 130), BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        caption = ImageFont.truetype(str(ROOT / "assets/fonts/ProteinViewGeometry-Regular.ttf"), 20)
        fallback = ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", 20) if Path("/System/Library/Fonts/Menlo.ttc").exists() else caption
        import copy
        screens = [copy.deepcopy(capture.screen)]
        capture.send('m')
        capture.wait('FineDots')
        # pyte updates in place, so take the first frame before changing modes.
        screens.append(capture.screen)
        for column, (label, filename) in enumerate(fonts):
            path = ROOT / "assets/fonts" / filename
            font = ImageFont.truetype(str(path), 20)
            with TTFont(path) as ttf:
                supported = ttf.getBestCmap()
            x0 = 20 + column * (width + 20)
            draw.text((x0, 18), label, font=caption, fill=(215, 230, 240))
            for y in range(screens[column].lines):
                for x in range(screens[column].columns):
                    cell = screens[column].buffer[y][x]
                    fg, bg = rgb(cell.fg, (229, 229, 229)), rgb(cell.bg, BACKGROUND)
                    if cell.reverse:
                        fg, bg = bg, fg
                    left, top = x0 + x * 12, 65 + y * 24
                    if bg != BACKGROUND:
                        draw.rectangle((left, top, left + 11, top + 23), fill=bg)
                    if cell.data and cell.data != " ":
                        face = font if all(ord(c) in supported for c in cell.data) else fallback
                        draw.text((left, top + 18), cell.data, font=face, fill=fg, anchor="ls")
        draw.text((20, height + 89), "Same 4HHB cartoon frame. 87.5% more separate dot positions in the same area. Text size unchanged.", font=caption, fill=(170, 185, 200))
        args.output.parent.mkdir(parents=True, exist_ok=True)
        canvas.save(args.output)
        print(args.output)
    finally:
        capture.close()


if __name__ == "__main__":
    main()
