# Keyboard controls

Each action has one default shortcut. The same action keeps that shortcut across
windows. Uppercase means Shift+letter. Ordinary letters remain available when
entering expressions, names, colours and paths.

## Shared controls

| Key | Action / mnemonic |
| --- | --- |
| Up / Down | Previous / next list item or form field; wrap at either end |
| Home / End in lists | First / last item |
| Left / Right | Change the focused choice or numeric value |
| Space | Toggle a checkbox or group/layer visibility |
| Enter | Edit the selected item or apply/confirm the current form |
| Ctrl+N | **N**ew group, layer, Matte material or saved version |
| Ctrl+D | **D**uplicate a selected group, layer, material or saved version |
| Ctrl+S | **S**ave material choices, or current view over a selected saved version |
| Ctrl+O | **O**pen: viewport → molecule/trajectories; saved views → load a view |
| Ctrl+R | **R**eset the focused choice/value, colour, camera or saved path mode |
| Ctrl+Q | Mesh **Q**uality: Low → Medium → High |
| Ctrl+U | Clear the current text field |
| Ctrl+G | Open the **G**uide/help, retaining the current form |
| Ctrl+F | **F**ind: current menu items/choices, or guide features from the viewport |
| Guide overview: Up/Down, Enter | Select a topic, open details |
| Left / Right in guide details | Previous / next task section; wraps |
| Tab | Complete an expression in the group/layer editors |
| Esc | Cancel an edit or close the window/help |
| Ctrl+C | Ask Save latest backup and quit / Quit without saving / Cancel |
| Ctrl+X | Exit immediately from any window, without a prompt |

Actions apply where supported. Colour targets are fixed: Enter edits their
colour, while c/v transfers a colour between targets. Groups and layers have
editable expressions and support duplication. Enter on a built-in group opens an
editable custom copy. The layer base row has no editor; Space controls visibility.

In Materials, Up/Down selects a group/layer and Left/Right assigns its material.
Enter opens its parameter editor; Defaults / geometry opens global targets and sizes.
Inside that editor, Up/Down selects Target, Preset or a parameter. Arrows change choices;
Enter on a parameter opens exact numeric entry. Ctrl+N creates a named Matte
material; Ctrl+D copies current values. Enter confirms the name and saves the new
material. Ctrl+S persists subsequent material changes. In saved views, Ctrl+N
creates a new file; Ctrl+S offers to replace the selected version with the current
view, with confirmation. Enter confirms filenames in all save forms.

Ctrl+Q changes the scene unless PNG or recording setup is open; those forms own
their quality choice. Output pixels stay separate. Text fields use Ctrl+U to clear;
Ctrl+R resets choices and numeric values instead. Bare q never changes quality.

## Editing text

All text fields share one editor: expressions, names, filenames, search queries,
hex/RGB values and frame/stride entry. The current character is **underlined**;
long text scrolls around the caret.

| Key | Text action |
| --- | --- |
| Left / Right | Move one character |
| Ctrl+Left / Ctrl+Right | Move by word |
| Home / End | Start / end of the field |
| Backspace / Delete | Delete before / after the caret |
| Ctrl+Backspace | Delete the previous word |
| Shift+Backspace/Delete | Clear the entire field |
| Ctrl+U | Clear the entire field reliably in any terminal |

Option/Alt+Backspace and Ctrl+W also accept the usual terminal word-deletion
sequences. Modifier combinations work when the terminal sends distinct key
codes; some terminals send ordinary Backspace for Shift+Backspace/Delete. Ctrl+U remains
available in that case. Ctrl+A / Ctrl+E also move to the start / end.

Up/Down still changes fields or search results; Tab completes the expression at
the caret. In sliders and numeric choices, arrows adjust the value until you
start typing; then they move through that typed value. Leave with Up/Down to
resume slider/choice adjustment.

## Open a window

| Key | Window / mnemonic |
| --- | --- |
| Ctrl+O | **O**pen molecule / append trajectories |
| G | **G**roups / atom selections |
| L | Representation **L**ayers |
| M | **M**aterials, neon glow and geometry |
| E | **E**dit entity/background colours |
| S | **S**aved visualization versions |
| H | **H**igh-resolution PNG |
| V | **V**ideo recording options; stop an active recording |
| D | **D**ownload/export settings |

Esc closes windows. Commands have one default binding; ordinary letters typed
into an expression, name or path remain text.

## Window-specific actions

| Window | Key | Action |
| --- | --- | --- |
| Groups | u | Toggle per-frame **u**pdates for the selected custom group |
| Groups | L | Create a layer from the selected group's expression |
| Group editor | Arrows on Operation | Replace / Add / Remove; edit/duplicate operations stay fixed |
| Layers | Delete | Remove the selected layer |
| Colours / Materials | c / v | Copy / paste selected values between targets |
| Colour picker | Left/Right; Shift+arrows | RGB/hue sliders; larger steps |
| Colour picker | Enter on 2D map | Arrows edit saturation/brightness; Enter returns, Esc undoes |
| Named colours / Maps | Type a name | Filter swatches; Up/Down chooses, Enter applies, Esc cancels |
| Layer editor | Enter on Representation | Manage styles; Space adds/removes, Enter edits a style, Esc undoes list changes |
| Layers | Enter on Colour | Open the shared RGB / 2D / named-colour picker |
| Colours | Shift+R | **R**andom colour |
| Saved views | a | **A**pply settings to current files/frame |
| Saved views | Shift+O | Re**o**pen the input files recorded in the state |
| Saved views | p | Relative/absolute input **p**aths for the next save |
| Export form | Arrows on Appearance | Terminal view / Smooth render |
| Download settings | Enter on Download folder | Open local folder setup |
| Replace-file prompt | Left/Right, then Enter | Choose Yes/No and confirm; No starts selected |

## Viewport and playback

| Key | Action |
| --- | --- |
| Space | Play/pause |
| R / F | Reverse / forward playback |
| Ctrl+L | Toggle trajectory **l**ooping |
| comma / period | Previous / next frame |
| PageUp / PageDown | Back / forward ten frames |
| Home / End | First / last frame |
| t | Seek to a displayed, 1-based frame number |
| Ctrl+T | Enter frame stride (**t**ime step) |
| 3 / 4 | Halve / double stride |
| 1 / 2 | Slower / faster playback |
| 0 | Stop playback |
| A | Toggle trajectory **a**lignment |
| X / Y / Z | Toggle rotation about the named axis |
| 7 / 8 / 9 | Toggle reverse X / Y / Z rotation |
| 5 / 6 | Slower / faster rotation |
| z | Stop rotation |
| Left / Right | Rotate left/right |
| Up / Down | Rotate about the model X axis |
| j / k | Roll forward/backward about the screen horizontal axis |
| Ctrl+A | Show/hide system axes; D changes their position |
| u / i | Roll left/right |
| w / s / a / d | Pan up/down/left/right |
| + / - | Zoom in/out |
| O | Centre and fit the scene |
| P | Pin/track the geometry centre |
| Ctrl+R | Reset and fit the camera |
| o | Orthographic/perspective projection |
| Q | Toggle mouse capture |
| N | Choose a DNA/RNA nucleotide style with fuzzy search |
| m | Cycle text render **m**ode: Braille → FineDots → Octant → Quadrant → shaded → ASCII |
| v | Cycle molecular representation |
| Ctrl+P | Toggle native **P**ixel graphics when automatically detected |
| c / C | Cycle colour scheme / chain palette |
| b | Toggle **b**orders / silhouettes |
| U | Toggle **u**nlit / flat colours |
| g | Show/hide ligands |
| J | Show/hide hydrogens |
| [ / ] | Previous / next chain |
| B | Show/hide periodic **b**ox |
| f / I | Interface analysis / **i**nteraction lines |
| W | Switch the default recording appearance before recording |

## Find and browse

**Ctrl+F** searches the current menu: groups, layers, colour targets, material
controls/presets, saved views, settings and PNG/recording options. In a layer
editor it finds representation or material choices. In the Open dialog it finds
local files. The named-colour and map browsers search as you type. Enter chooses
a result; Esc returns without applying it. Lists wrap and Ctrl+U clears search.

From the viewport Ctrl+F searches the guide; Ctrl+G opens its compact topic list.
Camera orientation comes first. Up/Down selects a topic, Enter opens details,
Left/Right changes detailed topics, and Esc returns one level at a time.
Search results include feature descriptions, shell examples and active bindings.
Matching ignores case and allows skipped letters: `mesh qlty` finds mesh quality;
multiple words narrow results. Exact/contiguous matches rank first. Enter opens
the relevant topic at the matching text. No search dependency is required.

## Keyboard layouts

Choose **D → Keyboard layout → Left/Right**, or start with
`--keyboard-layout swiss` / `--keyboard-layout english`. This preference is
remembered in `$XDG_CONFIG_HOME/proteinview/keyboard.json` (normally
`~/.config/proteinview/keyboard.json`). English is the initial profile for a new
installation; the user's remembered profile takes precedence. Help and footer
labels follow the active bindings. No default shortcut needs a function key.

| Action | English | Swiss German |
| --- | --- | --- |
| Previous / next chain | [ / ] | Ctrl+Left / Ctrl+Right |
| Zoom in / out | + / - | y / x |

Swiss chain switching uses the directional arrows with Ctrl; zoom uses adjacent
letters. The nearby u/i and j/k roll controls are shared by both layouts.
All other controls are shared. Custom bindings override either profile; there
are no additional aliases for profile-specific keys.

## Screen-relative roll and system axes

**u/i** roll left/right around the viewing axis. The adjacent **j/k** keys roll
forward/backward around the screen horizontal axis, after the current orientation.
This remains correct after compound rotations; ordinary arrows retain the model-axis
rotation controls. Roll changes the camera only, not the source coordinates or PBC.

**Ctrl+A** toggles labelled system axes: X red, Y yellow, Z blue. The triad follows
the camera orientation and defaults to the bottom-right corner. In **D**, choose
**Axes position** with arrows, or Enter for a fuzzy list: top/bottom, left/right,
and all four corners. Ctrl+S remembers the preference; saved views, PNGs and
recordings preserve the widget. It is hidden in very small terminal windows.

From the CLI: `pv structure.pdb --axes --axes-position bottom-right`.
[Terminal text-editing encodings](TERMINAL_KEYS.md) explain modified deletion keys.

## Cancellation

Esc leaves every menu and editor, including invalid text and replacement
prompts. In a nested editor, Esc first returns to its parent. Help preserves the
underlying editor. While recording, Esc closes an open menu first; from the
viewport it stops and discards the recording. Esc also discards a recording
being finalized or waiting for a filename. V stops recording and offers to save.
PNG/video saves already requested continue in the background after Esc closes
their window; success or failure is reported. Normal quit finishes requested
export writes; Ctrl+X exits immediately and can abandon work in progress.

## Custom bindings

Viewport bindings can be changed in `~/.config/proteinview/keys.json`, `--keys FILE`
or `--bind action=key`. Keys accept characters, Ctrl+letter, F1–F12 and named
navigation keys. Each action has one binding; an empty value disables it. Conflicts
are rejected. See [`config/keys.example.json`](../config/keys.example.json).
Shared modal commands stay fixed so a viewport remap cannot change form controls.
