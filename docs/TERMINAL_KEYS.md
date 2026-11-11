# Modified text-editing keys

[Guide index](README.md) · [Keyboard controls](KEYBOARD.md)

Every text field shares the same editor, including filenames, selection expressions,
searches, names and numeric entries. The caret is underlined.

| Key | Effect |
| --- | --- |
| Backspace / Delete | Remove one character before / after the caret |
| Ctrl+Backspace / Ctrl+Delete | Remove the previous / next word or path component |
| Shift+Backspace / Shift+Delete | Clear the entire field, wherever the caret is |
| Ctrl+W | Delete back to the previous word or path component; portable over SSH |
| Ctrl+U | Clear the entire field; portable over SSH |

Word boundaries include whitespace and punctuation such as `/`, `\`, `.`, `_`
and `-`. Repeated word deletion skips separators before removing the next word.
UTF-8 text remains valid. Ordinary Left/Right moves the caret; Ctrl+Left/Right
moves between word boundaries. Tab still completes selection expressions.

## Terminal encoding

ProteinView requests unambiguous modified-key reporting from terminals that
support it, and restores the previous reporting mode on exit. CSI-u and xterm
modified Delete sequences are covered by real PTY tests. Over SSH, keys are sent
as bytes: a terminal that sends identical bytes for Backspace and Shift+Backspace
cannot be distinguished by the remote application.

On Mac, Option+Backspace and Command+Backspace work only when the terminal
forwards distinct key codes. Some profiles send ordinary Backspace for Option
and consume Command locally (which can produce the error sound). Use **Ctrl+W**
and **Ctrl+U** in that case; these are the portable defaults. The viewer cannot
recover a modifier that was never transmitted.

If Apple Terminal does not preserve these modifiers, its profile can assign an
explicit string to each key combination under **Settings → Profiles → Keyboard**.
[Apple's keyboard-profile instructions](https://support.apple.com/guide/terminal/trmlkbrd/mac)
explain the supported customization. The editor accepts these encodings:

| Key combination | String sent (ESC is one escape character) |
| --- | --- |
| Ctrl+Backspace | `ESC[127;5u` |
| Shift+Backspace | `ESC[127;2u` |
| Ctrl+Delete | `ESC[3;5~` |
| Shift+Delete | `ESC[3;2~` |

The Mac font companion changes fonts only; it does not silently replace your
Terminal profile or intercept your keyboard. Physical Apple Terminal key delivery
requires checking on that terminal; the PTY tests verify decoding and editor behavior.
