# Bundled colour tables

Copyright (c) 2012- Matplotlib Development Team; All Rights Reserved.
See LICENSE-matplotlib for the full upstream licence and contributor notices.

These are native 8-bit RGB lookup samples extracted from Matplotlib 3.11.2,
plus its CSS4 (148) and Tableau (10) named colours. No Matplotlib runtime code
or Python dependency is added to ProteinView. Changes: tables are packed as
RGB bytes; reverse maps reuse the original table in reverse order.

Reproduce with `MPLCONFIGDIR=/tmp/proteinview-mpl python scripts/export_colours.py`
in a developer environment with Matplotlib 3.11.2 and NumPy. The manifest records
all native table sizes/endpoints and the packed data SHA-256. Generated Rust
metadata is formatted by `cargo fmt`.

Source: https://matplotlib.org/stable/users/explain/colors/colormaps.html
Names: https://matplotlib.org/stable/gallery/color/named_colors.html
