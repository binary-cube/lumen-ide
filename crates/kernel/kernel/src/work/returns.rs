//! The results of a view's workers, many at once (`Returns`): each worker sends what it found
//! with the [`ReturnTo`] it was given and the window is woken, once per batch however many
//! arrive; the UI thread takes them all at its poll ([`Returns::drain`]). A [`Pending`] is
//! one result; this is a box for any number of them, kept by the one who drains it.
//!
//! [`Pending`]: super::Pending

use std::sync::Arc;

use crate::Wake;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

/// The box the results arrive in (the UI thread's).
#[derive(Debug)]
pub struct Returns<T> {
    tx: Sender<T>,
    rx: Receiver<T>,
    /// Something arrived since the last drain: a batch wakes the window once.
    arrived: Arc<AtomicBool>,
}

impl<T> Default for Returns<T> {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx, arrived: Arc::default() }
    }
}

impl<T> Returns<T> {
    /// A way back for one worker: what it sends arrives here, `wake` told of a new batch.
    pub fn to(&self, wake: Wake) -> ReturnTo<T> {
        ReturnTo { tx: self.tx.clone(), arrived: Arc::clone(&self.arrived), wake }
    }

    /// Everything that arrived since the last drain, in order.
    pub fn drain(&self) -> Vec<T> {
        self.arrived.store(false, Ordering::Release);
        self.rx.try_iter().collect()
    }
}

/// A worker's way back to a [`Returns`].
pub struct ReturnTo<T> {
    tx: Sender<T>,
    arrived: Arc<AtomicBool>,
    wake: Wake,
}

impl<T> Clone for ReturnTo<T> {
    fn clone(&self) -> Self {
        Self {
            tx: self.tx.clone(),
            arrived: Arc::clone(&self.arrived),
            wake: Arc::clone(&self.wake),
        }
    }
}

impl<T> std::fmt::Debug for ReturnTo<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReturnTo").finish_non_exhaustive()
    }
}

impl<T> ReturnTo<T> {
    /// `result` sent back; `false` once the box is gone (the worker then stops). The first
    /// result since the last drain wakes the window.
    pub fn send(&self, result: T) -> bool {
        if self.tx.send(result).is_err() {
            return false;
        }
        if !self.arrived.swap(true, Ordering::AcqRel) {
            (self.wake)();
        }
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/work/returns.rs"]
mod tests;
