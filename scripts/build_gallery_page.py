#!/usr/bin/env python3
"""Build the single-page gallery from the current capture manifest."""
import json
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]
SECTIONS = {
    'Animations': [('rotation.gif', 'Seamless full-turn rotation · terminal appearance'), ('pixel-recording.gif', 'Seamless full-turn rotation · smooth pixels')],
    'Molecules and periodic cells': [('terminal.png', 'Haemoglobin · live terminal view'), ('nucleosome.png', 'Nucleosome · histones in NewCartoon, DNA as Stubs'), ('plddt.png', 'AlphaFold model · pLDDT confidence'), ('periodic-box.png', 'Periodic cell · crystallographic PDB example')],
    'Terminal renderers and pixels': [('renderers.png', 'Renderer comparison'), ('fine-dots.png', 'FineDots · 3×5 positions per cell'), ('braille.png', 'Braille · 2×4 dots'), ('octant.png', 'Octant · 2×4 solid regions'), ('quadrant.png', 'Quadrant · 2×2 solid regions'), ('ascii.png', 'ASCII'), ('pixels.png', 'Smooth molecular pixels')],
    'Representations': [('representations.png', 'Representation comparison'), ('newcartoon.png', 'NewCartoon'), ('cartoon.png', 'Cartoon'), ('tube.png', 'Tube'), ('backbone.png', 'Backbone'), ('wireframe.png', 'Wireframe'), ('surface.png', 'Gaussian surface'), ('surface-text.png', 'Surface in the terminal'), ('surface-pixels.png', 'Translucent surface and cartoon'), ('transparent.png', 'Transparent background')],
    'Orientation and exit': [('axes-terminal.png', 'System axes and screen-relative roll in the live view'), ('axes-settings.png', 'Axis-widget placement'), ('quit-options.png', 'Save backup, quit, or cancel')],
    'DNA, RNA and atoms': [('nucleotides.png', 'Eight DNA/RNA styles'), *[('dna-'+slug+'.png', label) for slug,label in [('plain','Plain'),('filled','Filled'),('slab','Slab'),('tube-slab','Tube/Slab'),('tube-ellipsoid','Tube/Ellipsoid'),('tube-muffler','Tube/Muffler'),('ladder','Ladder'),('stubs','Stubs')]], ('atomic-ligand.png', 'Atomic ligand · ball and stick'), ('nucleotide-menu.png', 'Nucleotide style chooser')],
    'Nucleotides in the live viewer': [('nucleotides-terminal.png', 'Eight nucleotide styles · terminal view'), *[('dna-'+slug+'-terminal.png', label+' · live viewer') for slug,label in [('plain','Plain'),('filled','Filled'),('slab','Slab'),('tube-slab','Tube/Slab'),('tube-ellipsoid','Tube/Ellipsoid'),('tube-muffler','Tube/Muffler'),('ladder','Ladder'),('stubs','Stubs')]]],
    'Colours and glow': [('independent-properties.png', 'Independent properties · A hydrophobicity and B electrostatics'), ('colours.png', 'Colour schemes and targets'), ('colour-picker.png', 'Hex, RGB sliders and the 2D colour picker'), ('named-colours.png', 'Named colours and fuzzy search'), ('colour-maps.png', 'Matplotlib colour maps'), ('properties.png', 'Molecular property comparison'), ('property-hydrophobicity.png', 'Hydrophobicity · teal, white and ochre'), ('property-charge.png', 'Residue charge'), ('property-electrostatic.png', 'Electrostatic potential · formal-charge approximation'), ('glow.png', 'Matte and neon glow')],
    'Groups, layers and materials': [('selections.png', 'Selection groups and recomputation'), ('selection-editor.png', 'Selection expression editor'), ('layers.png', 'Representation layers'), ('layer-editor.png', 'Representation layer editor'), ('layered.png', 'Multiple representations in one view'), ('group-materials.png', 'Materials assigned by group'), ('materials.png', 'Material creator and parameter sliders')],
    'Guide and loading': [('empty-startup.png', 'Start without a molecule'), ('help.png', 'Guide topic list'), ('guide-camera.png', 'Camera controls'), ('guide-search.png', 'Fuzzy guide search'), ('open-inputs.png', 'Open a topology or fetch a public model')],
    'Exports': [('export-styles.png', 'Terminal appearance and smooth render exports'), ('export-viewport.png', 'Export preserving the current terminal view'), ('export-pixels.png', 'Smooth molecular PNG'), ('png-options.png', 'PNG settings'), ('recording-options.png', 'Recording and rotation settings')],
}

def build(root=ROOT):
    manifest = json.loads((root / 'assets/showcase/manifest.json').read_text())
    listed = [name for items in SECTIONS.values() for name, _ in items]
    assert len(listed) == len(set(listed)), 'Duplicate gallery entry'
    assert set(listed) == set(manifest['images']), ('Gallery inventory differs', set(listed) ^ set(manifest['images']))
    lines = ['# Images and videos', '', '[Project home](../README.md) · [User guide](README.md) · [Feature overview](FEATURES.md)', '',
             'Every current screenshot and animation, on one page. Click an image to open its full resolution; the recordings below play as animated GIFs.', '',
             f"Captured with **{manifest['version']}** from bundled public structures. [Inputs, settings and provenance](../assets/showcase/SOURCES.md).", '',
             ' · '.join(f'[{heading}](#{heading.lower().replace(",", "").replace(" ", "-")})' for heading in SECTIONS), '']
    for heading, entries in SECTIONS.items():
        lines += [f'## {heading}', '']
        for name, caption in entries:
            target = '../assets/showcase/' + name
            lines += [f'### {caption}', '', f'[![{caption}]({target})]({target})', '']
    (root / 'docs/GALLERY.md').write_text('\n'.join(lines))
    return len(listed)

if __name__ == '__main__':
    print(json.dumps({'gallery_items': build()}))
