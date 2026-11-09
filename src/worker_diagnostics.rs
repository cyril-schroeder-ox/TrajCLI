//! Drain child stderr without letting it write into the terminal's screen buffer.
//!
//! Keeping a bounded tail avoids both pipe deadlocks during cache construction
//! and unbounded memory use from noisy dependencies. All visible output remains
//! under the TUI's control; diagnostic control characters are never replayed.
use std::{
    collections::VecDeque,
    io::Read,
    sync::{Arc, Mutex},
    time::Duration,
};

const LIMIT: usize = 16 * 1024;

#[derive(Default)]
struct Tail {
    bytes: VecDeque<u8>,
    revision: u64,
}

pub struct Diagnostics {
    tail: Arc<Mutex<Tail>>,
    finished: std::sync::mpsc::Receiver<()>,
}
impl Diagnostics {
    pub fn capture(mut reader: impl Read + Send + 'static) -> Self {
        let tail = Arc::new(Mutex::new(Tail::default()));
        let output = Arc::clone(&tail);
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut chunk = [0; 4096];
            loop {
                match reader.read(&mut chunk) {
                    Ok(0) => break,
                    Ok(count) => {
                        let mut state = output.lock().unwrap();
                        state.bytes.extend(&chunk[..count]);
                        let excess = state.bytes.len().saturating_sub(LIMIT);
                        state.bytes.drain(..excess);
                        state.revision = state.revision.wrapping_add(1);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(_) => break,
                }
            }
            let _ = done.send(());
        });
        Self { tail, finished }
    }

    pub fn message_since(&self, revision: &mut u64) -> Option<String> {
        let state = self.tail.lock().unwrap();
        if *revision == state.revision {
            return None;
        }
        *revision = state.revision;
        let bytes: Vec<_> = state.bytes.iter().copied().collect();
        let text = String::from_utf8_lossy(&bytes);
        Some(
            text.lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .unwrap_or("")
                .chars()
                .filter(|c| !c.is_control())
                .take(240)
                .collect(),
        )
    }

    /// Called only after a failed worker has been stopped. Allow its final
    /// diagnostic bytes to arrive without waiting indefinitely for descendants.
    pub fn final_message(&self) -> String {
        let _ = self.finished.recv_timeout(Duration::from_millis(100));
        let mut revision = u64::MAX;
        self.message_since(&mut revision).unwrap_or_default()
    }
}

/// Forward bounded progress while a worker is opening, before its first reply.
pub struct Relay {
    stop: std::sync::mpsc::Sender<()>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Relay {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
impl Diagnostics {
    pub fn relay(&self, tx: std::sync::mpsc::Sender<String>) -> Relay {
        let tail = Arc::clone(&self.tail);
        let (stop, rx) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let mut revision = 0;
            loop {
                let value = {
                    let state = tail.lock().unwrap();
                    if revision == state.revision {
                        None
                    } else {
                        revision = state.revision;
                        let bytes: Vec<_> = state.bytes.iter().copied().collect();
                        Some(
                            String::from_utf8_lossy(&bytes)
                                .lines()
                                .rev()
                                .find(|line| line.starts_with("ProteinView:"))
                                .unwrap_or("")
                                .chars()
                                .filter(|c| !c.is_control())
                                .take(240)
                                .collect::<String>(),
                        )
                    }
                };
                if let Some(value) = value
                    && !value.is_empty()
                    && tx.send(value).is_err()
                {
                    break;
                }
                if !matches!(
                    rx.recv_timeout(Duration::from_millis(75)),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                ) {
                    break;
                }
            }
        });
        Relay {
            stop,
            thread: Some(thread),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noisy_worker_is_drained_and_retains_only_a_bounded_sanitized_tail() {
        let mut data = vec![b'x'; LIMIT * 10];
        data.extend_from_slice(b"\ncache ready\x1b\x07\n");
        let diagnostics = Diagnostics::capture(std::io::Cursor::new(data));
        assert_eq!(diagnostics.final_message(), "cache ready");
        assert_eq!(diagnostics.tail.lock().unwrap().bytes.len(), LIMIT);
        let mut revision = 0;
        assert_eq!(
            diagnostics.message_since(&mut revision).unwrap(),
            "cache ready"
        );
        assert!(diagnostics.message_since(&mut revision).is_none());
    }

    #[test]
    fn final_worker_error_is_preserved_instead_of_printed_or_discarded() {
        let diagnostics = Diagnostics::capture(std::io::Cursor::new(
            b"initializing\nTraceback\nImportError: missing dependency\n".to_vec(),
        ));
        assert_eq!(
            diagnostics.final_message(),
            "ImportError: missing dependency"
        );
    }
}
