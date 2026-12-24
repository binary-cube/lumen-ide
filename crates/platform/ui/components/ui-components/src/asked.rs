//! Questions a view asks of a worker and keeps the answers to, by key (a proxy with a memo):
//! whether a path a terminal's text names is a file, whether a destination typed is taken.
//! The UI thread never asks the disk itself: it reads what's known ([`Asked::get`]), asks for
//! what isn't ([`Asked::ask`]: one at a time, the latest key wins) and takes the answer at its
//! next paint ([`Asked::poll`]), woken by the worker. At most `most` answers are kept, the
//! oldest let go. Without a window to wake (tests, snapshots) the question is answered at once.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

use kernel::Wake;
use kernel::work::Pending;

/// The answers known by key, and the question being asked.
pub struct Asked<K, V> {
    pool: &'static str,
    most: usize,
    known: HashMap<K, V>,
    /// The keys in the order their answers came (the oldest let go first).
    order: VecDeque<K>,
    asking: Pending<(K, V)>,
    /// The key asked, while its answer is awaited.
    wanted: Option<K>,
    wake: Option<Wake>,
}

impl<K, V> std::fmt::Debug for Asked<K, V> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asked")
            .field("pool", &self.pool)
            .field("known", &self.known.len())
            .finish_non_exhaustive()
    }
}

impl<K, V> Asked<K, V>
where
    K: Clone + Eq + Hash + Send + 'static,
    V: Send + 'static,
{
    /// Asked on worker pool `pool`, at most `most` answers kept.
    pub fn new(pool: &'static str, most: usize) -> Self {
        Self {
            pool,
            most,
            known: HashMap::new(),
            order: VecDeque::new(),
            asking: Pending::default(),
            wanted: None,
            wake: None,
        }
    }

    /// The window's waker, told at the paint: an answer then wakes it.
    pub fn set_wake(&mut self, wake: &Option<Wake>) {
        self.asking.set_waker(wake);
        self.wake.clone_from(wake);
    }

    /// The answer for `key`, when it's known.
    pub fn get(&self, key: &K) -> Option<&V> {
        self.known.get(key)
    }

    /// Asks `answer(key)` on the worker, unless it's known or being asked.
    pub fn ask(&mut self, key: K, answer: fn(&K) -> V) {
        if self.known.contains_key(&key) || self.wanted.as_ref() == Some(&key) {
            return;
        }
        if self.wake.is_none() {
            let value = answer(&key);
            self.keep((key, value));
            return;
        }
        self.wanted = Some(key.clone());
        self.asking.start(self.pool, move || {
            let value = answer(&key);
            (key, value)
        });
    }

    /// The answer come back since, kept: `true` when there was one.
    pub fn poll(&mut self) -> bool {
        let Some(answered) = self.asking.take() else { return false };
        self.wanted = None;
        self.keep(answered);
        true
    }

    fn keep(&mut self, (key, value): (K, V)) {
        if self.known.insert(key.clone(), value).is_none() {
            self.order.push_back(key);
        }
        while self.order.len() > self.most {
            if let Some(old) = self.order.pop_front() {
                self.known.remove(&old);
            }
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/asked.rs"]
mod tests;
