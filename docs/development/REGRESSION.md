# Regression checks

[Guide](../README.md) · [Keyboard reference](../KEYBOARD.md)

The complete keyboard and feature references share `assets/guide-reference.json`
with the in-app guide. Rust tests check that every viewport action appears once
and that both layout defaults match. Regenerate/check the Markdown with:

```sh
python3 scripts/build_guide_references.py --check
python3 scripts/check_docs.py
python3 scripts/check_public_install.py
```

Build the viewer and use a developer Python environment with MDAnalysis, NumPy,
pyte and Pillow to run all maintained terminal regressions:

```sh
python scripts/check_feedback.py --binary /absolute/path/to/trajcli --output /tmp/trajcli-regressions.json
```

The runner uses at most two concurrent sessions, isolates preferences/state in
synthetic fixture directories, and records the exact binary hash plus individual
logs. `--suite looping --suite view_controls` selects particular checks.

The suites cover playback endpoints, one-based seek, selections and recompute,
combined styles and materials, property/element colours, both keyboard layouts,
editable bindings, nested help, text editing, loading/appending, saved views,
backup, export/recording, graphics detection, resizing, wrapping, coordinate export and cancellation, first-run tutorial preferences, and sugar/lipid representations, reversible menu openers and arrow checkboxes,
independent property palettes/defaults, depth-based mouse picking and hover identity.
Rename checks verify legacy Swiss preferences, autosave, tutorial opt-out and saved-view paths without rewriting personal files.
Search/layout checks cover shared wildcard and literal modes, remembered preferences,
Unicode patterns, literal filenames, transactional file choice and compact/expanded
panels above the status banner after resizing. Periodic-image checks cover all three axes, saved display settings and unchanged
reader identity/state. Unit tests compare instancing with an explicit mesh,
including transparency, and cover imported placeholder cells and nested cgroup
memory limits. Recovery tests cover explicit choice/cancellation and login-side
relaunch handoff (including explicit login-side `--local` recovery), scheduler
failure, retained state and normal cleanup. Recovery releases mouse capture
for text selection; OSC 52 output is encoded and emitted only on explicit copy. Actual
1 GiB Slurm validation exercises refusal before a 4K export allocation and
recovery saving; a separate two-allocation PTY test verifies restart/restore.
Python tests exercise bundled mmCIF parsing without Gemmi and
the default GROMACS-style group memberships.
Physical terminal key delivery and live public-service availability remain
separate checks; a simulated PTY cannot establish either.

Also run `cargo test --locked`, `cargo clippy --all-targets -- -D warnings`, and
Python unittest discovery under `tests/trajectory`, `tests/platform` and
`tests/fonts`. The font tests need developer-only fontTools; macOS native metrics
are checked by `scripts/check_macos_font_metrics.swift`. Font installation is
optional and is never triggered by the regression runner.

Looping is the default. **Once** in the playback header is an explicit mode,
restored by saved views or selected with `--no-loop` / Ctrl+L. Tests must preserve
that opt-out as well as verify wrapping in both directions and across appended
sources. Ctrl+L then Space resumes looping from a stopped once-mode endpoint.
