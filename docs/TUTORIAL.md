# Beginner tutorial

The interactive viewer opens a nine-page walkthrough on startup. It introduces
camera/mouse controls, representations and colours, selections and layers,
trajectory playback/PBC, contacts and spin, exports, saved views/backups and help.
Shortcuts use the active keyboard layout and custom bindings.

On Mac, run `trajcli` to choose **Files on this Mac** or **Files over SSH**.
SSH mode draws locally and reads selected atoms and requested frames remotely;
the full trajectory stays remote. See the [Mac launcher guide](MAC.md).

Before the viewer opens, launcher prompts support **Left/Right** and
**Backspace** for editing. **Up** recalls the suggested value or earlier input;
**Down** moves forward through session history. **Enter** accepts the bracketed
default without editing it. These controls also work in initial-group prompts.
Within the tutorial itself, the arrow keys navigate pages as described below.

In the viewer, press `/` for the command bar. Enter an ordinary command such as
`box off`, or use `ask hide the periodic box` with the request on the same line
as `ask`. Natural-language requests require local Ollama. Review the proposed
commands, then Enter applies them; Esc discards them. One `undo` reverts a request.
**Ctrl+R** in the command bar retries the last language request and presents a new
review. To undo an applied request, enter `undo`, or close text entry with Esc
and press **Ctrl+Z**; **Ctrl+Y** redoes it.
`ask mode on` keeps the bar in natural-language mode with an **Ask >** prompt.
Requests then need no prefix. Esc or `ask mode off` returns to ordinary commands;
reviewed commands remain literal and Enter applies them.

- **Enter / Right**: next page; Enter on the final page starts viewing.
- **Left**: previous page. **Up/Down**, **PageUp/PageDown**: scroll.
- **Space**: toggle **Don't show again** and remember it immediately.
- **Esc**: start viewing without changing the startup preference.
- **G**: open the full guide. **Ctrl+T from any window** opens/closes the tutorial.

The preference is stored atomically in `trajcli/tutorial.json` in the viewer
host's configuration folder (`$XDG_CONFIG_HOME`, otherwise `~/.config`). It is
separate from keyboard, font, autosave and saved-view settings. On an HPC host it
is remembered on that host. A failed write stays visible and leaves the checkbox
unchanged. Reopen the tutorial and clear the checkbox to enable startup again.

`trajcli --tutorial` opens it even after opting out; `trajcli --no-tutorial` skips it for
one launch without changing the remembered choice. Headless exports, metadata,
help/version and panel-server requests do not open it or write its preference.

The walkthrough does not install anything. Playback and spin wait while it is
open; existing frames, camera, group membership and scientific calculations stay
intact. Background loading can continue. Use the searchable guide for the complete
[keyboard reference](KEYBOARD.md) and [feature index](FEATURES.md).

Choice and checkbox rows accept Left/Right; Space remains a checkbox shortcut.
Menu opening shortcuts also return from their menus. Printable shortcut letters
remain ordinary text when a filename, expression or search field has focus;
use Esc there. Ctrl+F opens/closes list search. FineDots/Octant fonts ship in the
package. The full Mac installation switches the Terminal tab font per session
and restores it on exit; other terminal apps use their configured font.

**Ctrl+T** opens/closes this tour from any window. **Ctrl+K** sets the playback
stride. Old exported default key maps are migrated on reading; their files are
not rewritten. Ctrl+F/O/N/D/S/U/Y are reserved for shared menu/text actions.
