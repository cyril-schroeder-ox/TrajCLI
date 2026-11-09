# Automatic session backup

In **D settings**, enable **Automatic backup** and choose an interval with
Left/Right. The initial interval is five minutes. Preferences are remembered on
the viewer host; automatic backup is disabled for new installations.
**Back up now** writes immediately, including when the timer is disabled.

The normal compressed visualization format stores the camera, frame, display,
representations, colours, named groups, exact atom memberships, materials and
referenced topology/trajectory paths. Input data are referenced, not embedded.
Keep those files available. Rotations and trajectory playback retain their
play/pause state while automatic capture runs.

Only one rolling file is kept:
`$XDG_STATE_HOME/proteinview/latest-session.pvstate.json.gz`, or
`~/.local/state/proteinview/latest-session.pvstate.json.gz`.
An atomic replacement preserves the last good backup if writing fails.
Multiple viewers on one account share this file; the last completed save wins.
Named versions saved in S are independent.

```sh
pv --backup
pv topology.tpr trajectory.xtc --backup --local
```

`--backup` restores the latest backup and reopens its source files. Explicit
input paths must match the backed-up session. It does not enable the timer.
In an existing viewer, **S → Latest automatic backup → Ctrl+O: load view**
restores it. The existing **a: apply settings** action applies the visualization
to the current files/frame instead. Esc closes the window.

Backup preferences live in `$XDG_CONFIG_HOME/proteinview/backup.json`, or
`~/.config/proteinview/backup.json`. The D window shows the last save result;
reader/selection operations finish before a pending backup starts. The timer
does not queue overlapping saves or keep historical backup files.
