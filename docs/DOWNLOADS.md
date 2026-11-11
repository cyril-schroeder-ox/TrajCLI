# Download AlphaFold / RCSB structures

[Guide index](README.md) · [Getting started](GETTING_STARTED.md)

Use **Ctrl+O** inside the viewer, or `--fetch` from the shell, to open a public model.
The D Download folder setting controls export delivery to your computer;
it is separate from fetching structures.

## Inside the viewer

Press **Ctrl+O**, keep Operation set to Replace system, and move to the topology
field. **Ctrl+U** clears it. Enter `1UBQ`, `P69905` or `AF-P69905-F1`, then Enter
to resolve/download the model. Review its cached path and confirm with Enter.
The new molecule replaces the old one after successful loading; failed or
cancelled loading keeps the old view. Esc goes back or cancels.

For local files or additional trajectories, see [Loading inputs](INPUTS.md).

## From the shell

Public structure downloads work in the normal build using Python's standard
library and HTTPS certificate verification. No optional Rust HTTP runtime is
needed.

```sh
trajcli --fetch 1UBQ --local
trajcli --fetch P69905 --local
trajcli --fetch AF-P69905-F1 --color plddt --local
```

## Confidence colours

Four-character IDs use RCSB PDB. UniProt accessions use AlphaFold DB's API to
resolve its current model URL; model-version numbers are not hardcoded.
A bare accession selects its canonical sequence even if isoform models are also
returned. Isoforms work as `P78369-2` or `AF-P78369-2-F1`. If several fragments
exist for the same sequence, specify the exact AF entry. AlphaFold downloads
start with pLDDT colours; RCSB downloads start with chain colours. An explicit
`--color` overrides this choice. pLDDT is prediction confidence, not an
experimental temperature factor or proof of accuracy.

| pLDDT | Native colour | Confidence |
| --- | --- | --- |
| 90–100 | Dark blue | Very high |
| 70 to <90 | Light blue | Confident |
| 50 to <70 | Yellow | Low |
| <50 | Orange | Very low |

[See a confidence-coloured model](GALLERY.md#retrieve-public-structures).

## Cache and saved views

Downloads are bounded to 64 MiB and retained as content-addressed mmCIF files
in `$XDG_CACHE_HOME/trajcli/structures` (normally
`~/.cache/trajcli/structures`). Saved visualizations refer to that persistent
snapshot. Deleting the cache breaks those references. Network errors leave
previously downloaded models intact. Launcher `--plan` does not download;
its atom count for an unfetched model is explicitly labelled as an estimate.


Primary service documentation:
[RCSB downloads](https://www.rcsb.org/docs/programmatic-access/file-download-services),
[AlphaFold DB API](https://alphafold.ebi.ac.uk/api-docs).
