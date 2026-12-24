//! Pictures that threads make ready while others are still shown.

use std::collections::HashSet;
use std::hash::Hash;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Of the time of one picture for what is not to be seen in it yet.
const SHARE: Duration = Duration::from_millis(5);
/// So many that are missing do not make anybody wait: they are there in a moment.
const FEW: usize = 12;
/// Whoever moves over the map all the time needs others in every picture.
const PATIENCE: Duration = Duration::from_secs(4);

/// `V` for each `K` that somebody asked for, made by threads.
pub struct Ahead<K, V> {
    asked: HashSet<K>,
    send: Sender<(K, V)>,
    made: Receiver<(K, V)>,
}

impl<K, V> Default for Ahead<K, V> {
    fn default() -> Self {
        let (send, made) = channel();
        Self { asked: HashSet::new(), send, made }
    }
}

impl<K: Copy + Eq + Hash + Send + 'static, V: Send + 'static> Ahead<K, V> {
    /// Those that nobody has asked for yet are made now.
    pub fn ask(&mut self, wanted: impl IntoIterator<Item = K>, make: impl Fn(K) -> V + Send + Sync + 'static) {
        let new: Vec<K> = wanted.into_iter().filter(|&k| self.asked.insert(k)).collect();
        let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
        let threads = (cores / 2).clamp(1, 4).min(new.len().div_ceil(8));
        let work = Arc::new((Mutex::new(new.into_iter()), make));
        for _ in 0..threads {
            let (work, send) = (work.clone(), self.send.clone());
            let go = move || {
                loop {
                    let next = work.0.lock().unwrap_or_else(PoisonError::into_inner).next();
                    let Some(k) = next else { return };
                    // (nobody waits any more if the match is over)
                    if send.send((k, (work.1)(k))).is_err() {
                        return;
                    }
                }
            };
            if let Err(error) = std::thread::Builder::new().name("ahead".into()).spawn(go) {
                log::warn!("pictures ahead: {error}");
            }
        }
    }

    /// What is ready, as much of it as `until` allows, but at least one.
    pub fn made(&self, until: Instant) -> impl Iterator<Item = (K, V)> + '_ {
        let mut first = true;
        std::iter::from_fn(move || {
            let ok = std::mem::take(&mut first) || Instant::now() < until;
            if ok { self.made.try_recv().ok() } else { None }
        })
    }
}

/// When the work of this picture for the next ones has to stop.
pub fn deadline() -> Instant {
    Instant::now() + SHARE
}

/// Whether what is made ready can be shown.
#[derive(Debug)]
pub struct Patience {
    since: Instant,
    missing: usize,
    asked: bool,
}

impl Default for Patience {
    fn default() -> Self {
        Self { since: Instant::now(), missing: 0, asked: false }
    }
}

impl Patience {
    /// So many were missing in (a part of) this picture.
    pub fn missing(&mut self, count: usize) {
        self.missing = self.missing.saturating_add(count);
        self.asked = true;
    }

    /// Something large is missing.
    pub fn not_yet(&mut self) {
        self.missing(usize::MAX);
    }

    /// Once after every picture.
    pub fn is_over(&mut self) -> bool {
        let there = std::mem::take(&mut self.asked) && self.missing <= FEW;
        self.missing = 0;
        there || self.since.elapsed() > PATIENCE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_made_once() {
        let mut ahead = Ahead::default();
        ahead.ask(0..100u32, |k| k * 2);
        ahead.ask(50..120u32, |k| k * 2);
        let mut got = Vec::new();
        let begun = Instant::now();
        while got.len() < 120 && begun.elapsed().as_secs() < 20 {
            got.extend(ahead.made(deadline()));
            std::thread::yield_now();
        }
        got.sort_unstable();
        assert_eq!(got, (0..120).map(|k| (k, k * 2)).collect::<Vec<_>>());
    }

    #[test]
    fn a_few_do_not_matter() {
        let mut patience = Patience::default();
        assert!(!patience.is_over(), "nobody has looked yet");
        patience.missing(FEW);
        patience.missing(1);
        assert!(!patience.is_over());
        patience.missing(FEW);
        assert!(patience.is_over());
    }
}
