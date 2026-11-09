# Download AlphaFold / RCSB structures

[Guide index](README.md) · [Getting started](GETTING_STARTED.md)

Use `--fetch` from the shell to open a new viewer with a public model.
The D Download folder setting controls export delivery to your computer;
it is separate from fetching structures.

## Open a public structure

Public structure downloads work in the normal build using Python's standard
library and HTTPS certificate verification. No optional Rust HTTP runtime is
needed.

```sh
pv --fetch 1UBQ --local
pv --fetch P69905 --local
pv --fetch AF-P69905-F1 --color plddt --local
```

## Confidence colours

Four-character IDs use RCSB PDB. UniProt accessions use AlphaFold DB's API to
resolve its current model URL; model-version numbers are not hardcoded.
If several fragments exist, specify the exact AF entry. AlphaFold downloads
start with pLDDT colours; RCSB downloads start with chain colours. An explicit
`--color` overrides this choice. pLDDT is prediction confidence, not an
experimental temperature factor or proof of accuracy.

## Cache and saved views

Downloads are bounded to 64 MiB and retained as content-addressed mmCIF files
in `$XDG_CACHE_HOME/proteinview/structures` (normally
`~/.cache/proteinview/structures`). Saved visualizations refer to that persistent
snapshot. Deleting the cache breaks those references. Network errors leave
previously downloaded models intact. Launcher `--plan` does not download;
its atom count for an unfetched model is explicitly labelled as an estimate.


Primary service documentation:
[RCSB downloads](https://www.rcsb.org/docs/programmatic-access/file-download-services),
[AlphaFold DB API](https://alphafold.ebi.ac.uk/api-docs).
