# All keyboard shortcuts

[Guide](README.md) · [All functionalities](FEATURES.md)

The same complete reference is in **Ctrl+G → All keyboard shortcuts**. That
page shows your active layout and custom bindings; this page lists defaults.
Uppercase means **Shift+letter**. Menu commands apply only in the stated context;
ordinary letters in text fields remain text. No default needs a function key.

Start with camera controls, then playback and appearance. Menu-specific commands
and text editing follow; guide navigation and quitting are at the end.

## Camera and orientation

| Key | Action / context |
| --- | --- |
| h | Hide/restore interface text and labels; keep molecules and controls active in the full terminal. Explicit menus remain available. |
| O | Centre and fit the scene. |
| P | Track the geometry centre. |
| Ctrl+R | Reset and fit the camera. |
| + (English); y (Swiss German) | Zoom in. |
| - (English); x (Swiss German) | Zoom out. |
| o | Switch orthographic/perspective projection. |
| Ctrl+B | Toggle screen-fixed / molecule-fixed rotation axes; applies to rotation keys, mouse and continuous spin. |
| left | Rotate left about the chosen Y axis. |
| right | Rotate right about the chosen Y axis. |
| up | Rotate up about the chosen X axis. |
| down | Rotate down about the chosen X axis. |
| Shift+Left | Roll left about the chosen Z axis. |
| Shift+Right | Roll right about the chosen Z axis. |
| w | Pan up. |
| s | Pan down. |
| a | Pan left. |
| d | Pan right. |
| Q | Toggle mouse capture; left-drag rotates, right/middle-drag pans, wheel zooms. |
| Ctrl+A | Show/hide labelled X/Y/Z axes; position is set in D. |
| Ctrl+E | Open/close mouse selection: chain/residue/side-chain/atom granularity, optional hover identity, colours, representations and named groups. Text editors retain Ctrl+E to move to the end. |
| p | Start selecting at the size shown; press again while selecting to cycle Chain → Residue → Side chain → Atom. Current mode stays in the bottom bar; Esc in the main view clears all picks and returns to rotation. Menus close first and preserve picks. |
| k | Keep accumulated picks and return to rotation; press again to resume adding picks at the same selection size. Esc in the main view clears all picks. Menus and text editors retain their own controls. |
| / | Open the command bar; Enter runs a command, Up/Down recalls history, Esc closes it. |
| Ctrl+R | In the command bar, retry the last natural-language request. A new interpretation is always shown for review; the scene stays unchanged. |
| Ctrl+Z | Undo the last view or selection change. History retains up to 50 actions; each mouse drag counts once. Text editors keep their own controls. |
| Ctrl+Y | Redo an undone change. In the H menu, Ctrl+Y retains coordinate export. |
| Ctrl+Shift+Z | Redo when the terminal reports Shift separately; Ctrl+Y is the portable alternative. |

## Continuous rotation

| Key | Action / context |
| --- | --- |
| X | Toggle forward X rotation. |
| Y | Toggle forward Y rotation. |
| Z | Toggle forward Z rotation. |
| 7 | Toggle reverse X rotation. |
| 8 | Toggle reverse Y rotation. |
| 9 | Toggle reverse Z rotation. |
| 5 | Halve rotation speed. |
| 6 | Double rotation speed. |
| z | Stop all rotation, retaining the current orientation. |

## Playback and frames

| Key | Action / context |
| --- | --- |
| space | Play/pause the trajectory. |
| F | Play forward. |
| R | Reverse playback direction. |
| Ctrl+L | Toggle loop / once. The header shows the active mode; once stops at the endpoint. Saved views retain it. |
| comma | Previous frame. |
| period | Next frame. |
| pageup | Back ten frames. |
| pagedown | Forward ten frames. |
| home | First frame. |
| end | Last frame. |
| t | Seek to a displayed frame, numbered from 1. |
| 1 | Reduce playback speed. |
| 2 | Increase playback speed. |
| 0 | Set playback speed to zero. |
| Ctrl+K | Enter playback frame stride. |
| 3 | Halve playback stride. |
| 4 | Double playback stride. |
| A | Toggle alignment when configured. |

## Appearance and analysis

| Key | Action / context |
| --- | --- |
| v | Cycle Backbone, Tube, Cartoon, NewCartoon, Wireframe and Surface. |
| m | Cycle Braille, FineDots, Octant, Quadrant, shaded (HD) and ASCII. |
| Ctrl+P | Toggle native pixel graphics when the terminal supports them. |
| c | Cycle the colour scheme. |
| C | Cycle the native chain palette. |
| b | Toggle borders/silhouettes. |
| U | Toggle flat/unlit colours. |
| J | Show/hide hydrogen atoms. |
| g | Show/hide loaded ligands and ions. |
| B | Show/hide the periodic cell, preserving the camera. |
| [ (English); Ctrl+Left (Swiss German) | Select the previous chain. |
| ] (English); Ctrl+Right (Swiss German) | Select the next chain. |
| f | Analyse/toggle the selected chain's interface. Esc closes the right-hand contacts panel or cancels pending analysis. |
| I | Toggle classified interaction lines. |
| Ctrl+W | Show periodic copies along cell vectors X/a, Y/b and Z/c; display only, up to 27 cells. |

## Open windows and export

| Key | Action / context |
| --- | --- |
| G | Open groups and atom selections. |
| L | Open representation layers. |
| M | Open materials by group, presets and geometry controls. |
| E | Open colours, element palette and colormaps. |
| N | Choose a DNA/RNA style with fuzzy search. |
| S | Open saved visualization versions. |
| H | Open PNG export; Ctrl+Y there opens molecular coordinate export. |
| V | Open recording setup; stop an active recording and offer to save. |
| W | Switch the next recording's Terminal view/Smooth render appearance. |
| D | Open viewer settings, keyboard bindings, backups and download setup. |

## Open inputs and shared menu commands

| Key | Action / context |
| --- | --- |
| Ctrl+O | Viewport: open a molecule or append trajectories. Review file order before loading. |
| Up / Down | Move between list entries or form fields; most lists wrap. |
| Home / End | First/last list entry when no text field is being edited. |
| Left / Right | Change a focused choice or slider; in text, move the caret. Right also opens navigation-only submenu rows, including General/molecule defaults in Materials, Colours, Element colours, palette/map editing, Keyboard bindings and guide topics. |
| Space | Toggle a checkbox, selected group's visibility or layer visibility. |
| Enter | Edit/choose the selection, apply a form, or confirm a reviewed action. |
| Ctrl+N | Create a group, layer, named Matte material or saved view where supported. |
| Ctrl+D | Duplicate a group, layer, material or saved view where supported. |
| Ctrl+S | Save material/settings choices or overwrite a selected saved view with confirmation. |
| Ctrl+R | Reset the focused choice, parameter or colour; viewport resets the camera. |
| Ctrl+Q | Cycle Low/Medium/High mesh quality. PNG/recording setup owns its export quality. |
| Esc | Cancel the current edit or return one level; while recording in the viewport, discard the recording. |

## Groups and representation layers

| Key | Action / context |
| --- | --- |
| Ctrl+F | Find a group/layer or representation/material choice in its editor. |
| u | G list: toggle per-frame recomputation of a custom group. |
| L | G list: create a layer from the selected group's expression. |
| Tab | Complete a selection expression at the caret in G or L; never changes fields. |
| Left / Right | G editor Operation: Replace/Add/Remove. Recompute: choose off/on. |
| Space | G editor Recompute: toggle off/on. Built-in group membership remains fixed. |
| Delete | L list: remove the selected layer; the base row cannot be deleted. |
| Enter | L editor Representation: open the combined-style checklist. |
| Space | Style checklist: add/remove a style; the last remaining style stays. |
| Enter | Style checklist: select that style's independent appearance controls. |
| Esc | Style checklist: undo the pending style-list changes. |
| Left / Right | L editor Appearance for/Representation: choose a combined style; other choices adjust that style. |
| Enter | L editor Colour: open the shared colour picker; apply returns to the layer form. |

## Colours and element palette

| Key | Action / context |
| --- | --- |
| Ctrl+F | E: find a target, an element, or named colours from the picker. |
| c / v | E entity targets: copy/paste their colour. |
| Shift+R | E entity targets: choose a random colour. |
| Ctrl+R | Reset the selected entity/element colour; on Colour map restore Native colours. |
| Ctrl+S | Element palette: remember the current palette as the default for future sessions. |
| Enter / Right | Open a target/element's picker or browse named colours and colormaps. |
| Up / Down | Picker: choose Named colours, Hex, RGB channels, Hue or the 2D map. |
| Left / Right | Picker: adjust RGB by 1 or hue by 1 degree. |
| Shift+Left / Shift+Right | Picker: larger RGB/hue steps of 10. |
| Enter / Right | On the 2D map: enter arrow-driven saturation/brightness editing; Enter finishes it. |
| Left / Right / Up / Down | While editing the 2D map: change saturation/brightness. |
| Esc | Undo a map edit, cancel the picker preview, or return to the parent menu. |
| Type a name | Named-colour/map browsers: fuzzy-filter swatches; Up/Down selects, Enter applies. |

## Materials and geometry

| Key | Action / context |
| --- | --- |
| Ctrl+F | Find a group/layer, material control or preset. |
| Left / Right | M group list: assign a material, including Inherit. |
| Enter | M group list: open material parameters; General opens whole-view controls; molecule defaults open type-specific controls. Right also opens General and molecule defaults; group/layer rows retain preset cycling. |
| Up / Down | Parameter editor: select Target, Preset, a material parameter or a geometry control. |
| Left / Right | Adjust the focused slider/choice; Shift uses larger steps. |
| Enter | On a parameter: type an exact value, then Enter applies it. |
| Ctrl+N | Create a named material from neutral Matte values. |
| Ctrl+D | Duplicate the current material into a separate named preset. |
| c / v | Copy/paste material values between targets. |
| Ctrl+S | Save the material library/choices on the viewer host. |
| Ctrl+R | Reset the focused material field; in the group list restore Inherit. |

## Saved views and backups

| Key | Action / context |
| --- | --- |
| Ctrl+F | Find a saved version. |
| Ctrl+N | Save the current view as a new compressed state file. |
| Ctrl+D | Duplicate the selected saved version. |
| Ctrl+S | Replace the selected version with the current view, with confirmation. |
| Ctrl+O | S list: load a view in this session. In Save new: enter an explicit destination path. |
| a | Apply the selected state's settings to the current inputs/frame. |
| Shift+O | Reopen the topology/trajectories referenced by the selected state. |
| p | Choose relative/absolute input paths for the next save. |
| Ctrl+R | Restore relative input paths for the next save. |
| Enter | Confirm a save filename or reviewed load action. |
| Left / Right, Enter | File-replacement prompt: choose Yes/No and confirm; No is initially selected. |

## PNG, recording and viewer settings

| Key | Action / context |
| --- | --- |
| Ctrl+F | Find PNG/recording options or viewer settings. |
| Up / Down | Select an export/settings field. |
| Left / Right | Change resolution, mesh quality, appearance, capture mode, axis, frame count/rate or other numeric choice. |
| Ctrl+Q | In H/V setup: change that export's mesh quality independently of output pixels. |
| Ctrl+R | Reset the focused PNG/recording/settings value where supported. |
| Space | Toggle PNG transparency or a settings checkbox. |
| Enter | PNG form: export. Recording setup: start capture. Filename form: save. |
| Esc | Cancel setup, cancel a full-turn render, or discard an unsaved recording. Nested menus close first. |
| Left / Right | D Keyboard layout: switch English/Swiss German and remember the choice. |
| Enter | D Keyboard bindings: edit/import/export the current viewport binding map. |
| Enter | D Download folder: request local download setup. D Back up now: write the rolling session backup. |
| Enter | D Axes position: open the fuzzy position picker. |
| Ctrl+S | D: save rendering choices for later sessions. |

## Keyboard binding editor

| Key | Action / context |
| --- | --- |
| Ctrl+F | Find an action by name, description or its current shortcut; in a path field browse local JSON files. |
| Enter / Right | Edit the selected action; type one key name, then Enter validates and remembers it. |
| Ctrl+U, Enter | In an action's key field: clear it and disable that binding. |
| Ctrl+R | Reset the selected action to its current layout's default. |
| Ctrl+O | Import a JSON binding file; review all changes before Enter applies them. |
| Ctrl+S | Export the current complete binding map to a shareable JSON file. |
| Esc | Cancel editing/import review or return to viewer settings. Invalid/conflicting maps leave active bindings unchanged. |

## Text editing in every field

| Key | Action / context |
| --- | --- |
| Left / Right | Move the underlined caret one character. |
| Ctrl+Left / Ctrl+Right | Move to the previous/next word or path component. |
| Home / End | Move to the start/end of the field. |
| Backspace / Delete | Delete one character before/after the caret. |
| Ctrl+Backspace / Ctrl+Delete | Delete the previous/next word, stopping at punctuation or path separators. |
| Shift+Backspace / Shift+Delete | Clear the whole field, if the terminal sends distinct modified-key codes. |
| Ctrl+U | Clear the whole field reliably. |
| Ctrl+A / Ctrl+E | Terminal editor compatibility: start/end of field. |
| Ctrl+Home / Ctrl+End | Terminal editor compatibility: start/end of field. |
| Alt+Left / Alt+Right | Terminal editor compatibility: previous/next word. |
| Alt+Backspace / Alt+Delete | Delete the previous/next word when the terminal forwards Alt (Option on Mac). |
| Ctrl+W / Ctrl+H | Delete the previous word or path component. Ctrl+W is the portable SSH shortcut. |

## Guide, search and quitting

| Key | Action / context |
| --- | --- |
| Ctrl+G | Open the guide; standard Ctrl+G works from menus while viewport remaps stay out of text fields. Shared control; not rebound in the viewport editor. |
| escape | Guide: return from details to topics, or close the topic overview. Shared control; not rebound in the viewport editor. |
| Ctrl+C | Open Save latest backup and quit / Quit without saving / Cancel. Shared control; not rebound in the viewport editor. |
| Ctrl+X | Exit immediately without a prompt; pending writes can be abandoned. Shared control; not rebound in the viewport editor. |

## Guide and fuzzy-search navigation

| Key | Action / context |
| --- | --- |
| Ctrl+F | From the viewport: search the guide. In a menu: search that menu. In help: edit the guide search. |
| Type text | Fuzzy search ignores case, accepts skipped letters and favours exact/contiguous matches. |
| Up / Down | Choose a guide topic/search result; wraps. |
| Enter | Open the chosen topic/result or accept a finder choice. |
| Left / Right | Guide detail page: previous/next topic; wraps. |
| PageUp / PageDown | Scroll guide details or page supported lists/results (G and generic fuzzy finders). |
| Home / End | Guide browsing: first/last topic or scroll position. While typing a search query: start/end of the query. |
| Ctrl+U | Clear a search query. |
| Esc | Leave search first, then details, then the guide; the underlying editor is preserved. |
| Ctrl+T | Open/close the beginner tutorial from any window. Tutorial: Enter/Right next, Left back, Up/Down scroll, Space remembers Don't show again, Esc starts viewing, G opens the guide. |
| D → Search wildcards | Left/Right toggles wildcard searches everywhere: * matches zero or more characters, ? one. On by default and remembered; ordinary queries stay fuzzy. Molecular selection expressions keep MDAnalysis syntax. |

## Custom bindings

Open **D → Keyboard bindings**. **Enter** edits an action; enter a character,
`Ctrl+letter`, `Shift+Left/Right`, a named navigation key or `F1`–`F12`. **Ctrl+U**, then Enter
disables it. **Ctrl+R** restores that action’s layout default. Each action
has one binding; collisions and unsupported keys are rejected before saving.
Guide/quit/cancel controls stay fixed (Ctrl+G, Ctrl+C, Ctrl+X, Esc);
Ctrl+F/Open Ctrl+O and mesh-quality Ctrl+Q are reserved shared commands.

**Ctrl+O** imports a JSON map and previews changes before applying it.
Unspecified actions use the current layout’s defaults. **Ctrl+S** exports the
complete active map for sharing; replacing an existing export requires confirmation.

Applied edits/imports take effect immediately and are remembered in
`$XDG_CONFIG_HOME/trajcli/keys.json` (normally `~/.config/trajcli/keys.json`).
Explicit `--keys FILE` or `--bind action=key` options take precedence at the next
launch. Shared menu and text-editing controls stay fixed.

Choose English/Swiss German in **D → Keyboard layout** or `--keyboard-layout`.
The in-app guide and footer follow the active bindings. [Example file](../config/keys.example.json).

## Cancellation and terminal delivery

Esc returns one level at a time. Requested PNG/video writes can continue after
their menu closes; immediate exit may abandon them. Quit normally to finish writes.
Modified Backspace/Delete depend on the terminal sending distinct codes;
**Ctrl+U** always clears a field. [Terminal key encodings](TERMINAL_KEYS.md).
