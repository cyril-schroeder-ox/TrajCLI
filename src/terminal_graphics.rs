//! One bounded capability probe on the sole input thread, after the first paint.
//!
//! The UI never waits for silent terminals. Forward keys during detection and
//! stop promptly on shutdown; no abandoned reader can race crossterm for stdin.
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui_image::picker::{Picker, ProtocolType};

const QUERY: &str =
    "\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[c\x1b[16t\x1b]1337;ReportCellSize\x07\x1b[5n";

/// Send before rendering, so query bytes cannot interleave a draw's escape codes.
pub fn query() -> std::io::Result<()> {
    use std::io::Write;
    let query = if std::env::var_os("TMUX").is_some() {
        format!("\x1bPtmux;{}\x1b\\", QUERY.replace('\x1b', "\x1b\x1b"))
    } else {
        QUERY.into()
    };
    let mut output = std::io::stdout().lock();
    output.write_all(query.as_bytes())?;
    output.flush()
}

#[derive(Debug, PartialEq, Eq)]
pub enum Input {
    Key(KeyEvent),
    Mouse(MouseEvent),
}

#[derive(Clone, Copy)]
pub enum Incomplete {
    Csi,
    String { bell: bool },
}

pub fn available(picker: &Picker) -> bool {
    let (w, h) = picker.font_size();
    picker.protocol_type() != ProtocolType::Halfblocks && w > 0 && h > 0
}

#[derive(Default)]
struct Replies {
    buffer: Vec<u8>,
    input: Vec<Input>,
    protocol: Option<ProtocolType>,
    cell: Option<(u16, u16)>,
    done: bool,
    incomplete: Option<Incomplete>,
}

impl Replies {
    fn key(&mut self, key: KeyEvent) {
        self.input.push(Input::Key(key));
    }

    fn feed(&mut self, bytes: &[u8]) {
        self.buffer.extend_from_slice(bytes);
        while !self.buffer.is_empty() {
            let n = if self.buffer[0] != 27 {
                let width = self.buffer[0].leading_ones().max(1) as usize;
                if self.buffer.len() < width {
                    break;
                }
                if let Ok(s) = std::str::from_utf8(&self.buffer[..width]) {
                    self.key(character(s.chars().next().unwrap()));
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
                        if let Some(code) = arrow(self.buffer[2]).or_else(|| {
                            (b'P'..=b'S')
                                .contains(&self.buffer[2])
                                .then(|| KeyCode::F(self.buffer[2] - b'P' + 1))
                        }) {
                            self.key(KeyEvent::new(code, KeyModifiers::NONE));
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
                            self.key(key);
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
        if let Some(mouse) = mouse(s) {
            self.input.push(Input::Mouse(mouse));
            return;
        }
        // Enhanced keyboard events, requested before detection starts.
        if let Some(arguments) = s.strip_suffix('u') {
            let mut fields = arguments.split(';');
            let code = fields
                .next()
                .and_then(|v| v.split(':').next())
                .and_then(|v| v.parse::<u32>().ok());
            let (mods, kind) = keyboard_modifiers(fields.next().unwrap_or("1"));
            if let Some(code) = code.and_then(|v| match v {
                27 => Some(KeyCode::Esc),
                13 => Some(KeyCode::Enter),
                9 => Some(KeyCode::Tab),
                127 => Some(KeyCode::Backspace),
                57364..=57398 => Some(KeyCode::F((v - 57363) as u8)),
                _ => char::from_u32(v).map(KeyCode::Char),
            }) {
                self.key(KeyEvent::new_with_kind(code, mods, kind));
            }
            return;
        }
        // Preserve ordinary navigation keys, including xterm modifier forms.
        let Some(last) = bytes.last().copied() else {
            return;
        };
        let arguments = &s[..s.len() - 1];
        let code = arrow(last).or(match (arguments.split(';').next().unwrap_or(""), last) {
            ("1" | "7", b'~') => Some(KeyCode::Home),
            ("4" | "8", b'~') => Some(KeyCode::End),
            ("2", b'~') => Some(KeyCode::Insert),
            ("3", b'~') => Some(KeyCode::Delete),
            ("5", b'~') => Some(KeyCode::PageUp),
            ("6", b'~') => Some(KeyCode::PageDown),
            ("11", b'~') | (_, b'P') => Some(KeyCode::F(1)),
            ("12", b'~') | (_, b'Q') => Some(KeyCode::F(2)),
            ("13", b'~') | (_, b'R') => Some(KeyCode::F(3)),
            ("14", b'~') | (_, b'S') => Some(KeyCode::F(4)),
            ("15", b'~') => Some(KeyCode::F(5)),
            ("17", b'~') => Some(KeyCode::F(6)),
            ("18", b'~') => Some(KeyCode::F(7)),
            ("19", b'~') => Some(KeyCode::F(8)),
            ("20", b'~') => Some(KeyCode::F(9)),
            ("21", b'~') => Some(KeyCode::F(10)),
            ("23", b'~') => Some(KeyCode::F(11)),
            ("24", b'~') => Some(KeyCode::F(12)),
            (_, b'Z') => Some(KeyCode::BackTab),
            _ => None,
        });
        if let Some(code) = code {
            let (mut mods, kind) =
                keyboard_modifiers(arguments.split_once(';').map_or("1", |(_, m)| m));
            if code == KeyCode::BackTab {
                mods |= KeyModifiers::SHIFT;
            }
            self.key(KeyEvent::new_with_kind(code, mods, kind));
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
            self.key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        }
        self.incomplete = match self.buffer.as_slice() {
            [27, b'[', ..] => Some(Incomplete::Csi),
            [27, b']', ..] => Some(Incomplete::String { bell: true }),
            [27, b'_' | b'P', ..] => Some(Incomplete::String { bell: false }),
            _ => None,
        };
        self.buffer.clear();
        self
    }
}

fn keyboard_modifiers(field: &str) -> (KeyModifiers, crossterm::event::KeyEventKind) {
    use crossterm::event::KeyEventKind;
    let mut parts = field.split(':');
    let mods = parts.next().and_then(|v| v.parse().ok()).unwrap_or(1);
    let kind = match parts.next() {
        Some("2") => KeyEventKind::Repeat,
        Some("3") => KeyEventKind::Release,
        _ => KeyEventKind::Press,
    };
    (modifiers(mods), kind)
}

fn modifiers(encoded: u8) -> KeyModifiers {
    let bits = encoded.saturating_sub(1);
    let mut result = KeyModifiers::NONE;
    for (bit, modifier) in [
        (1, KeyModifiers::SHIFT),
        (2, KeyModifiers::ALT),
        (4, KeyModifiers::CONTROL),
        (8, KeyModifiers::SUPER),
        (16, KeyModifiers::HYPER),
        (32, KeyModifiers::META),
    ] {
        if bits & bit != 0 {
            result |= modifier;
        }
    }
    result
}

fn mouse(sequence: &str) -> Option<MouseEvent> {
    let (fields, release) = if let Some(s) = sequence.strip_suffix('M') {
        (s, false)
    } else {
        (sequence.strip_suffix('m')?, true)
    };
    let mut values = fields.strip_prefix('<')?.split(';');
    let button: u8 = values.next()?.parse().ok()?;
    let column = values.next()?.parse::<u16>().ok()?.checked_sub(1)?;
    let row = values.next()?.parse::<u16>().ok()?.checked_sub(1)?;
    if values.next().is_some() {
        return None;
    }
    let kind = if button & 64 != 0 {
        match button & 3 {
            0 => MouseEventKind::ScrollUp,
            1 => MouseEventKind::ScrollDown,
            2 => MouseEventKind::ScrollLeft,
            _ => MouseEventKind::ScrollRight,
        }
    } else {
        let key = match button & 3 {
            0 => MouseButton::Left,
            1 => MouseButton::Middle,
            _ => MouseButton::Right,
        };
        if release {
            MouseEventKind::Up(key)
        } else if button & 32 != 0 {
            if button & 3 == 3 {
                MouseEventKind::Moved
            } else {
                MouseEventKind::Drag(key)
            }
        } else {
            MouseEventKind::Down(key)
        }
    };
    let mods = 1 + ((button >> 2) & 7);
    Some(MouseEvent {
        kind,
        column,
        row,
        modifiers: modifiers(mods),
    })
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

/// Repair legacy navigation/mouse sequences split after Esc by the terminal
/// reader. Complete sequences normally go straight through crossterm.
pub(crate) fn fragmented_navigation(bytes: &[u8]) -> Option<Input> {
    if !matches!(
        bytes.last(),
        Some(b'A'..=b'D' | b'H' | b'F' | b'P'..=b'S' | b'~' | b'M' | b'm')
    ) {
        return None;
    }
    let mut replies = Replies::default();
    replies.feed(bytes);
    (replies.buffer.is_empty() && replies.input.len() == 1).then(|| replies.input.pop().unwrap())
}

#[cfg(unix)]
pub fn detect(
    _initial_mode: crate::app::RenderMode,
    mut emit: impl FnMut(Input) -> bool,
    cancelled: &std::sync::atomic::AtomicBool,
) -> (Picker, Option<Incomplete>) {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};
    use std::{
        io::{self, IsTerminal},
        time::{Duration, Instant},
    };
    let fallback = Picker::halfblocks();
    let input = io::stdin();
    let output = io::stdout();
    if !input.is_terminal() || !output.is_terminal() {
        return (fallback, None);
    }
    // stdin/stdout may share one open file description. Changing O_NONBLOCK
    // on stdin would also make concurrent rendering fail with EAGAIN. Poll the
    // sole input descriptor instead; no descriptor flags or extra reader change.
    let mut fds = [PollFd::new(&input, PollFlags::IN)];
    let timeout = Timespec {
        tv_sec: 0,
        tv_nsec: 2_000_000,
    };
    let mut replies = Replies::default();
    let deadline = Instant::now() + Duration::from_secs(1);
    let mut last_byte = Instant::now();
    let mut total = 0;
    while Instant::now() < deadline
        && total < 8192
        && !cancelled.load(std::sync::atomic::Ordering::Relaxed)
    {
        match poll(&mut fds, Some(&timeout)) {
            Ok(0) => {
                if replies.done {
                    break;
                }
                // Keep Esc responsive without splitting an incomplete report.
                if replies.buffer == b"\x1b" && last_byte.elapsed() >= Duration::from_millis(30) {
                    replies.buffer.clear();
                    if !emit(Input::Key(KeyEvent::from(KeyCode::Esc))) {
                        break;
                    }
                }
                continue;
            }
            Ok(_) => {}
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => break,
        }
        let mut bytes = [0; 512];
        match rustix::io::read(&input, &mut bytes) {
            Ok(0) => break,
            Ok(n) => {
                total += n;
                replies.feed(&bytes[..n]);
                last_byte = Instant::now();
            }
            Err(rustix::io::Errno::INTR | rustix::io::Errno::AGAIN) => continue,
            Err(_) => break,
        }
        let quit = replies.input.iter().any(|event| {
            matches!(event, Input::Key(k) if matches!(k.code, KeyCode::Char('c' | 'x')) && k.modifiers.contains(KeyModifiers::CONTROL))
        });
        if !replies.input.drain(..).all(&mut emit) || quit {
            break;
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
    for key in replies.input {
        if !emit(key) {
            break;
        }
    }
    (picker, replies.incomplete)
}

#[cfg(not(unix))]
pub fn detect(
    initial_mode: crate::app::RenderMode,
    _emit: impl FnMut(Input) -> bool,
    _cancelled: &std::sync::atomic::AtomicBool,
) -> (Picker, Option<Incomplete>) {
    let picker = if initial_mode == crate::app::RenderMode::FullHD {
        Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks())
    } else {
        Picker::halfblocks()
    };
    (picker, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interactive_controls_survive_detection_in_order() {
        let mut r = Replies::default();
        for byte in
            b"\x1b[97;5u\x1bOQ\x1b[15;3~\x1b[<0;20;10M\x1b[<32;21;12M\x1b[<0;21;12m\x1b[<68;20;10M"
        {
            r.feed(&[*byte]);
        }
        assert_eq!(
            r.input,
            vec![
                Input::Key(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::CONTROL)),
                Input::Key(KeyEvent::from(KeyCode::F(2))),
                Input::Key(KeyEvent::new(KeyCode::F(5), KeyModifiers::ALT)),
                Input::Mouse(MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: 19,
                    row: 9,
                    modifiers: KeyModifiers::NONE
                }),
                Input::Mouse(MouseEvent {
                    kind: MouseEventKind::Drag(MouseButton::Left),
                    column: 20,
                    row: 11,
                    modifiers: KeyModifiers::NONE
                }),
                Input::Mouse(MouseEvent {
                    kind: MouseEventKind::Up(MouseButton::Left),
                    column: 20,
                    row: 11,
                    modifiers: KeyModifiers::NONE
                }),
                Input::Mouse(MouseEvent {
                    kind: MouseEventKind::ScrollUp,
                    column: 19,
                    row: 9,
                    modifiers: KeyModifiers::SHIFT
                }),
            ]
        );
    }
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
            r.input,
            vec![
                Input::Key(character('U')),
                Input::Key(KeyEvent::new(KeyCode::Up, KeyModifiers::NONE))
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
            .map(Input::Key)
            .collect();
        assert_eq!(r.input, expected);
        assert!(r.protocol.is_none());
    }
}
