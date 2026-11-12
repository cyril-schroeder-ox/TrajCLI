# Local drawing, remote trajectory reading (experimental)

Run the Rust viewer on your own computer, with its existing Python reader in a
Slurm allocation beside the trajectory. Camera motion and menus are local.
Only selected atom metadata and requested frames cross SSH; trajectory files
stay remote. Streaming zlib compression is on by default and preserves bytes.

```bash
python3 experiments/local_render/launcher.py --remote-host sandpit-tokyo-login --binary /path/to/local/trajcli /remote/production.tpr --trajectory /remote/production.xtc
```

Requires an already authenticated SSH route and the remote TrajCLI/MDAnalysis
installation. The launcher requests one CPU allocation (2 CPUs, 6 GB, one hour)
and cancels only that allocation when the viewer closes. Use `--reader-python`,
`--reader-cpus`, `--reader-memory`, or `--reader-time` to override those defaults.
`--no-stream-compression` allows a comparison without compression.

This trial covers remote frame reading, seeking, selections, local controls and
local PNGs. CLI coordinate export is excluded because its destination would be
interpreted remotely. Saved views and backups currently reject remote-only paths during their local
file checks. Interactive file opening and coordinate export also need transport
work before this becomes a default mode. Use this trial for inspection and local
PNG output; quit with Ctrl+X to skip the normal save-on-exit prompt.
It disables reduced-trajectory cache creation for the trial. Frame decoding,
atom order, PBC, colours and rendering quality use the normal viewer paths.

Measurements are PTY response timings, not physical monitor paint. SSH still
limits frame delivery and seeks. Local drawing is useful for camera motion
while a remote frame is loading; it does not remove the network round trip.
