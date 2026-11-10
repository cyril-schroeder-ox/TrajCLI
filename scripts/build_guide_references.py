#!/usr/bin/env python3
"""Render the two reference pages from the in-app catalogue; --check detects drift."""
import argparse
import json
from pathlib import Path
ROOT = Path(__file__).resolve().parents[1]

def cell(text):
    return text.replace('|', r'\|')

def pages():
    catalogue = json.loads((ROOT / 'assets/guide-reference.json').read_text())
    keyboard = [
        '# All keyboard shortcuts', '',
        '[Guide](README.md) · [All functionalities](FEATURES.md)', '',
        'The same complete reference is in **Ctrl+G → All keyboard shortcuts**. That',
        'page shows your active layout and custom bindings; this page lists defaults.',
        'Uppercase means **Shift+letter**. Menu commands apply only in the stated context;',
        'ordinary letters in text fields remain text. No default needs a function key.', '',
        'Start with camera controls, then playback and appearance. Menu-specific commands',
        'and text editing follow; guide navigation and quitting are at the end.', '',
    ]
    for section in catalogue['shortcuts']:
        keyboard += ['## ' + section['title'], '', '| Key | Action / context |', '| --- | --- |']
        for entry in section['entries']:
            key = entry['key']
            if entry.get('swiss', key) != key:
                key += ' (English); ' + entry['swiss'] + ' (Swiss German)'
            keyboard.append('| ' + cell(key) + ' | ' + cell(entry['description']) + ' |')
        keyboard += ['']
    keyboard += [
        '## Custom bindings', '',
        'Open **D → Keyboard bindings**. **Enter** edits an action; enter a character,',
        '`Ctrl+letter`, `Shift+Left/Right`, a named navigation key or `F1`–`F12`. **Ctrl+U**, then Enter',
        'disables it. **Ctrl+R** restores that action’s layout default. Each action',
        'has one binding; collisions and unsupported keys are rejected before saving.',
        'Guide/quit/cancel controls stay fixed (Ctrl+G, Ctrl+C, Ctrl+X, Esc);',
        'Ctrl+F/Open Ctrl+O and mesh-quality Ctrl+Q are reserved shared commands.', '',
        '**Ctrl+O** imports a JSON map and previews changes before applying it.',
        'Unspecified actions use the current layout’s defaults. **Ctrl+S** exports the',
        'complete active map for sharing; replacing an existing export requires confirmation.', '',
        'Applied edits/imports take effect immediately and are remembered in',
        '`$XDG_CONFIG_HOME/proteinview/keys.json` (normally `~/.config/proteinview/keys.json`).',
        'Explicit `--keys FILE` or `--bind action=key` options take precedence at the next',
        'launch. Shared menu and text-editing controls stay fixed.', '',
        'Choose English/Swiss German in **D → Keyboard layout** or `--keyboard-layout`.',
        'The in-app guide and footer follow the active bindings. [Example file](../config/keys.example.json).', '',
        '## Cancellation and terminal delivery', '',
        'Esc returns one level at a time. Requested PNG/video writes can continue after',
        'their menu closes; immediate exit may abandon them. Quit normally to finish writes.',
        'Modified Backspace/Delete depend on the terminal sending distinct codes;',
        '**Ctrl+U** always clears a field. [Terminal key encodings](TERMINAL_KEYS.md).', '',
    ]
    features = ['# All functionalities', '', '[Guide](README.md) · [All keyboard shortcuts](KEYBOARD.md) · [Gallery](GALLERY.md)', '',
                'The same feature index is in **Ctrl+G → All functionalities**. Each section',
                'below links to a task guide with instructions and limitations.', '']
    for section in catalogue['features']:
        features += ['## ' + section['title'], '', '[Instructions and details](' + section['guide'] + ')', '', '| Feature | What it does |', '| --- | --- |']
        features += ['| ' + cell(e['name']) + ' | ' + cell(e['description']) + ' |' for e in section['entries']]
        features += ['']
    return {'KEYBOARD.md': '\n'.join(keyboard), 'FEATURES.md': '\n'.join(features)}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    args = parser.parse_args()
    for name, text in pages().items():
        path = ROOT / 'docs' / name
        if args.check:
            if path.read_text() != text:
                raise SystemExit('Regenerate ' + name + ': python3 scripts/build_guide_references.py')
        else:
            path.write_text(text)
    print('Guide references match the shared catalogue.' if args.check else 'Updated both guide references.')
if __name__ == '__main__':
    main()
