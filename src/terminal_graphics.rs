//! One bounded startup probe, before the input thread owns stdin.
//!
//! Read terminal replies on this thread so a silent terminal cannot leave an
//! abandoned blocking reader behind. Preserve keys typed during the probe.
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui_image::picker::{Picker, ProtocolType};

const QUERY: &str =
    "\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[c\x1b[16t\x1b]1337;ReportCellSize\x07\x1b[5n";

pub fn available(picker: &Picker) -> bool {
    let (w, h) = picker.font_size();
    picker.protocol_type() != ProtocolType::Halfblocks && w > 0 && h > 0
}

#[derive(Default)]
struct Replies {
    buffer: Vec<u8>,
    keys: Vec<KeyEvent>,
    protocol: Option<ProtocolType>,
    cell: Option<(u16, u16)>,
    done: bool,
}

impl Replies {
    fn feed(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
        while !self.buffer.is_empty() {
            let n = if self.buffer[0] != 27 {
                let width = self.buffer[0].leading_ones().max(1) as usize;
                if self.buffer.len() < width {
                    break;
                }
                if let Ok(s) = std::str::from_utf8(&self.buffer[..width]) {
                    self.keys.push(character(s.chars().next().unwrap()));
                }
                width
            } else {
                if self.buffer.len() < 2 {
                    break;
                }
                match self.buffer[1] {
                    b'[' => {
                        let Some(end) = self.buffer[2..]
                            .iter()
                            .position(|b| (0x40..=0x7e).contains(b))
                        else {
                            break;
                        };
                        let end = end + 3;
                        let sequence = self.buffer[2..end].to_vec();
                        self.csi(&sequence);
                        end
                    }
                    b'_' | b']' | b'P' => {
                        let end = self
                            .buffer
                            .windows(2)
                            .position(|b| b == b"\x1b\\")
                            .map(|i| (i, i + 2));
                        let bell = self.buffer.iter().position(|b| *b == 7).map(|i| (i, i + 1));
                        let Some((last, end)) = end.into_iter().chain(bell).min() else {
                            break;
                        };
                        let sequence = String::from_utf8_lossy(&self.buffer[2..last]).into_owned();
                        if self.buffer[1] == b'_' && sequence == "Gi=31;OK" {
                            self.protocol = Some(ProtocolType::Kitty);
                        } else if self.buffer[1] == b']' {
                            self.osc(&sequence);
                        }
                        end
                    }
                    b'O' => {
                        if self.buffer.len() < 3 {
                            break;
                        }
                        if let Some(code) = arrow(self.buffer[2]) {
                            self.keys.push(KeyEvent::new(code, KeyModifiers::NONE));
                        }
                        3
                    }
                    _ => {
                        let width = self.buffer[1].leading_ones().max(1) as usize;
                        if self.buffer.len() < width + 1 {
                            break;
                        }
                        if let Ok(s) = std::str::from_utf8(&self.buffer[1..width + 1]) {
                            let mut key = character(s.chars().next().unwrap());
                            key.modifiers |= KeyModifiers::ALT;
                            self.keys.push(key);
                        }
                        width + 1
                    }
                }
            };
            self.buffer.drain(..n);
        }
    }

    fn csi(&mut self, bytes: &[u8]) {
        let Ok(s) = std::str::from_utf8(bytes) else {
            return;
        };
        if s == "0n" {
            self.done = true;
            return;
        }
        if s.starts_with('?') && s.ends_with('c') {
            if s[1..s.len() - 1].split(';').any(|p| p == "4")
                && self.protocol != Some(ProtocolType::Kitty)
            {
                self.protocol = Some(ProtocolType::Sixel);
            }
            return;
        }
        if let Some(size) = s.strip_prefix("6;").and_then(|v| v.strip_suffix('t')) {
            if let Some((h, w)) = size.split_once(';') {
                self.cell = size_pair(w, h, "1").or(self.cell);
            }
            return;
        }
        // Preserve ordinary navigation keys, including xterm modifier forms.
        let Some(last) = bytes.last().copied() else {
            return;
        };
        let arguments = &s[..s.len() - 1];
        let code = arrow(last).or(match (arguments, last) {
            ("1" | "7", b'~') => Some(KeyCode::Home),
            ("4" | "8", b'~') => Some(KeyCode::End),
            ("2", b'~') => Some(KeyCode::Insert),
            ("3", b'~') => Some(KeyCode::Delete),
            ("5", b'~') => Some(KeyCode::PageUp),
            ("6", b'~') => Some(KeyCode::PageDown),
            (_, b'Z') => Some(KeyCode::BackTab),
            _ => None,
        });
        if let Some(code) = code {
            let bits = arguments
                .split_once(';')
                .and_then(|(_, m)| m.parse::<u8>().ok())
                .unwrap_or(1)
                .saturating_sub(1);
            let mut modifiers = KeyModifiers::NONE;
            if bits & 1 != 0 || code == KeyCode::BackTab {
                modifiers |= KeyModifiers::SHIFT;
            }
            if bits & 2 != 0 {
                modifiers |= KeyModifiers::ALT;
            }
            if bits & 4 != 0 {
                modifiers |= KeyModifiers::CONTROL;
            }
            self.keys.push(KeyEvent::new(code, modifiers));
        }
    }

    fn osc(&mut self, sequence: &str) {
        if let Some(size) = sequence.strip_prefix("1337;ReportCellSize=") {
            let fields: Vec<_> = size.split(';').collect();
            if let [h, w, rest @ ..] = &fields[..]
                && let Some(cell) = size_pair(w, h, rest.first().copied().unwrap_or("1"))
            {
                self.cell = Some(cell);
                if self.protocol != Some(ProtocolType::Kitty) {
                    self.protocol = Some(ProtocolType::Iterm2);
                }
            }
        }
    }

    fn finish(mut self) -> Self {
        // A lone Esc is a key; an unfinished terminal reply is not text input.
        if self.buffer == b"\x1b" {
            self.keys
                .push(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        }
        self.buffer.clear();
        self
    }
}

fn size_pair(w: &str, h: &str, scale: &str) -> Option<(u16, u16)> {
    let scale: f64 = scale.parse().ok()?;
    if !(0.1..=8.0).contains(&scale) {
        return None;
    }
    let w = (w.parse::<f64>().ok()? * scale).round();
    let h = (h.parse::<f64>().ok()? * scale).round();
    ((1.0..=1024.0).contains(&w) && (1.0..=1024.0).contains(&h)).then_some((w as u16, h as u16))
}

fn arrow(byte: u8) -> Option<KeyCode> {
    Some(match byte {
        b'A' => KeyCode::Up,
        b'B' => KeyCode::Down,
        b'C' => KeyCode::Right,
        b'D' => KeyCode::Left,
        b'H' => KeyCode::Home,
        b'F' => KeyCode::End,
        _ => return None,
    })
}

fn character(c: char) -> KeyEvent {
    let (code, modifiers) = match c {
        '\r' => (KeyCode::Enter, KeyModifiers::NONE),
        '\t' => (KeyCode::Tab, KeyModifiers::NONE),
        '\u{7f}' => (KeyCode::Backspace, KeyModifiers::NONE),
        '\0' => (KeyCode::Char(' '), KeyModifiers::CONTROL),
        c if c < ' ' => (
            KeyCode::Char(char::from_u32(c as u32 + 96).unwrap()),
            KeyModifiers::CONTROL,
        ),
        c => (KeyCode::Char(c), KeyModifiers::NONE),
    };
    KeyEvent::new(code, modifiers)
}

#[cfg(unix)]
pub fn detect(_initial_mode: crate::app::RenderMode) -> (Picker, Vec<KeyEvent>) {
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    use std::{
        io::{self, IsTerminal, Write},
        time::{Duration, Instant},
    };
    let fallback = Picker::halfblocks();
    let input = io::stdin();
    let mut output = io::stdout();
    if !input.is_terminal() || !output.is_terminal() {
        return (fallback, vec![]);
    }
    let Ok(flags) = fcntl_getfl(&input) else {
        return (fallback, vec![]);
    };
    struct Restore<'a>(&'a io::Stdin, OFlags);
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            let _ = fcntl_setfl(self.0, self.1);
        }
    }
    if fcntl_setfl(&input, flags | OFlags::NONBLOCK).is_err() {
        return (fallback, vec![]);
    }
    let _restore = Restore(&input, flags);
    let query = if std::env::var_os("TMUX").is_some() {
        format!("\x1bPtmux;{}\x1b\\", QUERY.replace('\x1b', "\x1b\x1b"))
    } else {
        QUERY.into()
    };
    let mut replies = Replies::default();
    if output
        .write_all(query.as_bytes())
        .and_then(|_| output.flush())
        .is_ok()
    {
        let deadline = Instant::now() + Duration::from_secs(1);
        let mut total = 0;
        while Instant::now() < deadline && total < 8192 {
            let mut bytes = [0; 512];
            match rustix::io::read(&input, &mut bytes) {
                Ok(0) => break,
                Ok(n) => {
                    total += n;
                    replies.feed(&bytes[..n]);
                }
                Err(rustix::io::Errno::AGAIN) => {
                    if replies.done {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(rustix::io::Errno::INTR) => continue,
                Err(_) => break,
            }
            if replies.keys.iter().any(|k| {
                matches!(k.code, KeyCode::Char('c' | 'x'))
                    && k.modifiers.contains(KeyModifiers::CONTROL)
            }) {
                break;
            }
        }
    }
    let replies = replies.finish();
    let cell = replies.cell.or_else(|| {
        let size = rustix::termios::tcgetwinsize(&output).ok()?;
        if size.ws_col == 0 || size.ws_row == 0 {
            return None;
        }
        let (w, h) = (size.ws_xpixel / size.ws_col, size.ws_ypixel / size.ws_row);
        (w > 0 && h > 0).then_some((w, h))
    });
    let mut picker = match cell {
        // In 9.0 this is the public constructor for an already-probed size.
        // Unlike from_query_stdio it creates no additional stdin reader.
        #[allow(deprecated)]
        Some(cell) => Picker::from_fontsize(cell),
        None => fallback,
    };
    picker.set_protocol_type(if cell.is_some() {
        replies.protocol.unwrap_or(ProtocolType::Halfblocks)
    } else {
        ProtocolType::Halfblocks
    });
    (picker, replies.keys)
}

#[cfg(not(unix))]
pub fn detect(initial_mode: crate::app::RenderMode) -> (Picker, Vec<KeyEvent>) {
    let picker = if initial_mode == crate::app::RenderMode::FullHD {
        Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks())
    } else {
        Picker::halfblocks()
    };
    (picker, vec![])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fragmented_replies_preserve_keys_and_prefer_kitty() {
        let mut r = Replies::default();
        for byte in b"\x1b[?1;4cU\x1b[6;24;12t\x1b_Gi=31;OK\x1b\\\x1b[A\x1b[0n" {
            r.feed(&[*byte]);
        }
        assert_eq!(r.protocol, Some(ProtocolType::Kitty));
        assert_eq!(r.cell, Some((12, 24)));
        assert!(r.done);
        assert_eq!(
            r.keys,
            vec![
                character('U'),
                KeyEvent::new(KeyCode::Up, KeyModifiers::NONE)
            ]
        );
    }
    #[test]
    fn iterm_retina_and_failed_queries_are_not_false_positives() {
        let mut r = Replies::default();
        r.feed(b"\x1b]1337;ReportCellSize=12;6;2\x07\x1b_Gi=31;EINVAL\x1b\\\x1b[0n");
        assert_eq!(r.protocol, Some(ProtocolType::Iterm2));
        assert_eq!(r.cell, Some((12, 24)));
        for size in ["0;6", "nan;6", "12;inf", "12;6;0", "12;6;-2", "1e10;8"] {
            let mut r = Replies::default();
            r.osc(&format!("1337;ReportCellSize={size}"));
            assert!(r.cell.is_none() && r.protocol.is_none(), "{size}");
        }
    }
    #[test]
    fn typed_unicode_control_and_escape_survive_a_silent_probe() {
        let mut r = Replies::default();
        for byte in "Hüber.png\r\u{3}\x1b".as_bytes() {
            r.feed(&[*byte]);
        }
        let r = r.finish();
        let expected: Vec<_> = "Hüber.png\r\u{3}"
            .chars()
            .map(character)
            .chain([KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE)])
            .collect();
        assert_eq!(r.keys, expected);
        assert!(r.protocol.is_none());
    }
}
