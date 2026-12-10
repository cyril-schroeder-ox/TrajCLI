# Local drawing, remote trajectory reading

The installed Mac launcher provides this backend through
`trajcli --remote SSH_HOST /remote/simulation_directory`. See the
[Mac guide](../../docs/MAC.md) for normal use. The entrypoints in this directory
remain compatibility wrappers for development scripts; runtime code lives in
`scripts/remote/`.

Run the Rust viewer on your own computer, with the Python reader in a
Slurm allocation beside the trajectory. Camera motion and menus are local.
Only selected atom metadata and requested frames cross SSH; trajectory files
stay remote. Streaming zlib compression is on by default and preserves bytes.

```bash
python3 experiments/local_render/launcher.py --remote-host hpc-login --binary /path/to/local/trajcli /remote/production.tpr --trajectory /remote/production.xtc
```

Requires an already authenticated SSH route and the remote TrajCLI/MDAnalysis
installation. The launcher requests one CPU allocation (2 CPUs, 6 GB, one hour)
and cancels only that allocation when the viewer closes. Use `--reader-python`,
`--reader-cpus`, `--reader-memory`, or `--reader-time` to override those defaults.
`--no-stream-compression` allows a comparison without compression.

The launcher first lists topology-specific standard groups, with atom counts.
Press Enter for Protein and Nucleic acids when present, or choose group numbers
or comma-separated names. Water is included only through an explicit selection.
`--list-groups` lists choices and exits; `--initial-groups 'Protein,Ion'` makes
an unattended choice. Selections use the original topology order.

At the initial group prompt, enter **c** to create a custom group. Give it a
name and an MDAnalysis selection (for example, `protein or resname NA CL`).
The selection is checked against the remote topology before any trajectory
atoms are transferred; its atom count and any included water are displayed.
Invalid or empty selections return to the prompt. Select the new group by name
or number, alone or alongside standard groups; overlaps are included once.
You can create several groups. Custom names last for this launch only.
This prompt checks topology-based selections; expressions that need trajectory
coordinates (for example, distance-based `around` selections) require the
viewer’s normal selection tools after loading.
For unattended launches, the `--select 'EXPRESSION'` option accepts
the same selection language directly.

This trial covers remote frame reading, seeking, selections, local controls and
local PNGs. CLI coordinate export is excluded because its destination would be
interpreted remotely. Saved views and backups currently reject remote-only paths during their local
file checks. Interactive file opening and coordinate export are not supported.
Use this mode for inspection and local PNG output; quit with Ctrl+X to skip the normal save-on-exit prompt.
It disables reduced-trajectory cache creation for the trial. Frame decoding,
atom order, PBC, colours and rendering quality use the normal viewer paths.

Selected processed frames are cached in a private temporary local directory,
compressed without changing coordinate bytes, up to 128 MiB by default.
`--frame-cache-mib 0` disables this; `--prefetch-frames 0` disables the default
four-frame read-ahead. Closing or cancelling removes the session cache; after a
forced termination, the next launch removes abandoned owned cache directories.
Selections, layers and state-changing requests disable this cache for the rest
of that reader session so membership changes remain authoritative. An uncached
request can wait for one already-running prefetch request.

SSH latency and bandwidth limit frame delivery and seeks. Camera motion stays
local while a remote frame is loading; it does not remove the network round trip.
