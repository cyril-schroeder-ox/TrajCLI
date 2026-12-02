# Saved visualization versions

Press **S** to save or restore named views. The default folder is
`trajcli-views/` in the working directory. Each name creates a separate
`.pvstate.json.gz` file, so `overview`, `binding-site` and `presentation-v2` remain
independent versions.

| Control | Action |
| --- | --- |
| Ctrl+N | Save a new named version, or enter a path |
| Ctrl+S | Save current view over the selected version (confirmation required) |
| Up / Down | Choose a saved version |
| Ctrl+O | Restore its exact view, or enter a path on New |
| a | Apply its settings to the current files and frame |
| Shift+O | Reopen the topology/trajectory referenced by the saved version |
| Ctrl+D | Duplicate the selected version |
| p | Choose relative or absolute input paths for the next save |
| Ctrl+R | Reset path mode to relative |
| Escape | Close |

If no version is selected, `a` and `Shift+O` ask for a state-file path. Replacing an
existing version requires pressing Enter again after the overwrite message.
Writes are atomic; an incomplete write does not replace an existing state file.

```sh
trajcli --load-state trajcli-views/binding-site.pvstate.json.gz --local
trajcli production.tpr production.xtc --apply-state trajcli-views/overview.pvstate.json.gz --local
```

The first command reopens the saved inputs and frame. The second retains the
specified files and current frame (`--frame N` may choose it), resolves saved
selection expressions against them, then applies the saved camera and appearance.
The same flags work on the `trajcli` binary directly. The launcher resolves
saved paths before choosing its Slurm resources.

## Contents and portability

A version records the camera orientation, target, pan, zoom, projection, distance
and spin settings; renderer; molecular representation; background, chain, residue,
ligand and ion colours; representation layers and their visibility, colours and
material values and atom/bond size multipliers; hydrogen/bond/detail controls; periodic-box and ligand visibility;
custom material definitions and active materials; and playback speed, direction,
stride and looping. Restores start paused at the saved frame. Spin settings are
retained, and the view is frozen while its saved-view menu is open.

For trajectory/selection-backed scenes it also records exact original atom
indices, named groups and their fixed/live recomputation flags, selection
operations, coordinate origin, alignment reference, PBC reconstruction settings,
and static layer memberships. Secondary-structure labels are small per-residue
values, not cached cartoon geometry. Interface results are recomputed for the
restored frame rather than loaded as stale analysis results.

**Load exact view** checks topology atom identities/order before restoring frozen
memberships. **Apply settings** resolves expressions afresh, including groups that
were frozen in the original scene; this avoids carrying unrelated atom indices
to a different topology. Colour selectors follow matching chain/residue names;
unmatched colour selectors have no effect. Original data files are never edited.

Relative topology/trajectory paths are resolved against the state file's folder,
not the shell's current directory. Copy the state and its referenced directory
layout together, or use Apply settings with relocated inputs. Files are references:
trajectories, coordinates and rendered meshes are not embedded. Large frozen atom
groups increase JSON size. Saves use gzip compression, which is particularly effective for repeated atom indices and labels; decompression is automatic. Plain JSON states remain readable. The limit is 64 MiB of decompressed JSON.

The same terminal dimensions/font reproduce the saved text view. Window resizing
adapts zoom using the viewer's existing resize policy. A state does not change the
terminal font, colour profile, graphics support or host configuration. Pixel modes
still require the terminal capabilities they normally use. Load interactively and
use **H** to export the restored view; the separate headless `--snapshot` and
`--panel-server` paths do not currently accept states.

## Custom materials across sessions

Named copies created with **Ctrl+D** in the **M** menu are saved automatically.
Press **Ctrl+S** in that menu to persist later parameter/preset changes. The library is
loaded automatically from `$XDG_CONFIG_HOME/trajcli/materials.json`, or
`~/.config/trajcli/materials.json` when XDG_CONFIG_HOME is unset/not absolute.
`--materials PATH` selects a different library.

The library is stored on the viewer host, so local and remote installations
have separate libraries. Saved views embed their own definitions and active values. Loading one
imports them into that session, retaining other non-conflicting custom materials;
it does not overwrite the host's shared library unless you explicitly save from
the materials menu. If a material name has changed since a view was saved, the
embedded definition controls that view.
