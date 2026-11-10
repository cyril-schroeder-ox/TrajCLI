# Gallery

[Project home](../README.md) · [Get started](GETTING_STARTED.md) · [User guide](README.md)

Compare appearances, choose a style and see what you can export. Each example links to the controls needed to reproduce it.

[Terminal and pixel output](#terminal-and-pixel-output) · [Protein representations](#protein-representations) · [Mixed molecules and atomic detail](#mixed-molecules-and-atomic-detail) · [DNA and RNA styles](#dna-and-rna-styles) · [Colour by molecular property](#colour-by-molecular-property) · [Materials and glow](#materials-and-glow) · [Seamless rotation](#seamless-rotation)

## Terminal and pixel output

The same haemoglobin in five text renderers and a smooth render. **m** changes text renderer; **Ctrl+P** selects native pixels when supported. FineDots needs the [optional font](TERMINAL_FONT.md). The smooth panel shows renderer output; live pixel display depends on your terminal.

[![Compare display renderers](../assets/showcase/renderers.png)](../assets/showcase/renderers.png)

## Protein representations

Ubiquitin with the same camera and secondary-structure colours. **v** changes the base representation; **L** combines styles for selections. [Representations and silhouettes](RENDERING_STYLES.md).

[![Ribbons, tubes, atomic traces and a Gaussian envelope](../assets/showcase/representations.png)](../assets/showcase/representations.png)

## Mixed molecules and atomic detail

Use different representations for different parts of a system. [Layer controls](LAYERS.md) · [Nucleotides and atoms](NUCLEOTIDES.md).

### Nucleosome: histones in NewCartoon, DNA as Stubs

[![Nucleosome: histones in NewCartoon, DNA as Stubs](../assets/showcase/nucleosome.png)](../assets/showcase/nucleosome.png)

### Haemoglobin heme: ball and stick with element colours

[![Haemoglobin heme: ball and stick with element colours](../assets/showcase/atomic-ligand.png)](../assets/showcase/atomic-ligand.png)

## DNA and RNA styles

**N** chooses a nucleotide style; **E → Nucleotide** colours the bases. The two comparisons show the same eight styles as smooth renders and in the live terminal viewer. Click either sheet for full resolution. [Style definitions and selection examples](NUCLEOTIDES.md).

### Smooth renders

[![Smooth renders](../assets/showcase/nucleotides.png)](../assets/showcase/nucleotides.png)

### Live terminal views

[![Live terminal views](../assets/showcase/nucleotides-terminal.png)](../assets/showcase/nucleotides-terminal.png)

## Colour by molecular property

**E → Colour scheme** selects a property; **L** can assign different properties to individual selections. Hydrophobicity is residue hydropathy; the potential shown here uses a formal-charge approximation. [Definitions, units and limitations](PROPERTIES.md). For AlphaFold models, pLDDT measures prediction confidence; [open a public model](DOWNLOADS.md).

### Hydrophobicity, residue charge and approximate potential

[![Hydrophobicity, residue charge and approximate potential](../assets/showcase/properties.png)](../assets/showcase/properties.png)

### Chain A: hydrophobicity; chain B: approximate potential

[![Chain A: hydrophobicity; chain B: approximate potential](../assets/showcase/independent-properties.png)](../assets/showcase/independent-properties.png)

### AlphaFold TNFAIP8L3 model coloured by pLDDT confidence

[![AlphaFold TNFAIP8L3 model coloured by pLDDT confidence](../assets/showcase/plddt.png)](../assets/showcase/plddt.png)

## Materials and glow

The same ubiquitin, camera and cyan colour with Matte and Neon materials. **M** changes materials. Smooth output shows a soft halo; text modes approximate it with coloured dots. [Glow controls](GLOW.md).

[![Matte and Neon](../assets/showcase/glow.png)](../assets/showcase/glow.png)

## Seamless rotation

A smooth full-turn recording of ubiquitin. In **V**, choose **Capture: One full turn** and **Appearance: Smooth render**. Choose Terminal view instead to retain dots or blocks. [Recording steps](ROTATIONS.md) · [Export options](EXPORTS.md).

[![Full-turn GIF](../assets/showcase/pixel-recording.gif)](../assets/showcase/pixel-recording.gif)

---

Examples captured with **proteinview 0.8.17** using public structures. [Inputs, exact settings and regeneration](../assets/showcase/SOURCES.md).
