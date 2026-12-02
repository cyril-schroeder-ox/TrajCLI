//! Small UTF-8 text editor shared by every text-entry surface.
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers as M};
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span, Text},
};
#[derive(Clone, Copy, Default, Debug)]
pub struct Cursor {
    at: Option<usize>,
    editing: bool,
}
impl Cursor {
    fn pos(&self, s: &str) -> usize {
        let mut p = self.at.unwrap_or(s.len()).min(s.len());
        while !s.is_char_boundary(p) {
            p -= 1;
        }
        p
    }
    pub fn position(&self, s: &str) -> usize {
        self.pos(s)
    }
    pub fn place(&mut self, at: usize) {
        self.at = Some(at);
        self.editing = true;
    }
    pub fn at_end(&self, s: &str) -> bool {
        self.pos(s) == s.len()
    }
    pub fn suggested_line(&self, prefix: &str, s: &str, ghost: &str, width: u16) -> Line<'static> {
        let mut line = self.line(prefix, s, "", width);
        if !self.at_end(s) || ghost.is_empty() {
            return line;
        }
        let mut remaining = usize::from(width)
            .saturating_sub(line.width())
            .saturating_add(1);
        let mut visible = String::new();
        for c in ghost.chars() {
            let mut utf8 = [0; 4];
            let n = Span::raw(&*c.encode_utf8(&mut utf8)).width();
            if n > remaining {
                break;
            }
            visible.push(c);
            remaining -= n;
        }
        if !visible.is_empty() {
            let first = visible.chars().next().unwrap().len_utf8();
            line.spans[3] = Span::styled(
                visible[..first].to_owned(),
                Style::default()
                    .fg(ratatui::style::Color::Gray)
                    .add_modifier(Modifier::UNDERLINED),
            );
            line.spans[4] = Span::styled(
                visible[first..].to_owned(),
                Style::default().fg(ratatui::style::Color::Gray),
            );
        }
        line
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
    pub fn editing(&self) -> bool {
        self.editing
    }
    pub fn finish(&mut self) {
        self.editing = false;
    }
    pub fn handle(
        &mut self,
        s: &mut String,
        key: KeyEvent,
        limit: usize,
        accept: impl Fn(char) -> bool,
    ) -> Option<bool> {
        let p = self.pos(s);
        let ctrl = key.modifiers.contains(M::CONTROL);
        let alt = key.modifiers.contains(M::ALT);
        let plain = !key.modifiers.intersects(M::CONTROL | M::ALT | M::SUPER);
        let mut changed = false;
        let mut next = p;
        match key.code {
            KeyCode::Char('u') if ctrl => {
                s.clear();
                next = 0;
                changed = true;
            }
            KeyCode::Char('k') if ctrl => {
                changed = p < s.len();
                s.truncate(p);
            }
            KeyCode::Char('a') if ctrl => next = 0,
            KeyCode::Char('e') if ctrl => next = s.len(),
            KeyCode::Home if plain || ctrl => next = 0,
            KeyCode::End if plain || ctrl => next = s.len(),
            KeyCode::Left if plain || ctrl || alt => {
                next = if ctrl || alt {
                    word_left(s, p)
                } else {
                    previous(s, p)
                }
            }
            KeyCode::Right if plain || ctrl || alt => {
                next = if ctrl || alt {
                    word_right(s, p)
                } else {
                    following(s, p)
                }
            }
            KeyCode::Backspace | KeyCode::Delete
                if key.modifiers.intersects(M::SHIFT | M::SUPER) =>
            {
                s.clear();
                next = 0;
                changed = true;
            }
            KeyCode::Backspace if plain || ctrl || alt => {
                next = if ctrl || alt {
                    word_left(s, p)
                } else {
                    previous(s, p)
                };
                s.replace_range(next..p, "");
                changed = next != p;
            }
            KeyCode::Char('w' | 'h') if ctrl => {
                next = word_left(s, p);
                s.replace_range(next..p, "");
                changed = next != p;
            }
            KeyCode::Delete if plain || ctrl || alt => {
                let end = if ctrl || alt {
                    word_right(s, p)
                } else {
                    following(s, p)
                };
                s.replace_range(p..end, "");
                changed = end != p;
            }
            KeyCode::Char(c) if plain && !c.is_control() && accept(c) => {
                if s.len() + c.len_utf8() <= limit {
                    s.insert(p, c);
                    next = p + c.len_utf8();
                    changed = true;
                }
            }
            _ => return None,
        }
        self.at = Some(next);
        self.editing = true;
        Some(changed)
    }
    pub fn complete(&mut self, s: &mut String, values: &crate::completion::Values) {
        let mut tail = s.split_off(self.pos(s));
        let before = s.clone();
        crate::completion::complete(s, values);
        if *s != before
            && before
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            let count = tail
                .char_indices()
                .find(|(_, c)| !c.is_alphanumeric() && *c != '_')
                .map_or(tail.len(), |(i, _)| i);
            tail.drain(..count);
            if s.ends_with(' ') && tail.starts_with(' ') {
                tail.remove(0);
            }
        }
        self.at = Some(s.len());
        s.push_str(&tail);
        self.editing = true;
    }
    /// Preserve surrounding UI text, scroll the field around its caret and
    /// underline the current character (or the trailing insertion marker).
    pub fn decorate(
        &self,
        raw: impl AsRef<str>,
        prefix: &str,
        value: &str,
        width: u16,
    ) -> Text<'static> {
        let pattern = format!("{prefix}{value}");
        let mut marked = false;
        Text::from(
            raw.as_ref()
                .lines()
                .map(|line| {
                    if !marked && let Some(start) = line.find(&pattern) {
                        marked = true;
                        let before = &line[..start + prefix.len()];
                        let after = &line[start + pattern.len()..];
                        let after = after.strip_prefix('_').unwrap_or(after);
                        self.line(before, value, after, width)
                    } else {
                        Line::raw(line.to_owned())
                    }
                })
                .collect::<Vec<_>>(),
        )
    }
    pub fn line(&self, prefix: &str, s: &str, suffix: &str, width: u16) -> Line<'static> {
        let p = self.pos(s);
        let width = usize::from(width).max(1);
        let (prefix, suffix) = if Span::raw(prefix).width() + Span::raw(suffix).width() + 1 > width
        {
            let prefix = prefix.chars().take(width / 2).collect::<String>();
            (prefix, String::new())
        } else {
            (prefix.to_owned(), suffix.to_owned())
        };
        let available = width
            .saturating_sub(Span::raw(&prefix).width() + Span::raw(&suffix).width())
            .max(1);
        let mut start = p;
        let mut used = 0;
        for (i, c) in s[..p].char_indices().rev() {
            let w = Span::raw(c.to_string()).width();
            if used + w > available.saturating_sub(3) {
                break;
            }
            used += w;
            start = i;
        }
        let leading = start > 0 && available > 1;
        used += usize::from(leading);
        let mut end = p;
        while end < s.len() {
            let next = following(s, end);
            let w = Span::raw(&s[end..next]).width();
            if used + w > available.saturating_sub(1) {
                break;
            }
            used += w;
            end = next;
        }
        let current_end = following(s, p);
        let current = if p < s.len() {
            s[p..current_end].to_owned()
        } else {
            "_".into()
        };
        end = end.max(current_end);
        let visible_width =
            Span::raw(&s[start..end]).width() + usize::from(leading) + usize::from(p == s.len());
        let trailing = end < s.len() && visible_width < available;
        Line::from(vec![
            Span::raw(prefix.to_owned()),
            Span::raw(if leading { "…" } else { "" }),
            Span::raw(s[start..p].to_owned()),
            Span::styled(current, Style::default().add_modifier(Modifier::UNDERLINED)),
            Span::raw(s[current_end..end].to_owned()),
            Span::raw(if trailing { "…" } else { "" }),
            Span::raw(suffix.to_owned()),
        ])
    }
}
pub fn editing_key(key: KeyEvent) -> bool {
    matches!(
        key.code,
        KeyCode::Backspace
            | KeyCode::Delete
            | KeyCode::Left
            | KeyCode::Right
            | KeyCode::Home
            | KeyCode::End
    ) || (key.modifiers.contains(M::CONTROL)
        && matches!(key.code, KeyCode::Char('w' | 'h' | 'a' | 'e' | 'k' | 'u')))
}
fn previous(s: &str, p: usize) -> usize {
    s[..p].char_indices().next_back().map_or(0, |(i, _)| i)
}
fn following(s: &str, p: usize) -> usize {
    s[p..].chars().next().map_or(p, |c| p + c.len_utf8())
}
fn word_left(s: &str, mut p: usize) -> usize {
    while p > 0
        && s[..p]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_alphanumeric())
    {
        p = previous(s, p);
    }
    while p > 0
        && s[..p]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
    {
        p = previous(s, p);
    }
    p
}
fn word_right(s: &str, mut p: usize) -> usize {
    while p < s.len() && s[p..].chars().next().is_some_and(|c| !c.is_alphanumeric()) {
        p = following(s, p);
    }
    while p < s.len() && s[p..].chars().next().is_some_and(char::is_alphanumeric) {
        p = following(s, p);
    }
    p
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn path_and_punctuation_word_deletion_and_both_shift_keys_clear_fields() {
        for (value, remaining) in [
            ("/mnt/group/filename.xtc", "/mnt/group/filename."),
            ("/mnt/group/", "/mnt/"),
            ("C:\\work\\model", "C:\\work\\"),
            ("α_beta", "α_"),
            ("alpha beta  ", "alpha "),
        ] {
            let mut c = Cursor::default();
            let mut s = value.to_owned();
            c.handle(
                &mut s,
                KeyEvent::new(KeyCode::Backspace, M::CONTROL),
                100,
                |_| true,
            );
            assert_eq!(s, remaining);
        }
        let mut c = Cursor::default();
        let mut s = "/root/file.ext".to_owned();
        c.at = Some(6);
        c.handle(
            &mut s,
            KeyEvent::new(KeyCode::Delete, M::CONTROL),
            100,
            |_| true,
        );
        assert_eq!(s, "/root/.ext");
        for key in [KeyCode::Backspace, KeyCode::Delete] {
            let mut c = Cursor::default();
            let mut s = "α /path/value".to_owned();
            c.at = Some(3);
            c.handle(&mut s, KeyEvent::new(key, M::SHIFT), 100, |_| true);
            assert!(s.is_empty());
            assert_eq!(c.pos(&s), 0);
        }
    }
    #[test]
    fn unicode_middle_edit_word_and_line_deletion() {
        let mut c = Cursor::default();
        let mut s = "α beta".to_owned();
        c.handle(
            &mut s,
            KeyEvent::new(KeyCode::Left, M::CONTROL),
            100,
            |_| true,
        );
        c.handle(
            &mut s,
            KeyEvent::new(KeyCode::Char('X'), M::NONE),
            100,
            |_| true,
        );
        assert_eq!(s, "α Xbeta");
        c.handle(&mut s, KeyEvent::new(KeyCode::End, M::NONE), 100, |_| true);
        c.handle(
            &mut s,
            KeyEvent::new(KeyCode::Backspace, M::CONTROL),
            100,
            |_| true,
        );
        assert_eq!(s, "α ");
        c.handle(
            &mut s,
            KeyEvent::new(KeyCode::Backspace, M::SHIFT),
            100,
            |_| true,
        );
        assert_eq!(s, "");
    }
    #[test]
    fn completion_replaces_the_token_tail_and_preserves_the_rest() {
        let mut cursor = Cursor::default();
        let mut text = "protein and water".to_owned();
        cursor.at = Some(3);
        cursor.complete(&mut text, &Default::default());
        assert_eq!(text, "protein and water");
        cursor.handle(
            &mut text,
            KeyEvent::new(KeyCode::Char('x'), M::NONE),
            100,
            |_| true,
        );
        assert_eq!(text, "protein xand water");
        let mut long = "a".repeat(65536);
        cursor.reset();
        cursor.handle(
            &mut long,
            KeyEvent::new(KeyCode::Left, M::NONE),
            65536,
            |_| true,
        );
        let line = cursor.line("Expression: ", &long, "", 20);
        assert!(line.width() <= 20);
    }
    #[test]
    fn underline_and_scroll_follow_the_caret() {
        let mut c = Cursor::default();
        let mut s = "very long molecular name".to_owned();
        c.handle(&mut s, KeyEvent::new(KeyCode::Home, M::NONE), 100, |_| true);
        let line = c.line("Name: ", &s, "", 18);
        assert!(line.to_string().starts_with("Name: very"));
        assert!(
            line.spans
                .iter()
                .any(|s| s.content == "v" && s.style.add_modifier.contains(Modifier::UNDERLINED))
        );
    }
}
