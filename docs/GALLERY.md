# Gallery

[Project home](../README.md) · [Get started](GETTING_STARTED.md) · [User guide](README.md)

Compare appearances, choose a style and see what you can export. Each example links to the controls needed to reproduce it.

Dot captures use the [fitted TrajCLI font](TERMINAL_FONT.md) for even spacing across character cells; system fonts can have different spacing.

[Terminal and pixel output](#terminal-and-pixel-output) · [Protein representations](#protein-representations) · [Mixed molecules and atomic detail](#mixed-molecules-and-atomic-detail) · [DNA and RNA styles](#dna-and-rna-styles) · [Colour by molecular property](#colour-by-molecular-property) · [Retrieve public structures](#retrieve-public-structures) · [Materials and glow](#materials-and-glow) · [Seamless rotation](#seamless-rotation)

## Terminal and pixel output

The same haemoglobin in five text renderers and a smooth render. **m** changes text renderer; **Ctrl+P** selects native pixels when supported. FineDots needs the [optional font](TERMINAL_FONT.md). The smooth panel shows renderer output; live pixel display depends on your terminal.

[![Compare display renderers](../assets/showcase/renderers.png)](../assets/showcase/renderers.png)

## Protein representations

Ubiquitin with the same camera and secondary-structure colours. **v** changes the base representation; **L** combines styles for selections. Braille and smooth views show the same six representations. [Representations and silhouettes](RENDERING_STYLES.md).

### Protein representations in Braille

[![Protein representations in Braille](../assets/showcase/representations-terminal.png)](../assets/showcase/representations-terminal.png)

### Smooth representations

[![Smooth representations](../assets/showcase/representations.png)](../assets/showcase/representations.png)

## Mixed molecules and atomic detail

Use different representations for different parts of a system. [Layer controls](LAYERS.md) · [Nucleotides and atoms](NUCLEOTIDES.md).

### Different representations for different groups

[![Different representations for different groups](../assets/showcase/independent-properties.png)](../assets/showcase/independent-properties.png)

### Nucleosome: histones in NewCartoon, DNA as Stubs

[![Nucleosome: histones in NewCartoon, DNA as Stubs](../assets/showcase/nucleosome.png)](../assets/showcase/nucleosome.png)

### Haemoglobin heme: ball and stick with element colours

[![Haemoglobin heme: ball and stick with element colours](../assets/showcase/atomic-ligand.png)](../assets/showcase/atomic-ligand.png)

## DNA and RNA styles

**N** chooses a nucleotide style; **E → Nucleotide** colours the bases. The same eight styles apply to DNA and RNA. The DNA example shows all four base colours; thymine and uracil share a colour. Click a sheet for full resolution. [Style definitions and selection examples](NUCLEOTIDES.md).

### Nucleotide styles in Braille (DNA example)

[![Nucleotide styles in Braille (DNA example)](../assets/showcase/dna-braille.png)](../assets/showcase/dna-braille.png)

### Nucleotide styles in smooth rendering (DNA example)

[![Nucleotide styles in smooth rendering (DNA example)](../assets/showcase/nucleotides.png)](../assets/showcase/nucleotides.png)

## Colour by molecular property

**E → Colour scheme** selects a property; **L** can assign different properties to individual selections. Hydrophobicity is residue hydropathy; the potential shown here uses a formal-charge approximation. Accessibility is a frame snapshot; All six panels use the same 1XTG chain A crystal reference and camera. B-factors are experimental; RMSF from a fitted 100 ns MD window is mapped onto the matching residues. [Definitions, units and limitations](PROPERTIES.md).

[![Hydrophobicity, residue charge, potential, B-factor, solvent accessibility and RMSF](../assets/showcase/properties.png)](../assets/showcase/properties.png)

## Retrieve public structures

**Ctrl+O** accepts an AlphaFold/UniProt accession or RCSB PDB ID. AlphaFold models open in pLDDT confidence colours; RCSB models open in chain colours. [Download models and interpret confidence](DOWNLOADS.md).

[![Retrieve an AlphaFold model and colour by confidence](../assets/showcase/plddt.png)](../assets/showcase/plddt.png)

## Materials and glow

The same ubiquitin, camera and cyan colour with six material presets in Braille dots: Matte, Translucent matte, Satin, Glossy, Neon and Unlit. **M** changes materials. Text modes approximate glow with coloured dots. [Material controls](RENDERING.md) · [Glow controls](GLOW.md).

### Material presets in Braille

[![Material presets in Braille](../assets/showcase/materials-terminal.png)](../assets/showcase/materials-terminal.png)

### Smooth renders: Matte and Neon

[![Smooth renders: Matte and Neon](../assets/showcase/glow.png)](../assets/showcase/glow.png)

## Seamless rotation

A smooth full-turn recording of ubiquitin. In **V**, choose **Capture: One full turn** and **Appearance: Smooth render**. Choose Terminal view instead to retain dots or blocks. [Recording steps](ROTATIONS.md) · [Export options](EXPORTS.md).

[![Full-turn GIF](../assets/showcase/pixel-recording.gif)](../assets/showcase/pixel-recording.gif)

---

Examples captured with **trajcli 0.11.0** and **trajcli 0.9.10** and **trajcli 0.9.12** using molecular structures and derived MD data. [Inputs, exact settings and regeneration](../assets/showcase/SOURCES.md).
