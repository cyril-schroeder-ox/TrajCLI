"""Check the actual gallery atlas across character-cell boundaries."""
import itertools
from pathlib import Path
import sys
import unittest
from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / 'scripts'))
from build_showcase import CELL_WIDTH, CELL_HEIGHT, glyphs


class GalleryFontTests(unittest.TestCase):
    def test_dot_pitch_continues_across_rows_and_columns(self):
        atlas = glyphs()
        char, columns, rows = '⣿', 2, 4
        tile = atlas[char]
        grid = Image.new('L', (CELL_WIDTH * 3, CELL_HEIGHT * 3))
        for y in range(3):
            for x in range(3):
                grid.paste(tile, (x * CELL_WIDTH, y * CELL_HEIGHT))
        for image, count, pitch in (
            (grid, columns * 3, CELL_WIDTH / columns),
            (grid.transpose(Image.Transpose.TRANSPOSE), rows * 3, CELL_HEIGHT / rows),
        ):
            profile = [max(image.getpixel((x, y)) for y in range(image.height))
                       for x in range(image.width)]
            centres = []
            for ink, positions in itertools.groupby(range(len(profile)),
                                                    key=lambda i: profile[i] >= 100):
                positions = list(positions)
                if ink:
                    centres.append((positions[0] + positions[-1]) / 2)
            self.assertEqual(len(centres), count, (char, centres))
            self.assertTrue(all(abs(b - a - pitch) <= .51
                                for a, b in zip(centres, centres[1:])),
                            (char, centres, pitch))

    def test_all_braille_patterns_have_distinct_glyphs(self):
        atlas = glyphs()
        self.assertEqual(len({atlas[chr(0x2800 + mask)].tobytes()
                              for mask in range(256)}), 256)


if __name__ == '__main__':
    unittest.main()
