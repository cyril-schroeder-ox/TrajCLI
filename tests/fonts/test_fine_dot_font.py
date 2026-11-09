"""Developer-only checks for the denser alphabet and unchanged original text."""
import unittest
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
from fontTools.ttLib import TTFont

ROOT=Path(__file__).resolve().parents[2]
BASE=ROOT/'assets/fonts/ProteinViewGeometry-Regular.ttf'
FINE=ROOT/'assets/fonts/ProteinViewGeometryFineDots-Regular.ttf'
START=0xF0000


class FineDotFontTests(unittest.TestCase):
    def test_original_glyphs_and_text_metrics_are_identical(self):
        with TTFont(BASE) as base, TTFont(FINE,checkChecksums=2) as fine:
            for name in base.getGlyphOrder():
                self.assertEqual(base['glyf'][name].compile(base['glyf']),fine['glyf'][name].compile(fine['glyf']),name)
                self.assertEqual(base['hmtx'][name],fine['hmtx'][name],name)
            self.assertEqual(base['hhea'].ascent,fine['hhea'].ascent)
            self.assertEqual(base['hhea'].descent,fine['hhea'].descent)
            self.assertEqual(base['hhea'].lineGap,fine['hhea'].lineGap)
            self.assertLess(len(fine.getGlyphOrder()),65535)
            self.assertEqual(fine['head'].xMin,base['head'].xMin)
            self.assertEqual(fine['hhea'].minLeftSideBearing,0)

    def test_all_patterns_represent_fifteen_independent_positions(self):
        with TTFont(FINE) as fine:
            cmap=fine.getBestCmap()
            for mask in range(1<<15):
                glyph=fine['glyf'][cmap[START+mask]]
                actual=[] if not mask else [c.getComponentInfo()[1][-2:] for c in glyph.components]
                expected=[((bit%3)*200,780-(bit//3)*240) for bit in range(15) if mask&(1<<bit)]
                self.assertEqual(actual,expected,mask)
                self.assertEqual(fine['hmtx'][cmap[START+mask]][0],600)

    def test_text_rasters_remain_identical_at_small_and_large_sizes(self):
        for size in (12,16,20,32):
            fonts=[ImageFont.truetype(str(p),size) for p in (BASE,FINE)]
            for cp in range(32,127):
                images=[Image.new('L',(size,round(size*1.2))) for _ in fonts]
                for im,font in zip(images,fonts):
                    ImageDraw.Draw(im).text((0,round(size*.9)),chr(cp),font=font,fill=255,anchor='ls')
                self.assertEqual(images[0].tobytes(),images[1].tobytes(),(size,cp))

    def test_rasterized_markers_have_three_columns_and_five_rows(self):
        font=ImageFont.truetype(str(FINE),100)
        for mask in [0,0x5555,0x7fff]+[1<<bit for bit in range(15)]:
            im=Image.new('L',(60,120))
            ImageDraw.Draw(im).text((0,90),chr(START+mask),font=font,fill=255,anchor='ls')
            for bit in range(15):
                self.assertEqual(im.getpixel((10+(bit%3)*20,12+(bit//3)*24))>0,bool(mask&(1<<bit)),(mask,bit))

    def test_adjacent_cells_keep_the_same_vertical_dot_pitch(self):
        font=ImageFont.truetype(str(FINE),100)
        im=Image.new('L',(60,360))
        draw=ImageDraw.Draw(im)
        for row in range(3):
            draw.text((0,90+row*120),chr(START+0x7fff),font=font,fill=255,anchor='ls')
        runs=[]
        for y in range(im.height):
            if im.getpixel((10,y))>127:
                if runs and runs[-1][-1]==y-1:runs[-1].append(y)
                else:runs.append([y])
        centres=[(row[0]+row[-1])/2 for row in runs]
        self.assertEqual(len(centres),15)
        self.assertEqual([b-a for a,b in zip(centres,centres[1:])],[24]*14)


if __name__=='__main__':unittest.main()
