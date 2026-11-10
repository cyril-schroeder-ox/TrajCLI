use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers, MouseEvent};

/// Crossterm exposes late OSC/APC reports as Alt+]/Alt+_ followed by characters.
/// Consume those reports instead of letting their payload activate shortcuts.
#[derive(Default)]
struct ReplyFilter(Option<(bool, Instant, usize)>);
impl ReplyFilter {
    fn accepts(&mut self, key: KeyEvent) -> bool {
        if key.code == KeyCode::Esc
            || (matches!(key.code, KeyCode::Char('c' | 'x'))
                && key.modifiers.contains(KeyModifiers::CONTROL))
        {
            self.0 = None;
            return true;
        }
        if self
            .0
            .is_some_and(|(_, at, n)| at.elapsed() > Duration::from_secs(1) || n > 8192)
        {
            self.0 = None;
        }
        if let Some((osc, _, n)) = self.0.as_mut() {
            *n += 1;
            if (key.code == KeyCode::Char('\\') && key.modifiers.contains(KeyModifiers::ALT))
                || (*osc
                    && key.code == KeyCode::Char('g')
                    && key.modifiers.contains(KeyModifiers::CONTROL))
            {
                self.0 = None;
            }
            return false;
        }
        if key.modifiers.contains(KeyModifiers::ALT) && matches!(key.code, KeyCode::Char('_' | ']'))
        {
            self.0 = Some((key.code == KeyCode::Char(']'), Instant::now(), 0));
            return false;
        }
        true
    }
}

/// Application-level event that wraps terminal events we care about.
pub enum AppEvent {
    /// A keyboard input event.
    Key(KeyEvent),
    Mouse(MouseEvent),
    /// The terminal was resized to (columns, rows).
    Resize(u16, u16),
}

/// Spawns a dedicated input thread that sends key and resize events through a channel.
/// The thread checks `quit_flag` each iteration and stops when it's set.
/// Returns (receiver, quit_flag, join handle).
pub fn spawn_input_thread(
    startup_keys: Vec<KeyEvent>,
) -> (
    mpsc::Receiver<AppEvent>,
    Arc<AtomicBool>,
    thread::JoinHandle<()>,
) {
    let (tx, rx) = mpsc::channel();
    let quit_flag = Arc::new(AtomicBool::new(false));
    let quit = quit_flag.clone();

    let handle = thread::spawn(move || {
        let mut replies = ReplyFilter::default();
        for key in startup_keys {
            if tx.send(AppEvent::Key(key)).is_err() {
                return;
            }
        }
        loop {
            if quit.load(Ordering::Relaxed) {
                break;
            }
            // Poll with short timeout so we can check quit_flag regularly
            if event::poll(Duration::from_millis(10)).unwrap_or(false) {
                match event::read() {
                    Ok(Event::Key(key)) => {
                        if replies.accepts(key) && tx.send(AppEvent::Key(key)).is_err() {
                            break; // receiver dropped
                        }
                    }
                    Ok(Event::Mouse(mouse)) => {
                        if tx.send(AppEvent::Mouse(mouse)).is_err() {
                            break;
                        }
                    }
                    Ok(Event::Resize(w, h)) if tx.send(AppEvent::Resize(w, h)).is_err() => {
                        break; // receiver dropped
                    }
                    _ => {}
                }
            }
        }
    });

    (rx, quit_flag, handle)
}

// Ask capable terminals to preserve Ctrl/Shift on otherwise ambiguous keys.
// A stack entry is restored exactly once on normal exit or panic.
static ENHANCED_KEYS: AtomicBool = AtomicBool::new(false);
pub fn enable_keyboard_protocol() -> std::io::Result<()> {
    crossterm::execute!(
        std::io::stdout(),
        event::PushKeyboardEnhancementFlags(
            event::KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
        )
    )?;
    ENHANCED_KEYS.store(true, Ordering::Relaxed);
    Ok(())
}
pub fn restore_keyboard_protocol() {
    if ENHANCED_KEYS.swap(false, Ordering::Relaxed) {
        let _ = crossterm::execute!(std::io::stderr(), event::PopKeyboardEnhancementFlags);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_reports_do_not_become_commands_or_trap_escape_and_quit() {
        let alt = KeyModifiers::ALT;
        let mut filter = ReplyFilter::default();
        assert!(!filter.accepts(KeyEvent::new(KeyCode::Char('_'), alt)));
        for ch in "Gi=31;OK".chars() {
            assert!(!filter.accepts(KeyEvent::from(KeyCode::Char(ch))));
        }
        assert!(!filter.accepts(KeyEvent::new(KeyCode::Char('\\'), alt)));
        assert!(filter.accepts(KeyEvent::from(KeyCode::Char('G'))));
        for escape in [
            KeyEvent::from(KeyCode::Esc),
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
        ] {
            assert!(!filter.accepts(KeyEvent::new(KeyCode::Char(']'), alt)));
            assert!(filter.accepts(escape));
            assert!(filter.accepts(KeyEvent::from(KeyCode::Char('b'))));
        }
    }
}
