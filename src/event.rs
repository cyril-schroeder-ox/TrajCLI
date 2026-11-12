use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers, MouseEvent};

/// Crossterm exposes late OSC/APC reports as Alt+]/Alt+_ followed by characters.
/// Consume those reports instead of letting their payload activate shortcuts.
#[derive(Default)]
struct ReplyFilter(Option<(crate::terminal_graphics::Incomplete, Instant, usize)>);
impl ReplyFilter {
    fn after_probe(incomplete: Option<crate::terminal_graphics::Incomplete>) -> Self {
        Self(incomplete.map(|kind| (kind, Instant::now(), 0)))
    }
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
        if let Some((kind, _, n)) = self.0.as_mut() {
            *n += 1;
            let ended = match kind {
                crate::terminal_graphics::Incomplete::Csi => {
                    matches!(key.code, KeyCode::Char('@'..='~'))
                }
                crate::terminal_graphics::Incomplete::String { bell } => {
                    (key.code == KeyCode::Char('\\') && key.modifiers.contains(KeyModifiers::ALT))
                        || (*bell
                            && key.code == KeyCode::Char('g')
                            && key.modifiers.contains(KeyModifiers::CONTROL))
                }
            };
            if ended {
                self.0 = None;
            }
            return false;
        }
        if key.modifiers.contains(KeyModifiers::ALT) && matches!(key.code, KeyCode::Char('_' | ']'))
        {
            self.0 = Some((
                crate::terminal_graphics::Incomplete::String {
                    bell: key.code == KeyCode::Char(']'),
                },
                Instant::now(),
                0,
            ));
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
    /// The startup capability probe has finished; the UI has already painted.
    GraphicsReady(Box<ratatui_image::picker::Picker>),
}

/// A reader can move from a loading thread to the UI. Register the current
/// consumer rather than retaining the loader's (possibly terminated) thread.
#[derive(Default)]
pub struct Wake(std::sync::Mutex<Option<thread::Thread>>);
impl Wake {
    pub fn register(&self) {
        let current = thread::current();
        let mut slot = self.0.lock().unwrap();
        if slot.as_ref().is_none_or(|old| old.id() != current.id()) {
            *slot = Some(current);
        }
    }
    pub fn notify(&self) {
        if let Some(consumer) = self.0.lock().unwrap().as_ref() {
            consumer.unpark();
        }
    }
}

/// Crossterm can emit a bare Esc at a short read boundary, then deliver the
/// rest of an arrow or SGR mouse sequence as typed characters. Keep a small,
/// bounded assembly window; unrelated actions and key releases remain ordered.
#[derive(Default)]
struct SequenceRepair {
    keys: Vec<(Instant, KeyEvent)>,
}
impl SequenceRepair {
    fn flush(&mut self, emit: &mut impl FnMut((Instant, AppEvent)) -> bool) -> bool {
        self.keys
            .drain(..)
            .all(|(at, key)| emit((at, AppEvent::Key(key))))
    }
    fn expire(&mut self, emit: &mut impl FnMut((Instant, AppEvent)) -> bool) -> bool {
        if self
            .keys
            .last()
            .is_some_and(|(at, _)| at.elapsed() >= Duration::from_millis(20))
        {
            return self.flush(emit);
        }
        true
    }
    fn key(
        &mut self,
        at: Instant,
        key: KeyEvent,
        emit: &mut impl FnMut((Instant, AppEvent)) -> bool,
    ) -> bool {
        use crossterm::event::KeyEventKind;
        let plain =
            key.kind == KeyEventKind::Press && (key.modifiers - KeyModifiers::SHIFT).is_empty();
        if self.keys.is_empty() {
            if key.code == KeyCode::Esc && plain {
                self.keys.push((at, key));
                return true;
            }
            return emit((at, AppEvent::Key(key)));
        }
        let character = match key.code {
            KeyCode::Char(c) if plain && c.is_ascii() => Some(c),
            _ => None,
        };
        let prefix = self.keys.len() == 1;
        if let Some(c) = character
            && (!prefix || matches!(c, '[' | 'O'))
            && self.keys.len() < 128
        {
            self.keys.push((at, key));
            if prefix {
                return true;
            }
            let ss3 = self.keys[1].1.code == KeyCode::Char('O');
            if !ss3 && !('@'..='~').contains(&c) {
                return true;
            }
            let mut bytes = vec![27];
            bytes.extend(self.keys[1..].iter().map(|(_, k)| match k.code {
                KeyCode::Char(c) => c as u8,
                _ => unreachable!(),
            }));
            if let Some(input) = crate::terminal_graphics::fragmented_navigation(&bytes) {
                let received = self.keys[0].0;
                self.keys.clear();
                return emit((
                    received,
                    match input {
                        crate::terminal_graphics::Input::Key(key) => AppEvent::Key(key),
                        crate::terminal_graphics::Input::Mouse(mouse) => AppEvent::Mouse(mouse),
                    },
                ));
            }
            return self.flush(emit);
        }
        if !self.flush(emit) {
            return false;
        }
        self.key(at, key, emit)
    }
}

// Backpressure bounds memory without discarding actions. A blocked producer
// remains cancellable so immediate quit cannot deadlock while joining it.
const INPUT_CAPACITY: usize = 256;
fn send_input(
    tx: &mpsc::SyncSender<(Instant, AppEvent)>,
    mut pending: (Instant, AppEvent),
    quit: &AtomicBool,
    ui: &thread::Thread,
) -> bool {
    loop {
        if quit.load(Ordering::Relaxed) {
            return false;
        }
        match tx.try_send(pending) {
            Ok(()) => {
                ui.unpark();
                return true;
            }
            Err(mpsc::TrySendError::Disconnected(_)) => return false,
            Err(mpsc::TrySendError::Full(event)) => {
                pending = event;
                ui.unpark();
                thread::sleep(Duration::from_millis(2));
            }
        }
    }
}

/// Spawns a dedicated input thread that sends key and resize events through a channel.
/// The thread checks `quit_flag` each iteration and stops when it's set.
/// Returns (receiver, quit_flag, join handle).
pub fn spawn_input_thread(
    initial_mode: crate::app::RenderMode,
) -> (
    mpsc::Receiver<(Instant, AppEvent)>,
    Arc<AtomicBool>,
    thread::JoinHandle<()>,
) {
    let (tx, rx) = mpsc::sync_channel(INPUT_CAPACITY);
    let ui = thread::current();
    let quit_flag = Arc::new(AtomicBool::new(false));
    let quit = quit_flag.clone();

    let handle = thread::spawn(move || {
        let emit = |event| send_input(&tx, (Instant::now(), event), &quit, &ui);
        let (picker, incomplete) = crate::terminal_graphics::detect(
            initial_mode,
            |event| {
                emit(match event {
                    crate::terminal_graphics::Input::Key(key) => AppEvent::Key(key),
                    crate::terminal_graphics::Input::Mouse(mouse) => AppEvent::Mouse(mouse),
                })
            },
            &quit,
        );
        let mut replies = ReplyFilter::after_probe(incomplete);
        if !emit(AppEvent::GraphicsReady(Box::new(picker))) {
            return;
        }
        let hover_interval = Duration::from_millis(50);
        let mut hover_sent = Instant::now() - hover_interval;
        let mut pending_hover: Option<(Instant, MouseEvent)> = None;
        let mut repair = SequenceRepair::default();
        let mut send = |event| send_input(&tx, event, &quit, &ui);
        #[cfg(target_os = "linux")]
        let (mut draining, mut checked) = (false, Instant::now());
        loop {
            if quit.load(Ordering::Relaxed) {
                break;
            }
            if !repair.expire(&mut send) {
                break;
            }
            if hover_sent.elapsed() >= hover_interval
                && let Some((received, mouse)) = pending_hover.take()
            {
                if !send_input(&tx, (received, AppEvent::Mouse(mouse)), &quit, &ui) {
                    break;
                }
                hover_sent = Instant::now();
            }
            // The level-triggered backend rounds poll timeouts down to whole
            // milliseconds, then spins through the remainder. Wait for native
            // readiness while idle; drain crossterm's parsed events afterwards.
            #[cfg(target_os = "linux")]
            let timeout = {
                use rustix::event::{PollFd, PollFlags, Timespec, poll};
                if !draining && checked.elapsed() < Duration::from_millis(250) {
                    let input = std::io::stdin();
                    let mut fds = [PollFd::new(&input, PollFlags::IN)];
                    let ready = match poll(
                        &mut fds,
                        Some(&Timespec {
                            tv_sec: 0,
                            tv_nsec: 10_000_000,
                        }),
                    ) {
                        Ok(0) => false,
                        Ok(_) => {
                            if fds[0]
                                .revents()
                                .intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL)
                            {
                                break;
                            }
                            fds[0].revents().contains(PollFlags::IN)
                        }
                        // SIGWINCH can interrupt the wait; let crossterm read it.
                        Err(rustix::io::Errno::INTR) => true,
                        Err(_) => {
                            thread::sleep(Duration::from_millis(10));
                            false
                        }
                    };
                    if !ready {
                        continue;
                    }
                }
                checked = Instant::now();
                Duration::from_millis(1)
            };
            #[cfg(not(target_os = "linux"))]
            let timeout = Duration::from_millis(10);
            if !event::poll(timeout).unwrap_or(false) {
                #[cfg(target_os = "linux")]
                {
                    draining = false;
                }
                continue;
            }
            #[cfg(target_os = "linux")]
            {
                draining = true;
            }
            let Ok(event) = event::read() else {
                continue;
            };
            let received = Instant::now();
            if !matches!(event, Event::Key(_)) && !repair.flush(&mut send) {
                break;
            }
            if let Event::Mouse(mouse) = event
                && mouse.kind == crossterm::event::MouseEventKind::Moved
            {
                // Only consecutive hover positions supersede one another. Keep
                // the final position even when the pointer stops before 50 ms.
                pending_hover = Some((received, mouse));
                continue;
            }
            // A click, release, key or resize is an ordering barrier. Deliver
            // the preceding hover before changing input context.
            if let Some((at, mouse)) = pending_hover.take() {
                if !send_input(&tx, (at, AppEvent::Mouse(mouse)), &quit, &ui) {
                    break;
                }
                hover_sent = Instant::now();
            }
            let event = match event {
                Event::Key(key) if replies.accepts(key) => {
                    if !repair.key(received, key, &mut send) {
                        break;
                    }
                    continue;
                }
                Event::Mouse(mouse) => AppEvent::Mouse(mouse),
                Event::Resize(w, h) => AppEvent::Resize(w, h),
                _ => continue,
            };
            if !repair.flush(&mut send) {
                break;
            }
            if !send_input(&tx, (received, event), &quit, &ui) {
                break;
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
    fn fragmented_navigation_and_mouse_packets_keep_actions_and_release_order() {
        let mut repair = SequenceRepair::default();
        let mut output = vec![];
        let mut emit = |event| {
            output.push(event);
            true
        };
        for byte in b"\x1b[D\x1b[1;2C\x1b[<0;50;15M\x1b[<0;50;15m\x1b[1;1:3D" {
            let key = if *byte == 27 {
                KeyEvent::from(KeyCode::Esc)
            } else {
                KeyEvent::from(KeyCode::Char(*byte as char))
            };
            assert!(repair.key(Instant::now(), key, &mut emit));
        }
        let release = KeyEvent::new_with_kind(
            KeyCode::Left,
            KeyModifiers::NONE,
            crossterm::event::KeyEventKind::Release,
        );
        assert!(repair.key(Instant::now(), release, &mut emit));
        assert!(repair.keys.is_empty());
        assert_eq!(output.len(), 6);
        assert!(matches!(output[0].1, AppEvent::Key(k) if k.code == KeyCode::Left));
        assert!(
            matches!(output[1].1, AppEvent::Key(k) if k.code == KeyCode::Right && k.modifiers == KeyModifiers::SHIFT)
        );
        assert!(
            matches!(output[2].1, AppEvent::Mouse(m) if m.kind == crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left) && m.column == 49 && m.row == 14)
        );
        assert!(
            matches!(output[3].1, AppEvent::Mouse(m) if m.kind == crossterm::event::MouseEventKind::Up(crossterm::event::MouseButton::Left))
        );
        assert!(matches!(output[4].1, AppEvent::Key(k) if k == release));
        assert!(matches!(output[5].1, AppEvent::Key(k) if k == release));
    }

    #[test]
    fn lone_escape_and_unrelated_text_are_never_lost_to_sequence_repair() {
        let mut repair = SequenceRepair::default();
        let mut output = vec![];
        let mut emit = |event| {
            output.push(event);
            true
        };
        let old = Instant::now() - Duration::from_millis(30);
        assert!(repair.key(old, KeyEvent::from(KeyCode::Esc), &mut emit));
        assert!(repair.expire(&mut emit));
        for key in [
            KeyCode::Esc,
            KeyCode::Char('é'),
            KeyCode::Esc,
            KeyCode::Char('['),
            KeyCode::Char('x'),
        ] {
            assert!(repair.key(Instant::now(), KeyEvent::from(key), &mut emit));
        }
        assert!(repair.flush(&mut emit));
        let keys: Vec<_> = output
            .into_iter()
            .map(|(_, e)| match e {
                AppEvent::Key(k) => k.code,
                _ => unreachable!(),
            })
            .collect();
        assert_eq!(
            keys,
            [
                KeyCode::Esc,
                KeyCode::Esc,
                KeyCode::Char('é'),
                KeyCode::Esc,
                KeyCode::Char('['),
                KeyCode::Char('x')
            ]
        );
    }

    #[test]
    fn frame_notifications_follow_a_reader_transferred_from_a_loader() {
        let wake = Arc::new(Wake::default());
        let loader = wake.clone();
        thread::spawn(move || loader.register()).join().unwrap();
        let consumer = wake.clone();
        let (tx, rx) = mpsc::channel();
        let next = thread::spawn(move || {
            consumer.register();
            tx.send(()).unwrap();
            let start = Instant::now();
            thread::park_timeout(Duration::from_secs(2));
            start.elapsed()
        });
        rx.recv().unwrap();
        wake.notify();
        assert!(next.join().unwrap() < Duration::from_secs(1));
    }

    #[test]
    fn backpressure_preserves_order_and_wakes_the_consumer() {
        let (tx, rx) = mpsc::sync_channel(2);
        let quit = Arc::new(AtomicBool::new(false));
        let stopped = quit.clone();
        let ui = thread::current();
        let producer = thread::spawn(move || {
            for width in 0..100 {
                assert!(send_input(
                    &tx,
                    (Instant::now(), AppEvent::Resize(width, 1)),
                    &stopped,
                    &ui
                ));
            }
        });
        for expected in 0..100 {
            let (_, event) = rx.recv_timeout(Duration::from_secs(1)).unwrap();
            assert!(matches!(event, AppEvent::Resize(width, 1) if width == expected));
        }
        producer.join().unwrap();
        // Consume any remaining wake token before this test thread is reused.
        thread::park_timeout(Duration::ZERO);
    }

    #[test]
    fn immediate_quit_cancels_a_full_input_queue() {
        let (tx, _rx) = mpsc::sync_channel(1);
        tx.send((Instant::now(), AppEvent::Resize(1, 1))).unwrap();
        let quit = Arc::new(AtomicBool::new(false));
        let stopped = quit.clone();
        let ui = thread::current();
        let producer = thread::spawn(move || {
            send_input(&tx, (Instant::now(), AppEvent::Resize(2, 2)), &stopped, &ui)
        });
        thread::sleep(Duration::from_millis(10));
        quit.store(true, Ordering::Relaxed);
        assert!(!producer.join().unwrap());
        thread::park_timeout(Duration::ZERO);
    }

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
