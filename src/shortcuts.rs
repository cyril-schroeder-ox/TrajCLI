//! Shared modal keyboard policy. Text entry never treats bare letters as commands.
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub const FORM_HINT: &str =
    "Up/Down: field   Left/Right: choice   Space: checkbox   Enter: apply   Esc: cancel";
pub const LIST_HINT: &str =
    "Ctrl+F: find   Ctrl+N: new   Enter: edit   Ctrl+D: duplicate   Space: show/hide   Esc: close";

pub fn normalize(mut key: KeyEvent) -> KeyEvent {
    if key.modifiers.contains(KeyModifiers::SHIFT)
        && let KeyCode::Char(c) = key.code
        && c.is_ascii_lowercase()
    {
        key.code = KeyCode::Char(c.to_ascii_uppercase());
    }
    // Some terminals encode Shift+Tab as Tab plus a modifier.
    if key.code == KeyCode::Tab && key.modifiers.contains(KeyModifiers::SHIFT) {
        key.code = KeyCode::BackTab;
    }
    key
}

pub fn plain(key: KeyEvent) -> bool {
    !key.modifiers
        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER)
}

pub fn ctrl(key: KeyEvent, letter: char) -> bool {
    key.modifiers == KeyModifiers::CONTROL
        && matches!(key.code, KeyCode::Char(c) if c.eq_ignore_ascii_case(&letter))
}

/// Canonical shared commands. Bare letters are never command aliases.
pub fn list_key(key: KeyEvent) -> Option<KeyEvent> {
    let mut key = normalize(key);
    if key.modifiers == KeyModifiers::CONTROL {
        if let KeyCode::Char(c) = key.code
            && "ndsor".contains(c.to_ascii_lowercase())
        {
            key.code = KeyCode::Char(c.to_ascii_lowercase());
            key.modifiers = KeyModifiers::NONE;
            return Some(key);
        }
        return None;
    }
    if !plain(key) {
        return None;
    }
    // Ordinary command letters are not aliases for the control chords.
    if matches!(key.code, KeyCode::Char('n' | 'e' | 'd' | 's' | 'o' | 'r')) {
        return None;
    }
    Some(key)
}

pub fn form_key(key: KeyEvent) -> KeyEvent {
    let mut key = normalize(key);
    if !plain(key)
        && !ctrl(key, 'u')
        && !ctrl(key, 'r')
        && !ctrl(key, 'q')
        && !complete(key)
        && !crate::text_input::editing_key(key)
    {
        key.code = KeyCode::Null;
    }
    if complete(key) {
        key.code = KeyCode::Tab;
        key.modifiers = KeyModifiers::NONE;
    }
    key
}

pub fn complete(key: KeyEvent) -> bool {
    plain(key) && key.code == KeyCode::Tab
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn commands_are_unique_and_do_not_consume_typed_letters() {
        for c in "nedsorq".chars() {
            let typed = KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE);
            assert_eq!(form_key(typed), typed);
            if c != 'q' {
                assert!(list_key(typed).is_none());
            }
            assert!(list_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::ALT)).is_none());
        }
        assert_eq!(
            form_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL)).code,
            KeyCode::Null
        );
        assert!(!complete(KeyEvent::new(
            KeyCode::Char(' '),
            KeyModifiers::CONTROL
        )));
        assert!(complete(KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE)));
        assert!(!complete(KeyEvent::new(KeyCode::F(3), KeyModifiers::NONE)));
        assert_eq!(
            normalize(KeyEvent::new(KeyCode::Tab, KeyModifiers::SHIFT)).code,
            KeyCode::BackTab
        );
    }
}
