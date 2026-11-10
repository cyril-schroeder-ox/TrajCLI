ProteinView Geometry

Every glyph is constructed from circles and rectangles; no source font is used.
FineDots has a 3 x 5 dot grid; Braille uses 2 x 4; Octant uses 2 x 4 solid
subcells; Quadrant uses 2 x 2 solid subcells. Text uses original geometric strokes.

On macOS Terminal use the terminal helper: it selects the fitted face for each
even point size from 6 through 20, while restoring the shell font on exit.
The base FineDots face fits 10 and 20 pt. Faces ending in 6, 8, 12, 14, 16 or 18
fit that exact size. Standard line spacing is required. Other terminal apps
may use different rounding; see docs/TERMINAL_FONT.md.

Native CoreText checks verify rounded cell dimensions at every supported size.
Text outlines are preserved; graphic glyphs fill each fitted cell and maintain
dot pitch across cell boundaries. The remote viewer needs no installed fonts.
Font generation is developer-only; users do not need fontTools.

You may use, modify and redistribute these geometrically generated fonts freely.
