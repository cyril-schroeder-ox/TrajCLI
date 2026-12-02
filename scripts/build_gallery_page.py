#!/usr/bin/env python3
"""Build a curated user gallery; the manifest retains the full capture inventory."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# Each comparison appears once. Individual panels and diagnostic/menu captures
# remain available to the capture pipeline without flooding the user gallery.
SECTIONS = [
    ('Terminal and pixel output',
     'The same haemoglobin in five text renderers and a smooth render. '
     '**m** changes text renderer; **Ctrl+P** selects native pixels when supported. '
     'FineDots needs the [optional font](TERMINAL_FONT.md). '
     'The smooth panel shows renderer output; live pixel display depends on your terminal.',
     [('renderers.png', 'Compare display renderers')]),
    ('Protein representations',
     'Ubiquitin with the same camera and secondary-structure colours. '
     '**v** changes the base representation; **L** combines styles for selections. '
     'Braille and smooth views show the same six representations. '
     '[Representations and silhouettes](RENDERING_STYLES.md).',
     [('representations-terminal.png', 'Protein representations in Braille'),
      ('representations.png', 'Smooth representations')]),
    ('Mixed molecules and atomic detail',
     'Use different representations for different parts of a system. '
     '[Layer controls](LAYERS.md) · [Nucleotides and atoms](NUCLEOTIDES.md).',
     [('independent-properties.png', 'Different representations for different groups'),
      ('nucleosome.png', 'Nucleosome: histones in NewCartoon, DNA as Stubs'),
      ('atomic-ligand.png', 'Haemoglobin heme: ball and stick with element colours')]),
    ('DNA and RNA styles',
     '**N** chooses a nucleotide style; **E → Nucleotide** colours the bases. '
     'The same eight styles apply to DNA and RNA. The DNA example shows all four base colours; '
     'thymine and uracil share a colour. Click a sheet for full resolution. '
     '[Style definitions and selection examples](NUCLEOTIDES.md).',
     [('dna-braille.png', 'Nucleotide styles in Braille (DNA example)'),
      ('nucleotides.png', 'Nucleotide styles in smooth rendering (DNA example)')]),
    ('Colour by molecular property',
     '**E → Colour scheme** selects a property; **L** can assign different '
     'properties to individual selections. Hydrophobicity is residue hydropathy; '
     'the potential shown here uses a formal-charge approximation. Accessibility is a frame snapshot; '
     'All six panels use the same 1XTG chain A crystal reference and camera. B-factors are experimental; '
     'RMSF from a fitted 100 ns MD window is mapped onto the matching residues. '
     '[Definitions, units and limitations](PROPERTIES.md).',
     [('properties.png', 'Hydrophobicity, residue charge, potential, B-factor, solvent accessibility and RMSF')]),
    ('Retrieve public structures',
     '**Ctrl+O** accepts an AlphaFold/UniProt accession or RCSB PDB ID. '
     'AlphaFold models open in pLDDT confidence colours; RCSB models open in chain colours. '
     '[Download models and interpret confidence](DOWNLOADS.md).',
     [('plddt.png', 'Retrieve an AlphaFold model and colour by confidence')]),
    ('Materials and glow',
     'The same ubiquitin, camera and cyan colour with six material presets in Braille dots: '
     'Matte, Translucent matte, Satin, Glossy, Neon and Unlit. **M** changes materials. '
     'Text modes approximate glow with coloured dots. '
     '[Material controls](RENDERING.md) · [Glow controls](GLOW.md).',
     [('materials-terminal.png', 'Material presets in Braille'),
      ('glow.png', 'Smooth renders: Matte and Neon')]),
    ('Seamless rotation',
     'A smooth full-turn recording of ubiquitin. In **V**, choose '
     '**Capture: One full turn** and **Appearance: Smooth render**. '
     'Choose Terminal view instead to retain dots or blocks. '
     '[Recording steps](ROTATIONS.md) · [Export options](EXPORTS.md).',
     [('pixel-recording.gif', 'Full-turn GIF')]),
]


def build(root=ROOT):
    manifest = json.loads((root / 'assets/showcase/manifest.json').read_text())
    listed = [name for _, _, entries in SECTIONS for name, _ in entries]
    if len(listed) != len(set(listed)):
        raise ValueError('Duplicate gallery entry')
    missing = [name for name in listed
               if name not in manifest['images'] or not (root / 'assets/showcase' / name).is_file()]
    if missing:
        raise ValueError(f'Gallery assets missing from capture inventory or disk: {missing}')
    lines = ['# Gallery', '',
             '[Project home](../README.md) · [Get started](GETTING_STARTED.md) · [User guide](README.md)', '',
             'Compare appearances, choose a style and see what you can export. '
             'Each example links to the controls needed to reproduce it.', '',
             'Dot captures use the [fitted TrajCLI font](TERMINAL_FONT.md) for even spacing '
             'across character cells; system fonts can have different spacing.', '',
             ' · '.join(f'[{heading}](#{heading.lower().replace(" ", "-")})'
                        for heading, _, _ in SECTIONS), '']
    for heading, description, entries in SECTIONS:
        lines += [f'## {heading}', '', description, '']
        for name, caption in entries:
            target = '../assets/showcase/' + name
            if len(entries) > 1:
                lines += [f'### {caption}', '']
            lines += [f'[![{caption}]({target})]({target})', '']
    versions = ' and '.join(f'**{version}**' for version in manifest.get('capture_versions', [manifest['version']]))
    lines += ['---', '',
              f"Examples captured with {versions} using molecular structures and derived MD data. "
              '[Inputs, exact settings and regeneration](../assets/showcase/SOURCES.md).', '']
    (root / 'docs/GALLERY.md').write_text('\n'.join(lines))
    return len(listed)


if __name__ == '__main__':
    print(json.dumps({'gallery_items': build()}))
