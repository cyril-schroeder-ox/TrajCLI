# Beginner tutorial

The interactive viewer opens a nine-page walkthrough on startup. It introduces
camera/mouse controls, representations and colours, selections and layers,
trajectory playback/PBC, contacts and spin, exports, saved views/backups and help.
Shortcuts use the active keyboard layout and custom bindings.

- **Enter / Right**: next page; Enter on the final page starts viewing.
- **Left**: previous page. **Up/Down**, **PageUp/PageDown**: scroll.
- **Space**: toggle **Don't show again** and remember it immediately.
- **Esc**: start viewing without changing the startup preference.
- **G**: open the full guide. **Ctrl+T inside the guide** reopens the tutorial.

The preference is stored atomically in `proteinview/tutorial.json` in the viewer
host's configuration folder (`$XDG_CONFIG_HOME`, otherwise `~/.config`). It is
separate from keyboard, font, autosave and saved-view settings. On an HPC host it
is remembered on that host. A failed write stays visible and leaves the checkbox
unchanged. Reopen the tutorial and clear the checkbox to enable startup again.

`pv --tutorial` opens it even after opting out; `pv --no-tutorial` skips it for
one launch without changing the remembered choice. Headless exports, metadata,
help/version and panel-server requests do not open it or write its preference.
Developer PTY runs use `PROTEINVIEW_NO_TUTORIAL=1`; the dedicated tutorial suite
explicitly tests normal startup and persistence in isolated configuration folders.

The walkthrough does not install anything. Playback and spin wait while it is
open; existing frames, camera, group membership and scientific calculations stay
intact. Background loading can continue. Use the searchable guide for the complete
[keyboard reference](KEYBOARD.md) and [feature index](FEATURES.md).
