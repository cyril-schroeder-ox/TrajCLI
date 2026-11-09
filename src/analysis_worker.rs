//! One analysis thread per viewer, at most one running and one pending snapshot.
//! Replacing a request cancels obsolete work and prevents stale frame results.
use crate::{
    model::{
        interface::{InterfaceAnalysis, analyze_scene_cancelled},
        protein::Protein,
    },
    periodic::Cell,
};
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicU64, Ordering},
    mpsc,
};
struct Job {
    generation: u64,
    protein: Protein,
    cell: Option<Cell>,
}
#[derive(Default)]
struct Queue {
    job: Option<Job>,
    shutdown: bool,
}
pub struct Worker {
    queue: Arc<(Mutex<Queue>, Condvar)>,
    generation: Arc<AtomicU64>,
    results: mpsc::Receiver<(u64, Result<InterfaceAnalysis, String>)>,
    pending: bool,
}
impl Worker {
    pub fn new() -> Self {
        let queue = Arc::new((Mutex::new(Queue::default()), Condvar::new()));
        let generation = Arc::new(AtomicU64::new(0));
        let (tx, results) = mpsc::channel();
        let q = queue.clone();
        let g = generation.clone();
        let spawn = std::thread::Builder::new()
            .name("contacts".into())
            .spawn(move || {
                loop {
                    let job = {
                        let (lock, ready) = &*q;
                        let mut queue = lock.lock().unwrap();
                        while queue.job.is_none() && !queue.shutdown {
                            queue = ready.wait(queue).unwrap();
                        }
                        if queue.shutdown {
                            return;
                        }
                        queue.job.take().unwrap()
                    };
                    let cancelled = || g.load(Ordering::Relaxed) != job.generation;
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        analyze_scene_cancelled(&job.protein, 4.5, job.cell.as_ref(), &cancelled)
                    }));
                    let value = match result {
                        Ok(Some(value)) => Ok(value),
                        Ok(None) => continue,
                        Err(_) => Err("Interface analysis failed; retry the analysis".into()),
                    };
                    if !cancelled() {
                        let _ = tx.send((job.generation, value));
                    }
                }
            });
        if spawn.is_err() {
            generation.store(u64::MAX, Ordering::Relaxed);
        }
        Self {
            queue,
            generation,
            results,
            pending: false,
        }
    }
    pub fn cancel(&mut self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
        self.queue.0.lock().unwrap().job = None;
        while self.results.try_recv().is_ok() {}
        self.pending = false;
    }
    pub fn request(&mut self, protein: &Protein, cell: Option<Cell>) {
        self.cancel();
        let generation = self.generation.load(Ordering::Relaxed);
        self.queue.0.lock().unwrap().job = Some(Job {
            generation,
            protein: protein.clone(),
            cell,
        });
        self.pending = true;
        self.queue.1.notify_one();
    }
    pub fn busy(&self) -> bool {
        self.pending
    }
    pub fn poll(&mut self) -> Option<Result<InterfaceAnalysis, String>> {
        loop {
            match self.results.try_recv() {
                Ok((generation, value))
                    if generation == self.generation.load(Ordering::Relaxed) =>
                {
                    self.pending = false;
                    return Some(value);
                }
                Ok(_) => continue,
                Err(mpsc::TryRecvError::Empty) => return None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    if !self.pending {
                        return None;
                    }
                    self.pending = false;
                    return Some(Err(
                        "Interface analysis worker unavailable; restart the viewer".into(),
                    ));
                }
            }
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel();
        self.queue.0.lock().unwrap().shutdown = true;
        self.queue.1.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replacement_and_cancel_never_publish_stale_results() {
        let mut worker = Worker::new();
        let protein = crate::parser::pdb::load_structure("examples/4HHB.pdb").unwrap();
        for _ in 0..30 {
            worker.request(&protein, None);
            worker.cancel();
            assert!(!worker.busy());
        }
        let empty = Protein {
            name: "empty".into(),
            chains: vec![],
            ligands: vec![],
        };
        worker.request(&empty, None);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            if let Some(result) = worker.poll() {
                assert!(result.unwrap().contacts.is_empty());
                break;
            }
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(!worker.busy());
    }
}
