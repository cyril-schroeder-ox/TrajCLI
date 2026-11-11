# Automatic terminal font

Keep working directly on the HPC:

```sh
trajcli YOUR_INPUT
```

A small helper on the computer displaying the terminal temporarily selects the
bundled geometric font throughout startup, every renderer and all menus. Trajectory access, selections, PBC
and rendering stay on the HPC. No new SSH connection or per-run wrapper is needed.

## Denser dots without smaller text

Press **m** once from Braille to select **FineDots**, or start with
`--render fine-dots`. FineDots uses **3 columns × 5 rows** of independently
addressable dots per character, compared with Braille's 2 × 4. That gives **87.5%
more dot positions in the same screen area**. Camera framing and text size stay
the same. Braille remains the startup default and is still available in the cycle.

FineDots requires the new **TrajCLI Geometry Fine Dots** font on the computer
displaying the terminal. Re-run the terminal-only setup below to update an older
helper. The new helper uses this font throughout the viewer: all 618 original
glyphs, including text and ordinary Braille, are preserved exactly. Only the new
renderer uses the additional dotted alphabet. The original font remains installed.

Use any **even font size from 6 to 20 pt** in macOS Terminal:

```sh
python3 scripts/trajcli-font-companion --install --font-size 10
```

Change `10` to `6`, `8`, `12`, `14`, `16`, `18` or `20` for your preferred text
size. The helper automatically selects the face fitted to that size's integral
character cell. Text keeps its native size; graphics fill the cell with even dot
spacing between neighbouring rows and columns. The shell's original font and
size are restored on exit. Other sizes remain selectable, but may show seams
from Terminal rounding. This fitting targets macOS Terminal's default line spacing;
other terminal applications can use different metrics.

The original 10 pt face also fits 20 pt. Six additional fitted faces cover the
remaining even sizes. Each is about 2.9 MB on disk; dot patterns reuse one circle
outline. No font-building library is needed to install or run the viewer. Text
exports use 240 bytes of reusable dot masks rather than embedding the fonts.

The dot pitch continues across character rows. Visible geometry is kept even
when its depth changes sharply within a character; the nearest depth band is
used only to choose its foreground colour. This prevents artificial horizontal
bands on sloping surfaces without enlarging dots or changing the text font.

## One-time setup

From a Git checkout **on the computer displaying the terminal**, outside SSH:

```sh
git clone https://github.com/cyril-schroeder-ox/TrajCLI.git
cd TrajCLI
python3 scripts/install.py --terminal-only
```

An existing checkout only needs updating before running the Python command.
This installs no local viewer, Rust toolchain, MDAnalysis or video tools. A full
viewer installation can include the helper with `--with-terminal-font`.
Use viewer 0.6.4 or newer for full-session font control and automatic export signals.

Paste the Python command, rather than a script's contents. An interactive zsh
session can interpret the `!` in a pasted `#!/bin/sh` as history expansion.
On macOS, `scripts/enable-terminal-font.command` is also a double-click option.

## macOS Terminal

Setup installs the font in `~/Library/Fonts` and starts a user LaunchAgent.
Allow Terminal automation if macOS asks. The helper changes the selected tab's
font and restores its exact previous font/size when you exit. Inactive viewer
tabs retain the custom font; switching renderers does not change it. It never changes the default profile. Terminal's anonymous per-tab settings are
handled separately from named shared profiles; the helper verifies that those
shared profiles remain unchanged and rolls back if they change. Manual font changes take precedence.

```sh
python3 "$HOME/Library/Application Support/TrajCLI/terminal-helper/bin/trajcli-font-companion" --status
python3 "$HOME/Library/Application Support/TrajCLI/terminal-helper/bin/trajcli-font-companion" --stop
```

`--stop` restores managed tabs and stops this login's helper. To disable future
starts, remove `~/Library/LaunchAgents/org.proteinview.font-companion.plist` after
stopping. The font stays installed. Diagnostics are in
`~/Library/Application Support/TrajCLI/terminal-helper/companion.log`.

Tests cover installation, title detection, multiple windows, manual overrides,
timeouts and recovery. Native font switching needs Terminal Automation permission. `--status` reports
fresh appearance checks and how many selected tabs are verified using the font;
a running helper alone is not treated as proof of successful switching.
Re-running the installer safely updates an existing helper and waits for its
previous instance to stop before registering the replacement.

## GNOME Console (Linux)

This means **Console (`kgx`)**, rather than the separate GNOME Terminal app.
The same setup command installs the font, refreshes Fontconfig and starts the
GNOME Console helper when its desktop APIs are available. To require automatic
setup and report missing dependencies as an error:

```sh
python3 scripts/install.py --terminal-only --terminal-app gnome-console
```

The helper verifies that [Fontconfig resolves the bundled PostScript font](https://fontconfig.pages.freedesktop.org/fontconfig/fontconfig-devel/),
and reads back Console's settings after applying them. A silent fallback is
reported as a setup error. This check runs locally at setup/service startup.

Requires Fontconfig (`fc-match`) and a native GNOME Console installation exposing `custom-font` and
`use-system-font`, system Python with PyGObject and the AT-SPI 2/Pango introspection
bindings, and a running systemd user session. The optional download-folder dialog
also uses GTK 4 Python bindings; `trajcli-sync --configure` offers text-only setup. These desktop libraries may need
installing if your distribution omits the Python bindings. The installer itself
uses no package manager and requires no root access. It checks APIs rather than
distro names. Flatpak-only installations and other terminal apps are not covered
by automatic switching.

Console exposes [one application-wide font setting](https://github.com/GNOME/console/blob/main/data/org.gnome.Console.gschema.xml.in).
**All Console tabs/windows temporarily use the geometric font** while a selected
viewer tab has an advancing title. The helper preserves the previous custom font,
size and system-font preference, including whether each setting was unset.
It restores them after the last visible viewer ends. It does
not modify GNOME's desktop-wide monospace font or settings in other terminal apps.
A deliberate font preference change suspends automatic switching until the viewer
titles disappear.

Window names are read through [GNOME AT-SPI](https://gnome.pages.gitlab.gnome.org/at-spi2-core/libatspi/method.Accessible.get_name.html),
which avoids X11-only window tools and GNOME Shell extensions. The helper reads
only top-level windows belonging to the local `kgx` executable. It never requests
terminal text, command history or widget text. The desktop accessibility bridge
must expose Console's window names; disabled accessibility bridges cannot be
bypassed. No accessibility/security settings are silently changed.

```sh
systemctl --user status proteinview-font-companion.service
python3 "$HOME/.local/share/trajcli/terminal-helper/bin/trajcli-font-companion" --status
journalctl --user -u proteinview-font-companion.service
systemctl --user stop proteinview-font-companion.service
systemctl --user disable --now proteinview-font-companion.service
```

Paths follow XDG standards: helper files under `$XDG_DATA_HOME/trajcli`,
settings journal under `$XDG_STATE_HOME/trajcli`, and the user service under
`$XDG_CONFIG_HOME/systemd/user`. Defaults are `~/.local/share`, `~/.local/state`
and `~/.config`. The font is installed in `$XDG_DATA_HOME/fonts/TrajCLI`.
Empty/relative XDG values use the standard fallback.

**Validation:** automated tests cover leases, multiple windows, preference
restoration, manual overrides, crash recovery and service installation. The
backend follows the upstream Console schema and AT-SPI API. A live GNOME desktop
was unavailable for this round, so native Console switching on X11/Wayland remains
to be checked; headless Linux tests do not establish that result.

## Other terminals and troubleshooting

On an unsupported desktop, setup installs the font and explains manual selection.
Choose **TrajCLI Geometry Fine Dots** in that terminal's font preferences. This depends
on the terminal application, rather than the Linux distro. Supported Kitty/Sixel
pixel graphics provide another font-independent option. The viewer queries support
and cell size at startup on macOS/Linux; Ctrl+P switches to pixels without a
`--fullhd` flag. Braille remains the startup default. Unsupported terminals stay
in text mode instead of labelling a text fallback as pixel graphics.

The viewer publishes a renderer/runtime title once per second, even when paused.
The helper waits for a clock advance before switching; frozen titles release the
font after six seconds. A stale title must advance again before reacquisition.
Normal exit restores the preceding title. `--no-terminal-title` disables the signal.

If switching does not happen, check helper status/permissions and whether the
window title changes during `trajcli`. Custom title overrides, tmux and screen may
suppress the signal and require their own title-forwarding configuration. Never
install the helper on a headless HPC login node: it cannot control your local font.

Helpers have no network listener. Appearance requests select only the fixed bundled
font (TrajCLI Geometry Fine Dots). Settings/export counters use the locally configured download client; no
command, path or arbitrary font comes from a title. Original settings are journalled
before changes so a restarted helper can restore them after a crash. Neither the
Mac nor GNOME helper reads molecular data. Text GIF/MP4 exports include the glyph
atlas directly and need no installed font.

Existing installations retain their previous helper/data directories and service identity so upgrading does not create a second appearance owner. The helper recognises both TrajCLI and older ProteinView window titles. Installed older fonts remain available to active older viewers.
