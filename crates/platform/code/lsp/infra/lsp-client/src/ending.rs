//! A server's driver ending, as a signal: read at once ([`Ending::ended`]), or waited for up to
//! a deadline ([`Ending::wait_until`]) by whoever stopped it — asleep until it's told, never
//! looking again and again.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Instant;

use kernel::sync::Locked;

/// Whether a driver ended, shared by it and whoever waits for it (cloned through an `Arc`).
#[derive(Debug, Default)]
pub struct Ending {
    ended: Mutex<bool>,
    told: Condvar,
}

impl Ending {
    /// The driver ended (the waiting ones told, once the lock is let go).
    pub(crate) fn end(&self) {
        *self.ended.locked() = true;
        self.told.notify_all();
    }

    /// It ended.
    pub fn ended(&self) -> bool {
        *self.ended.locked()
    }

    /// Waits until it ends or `until` comes: whether it ended.
    pub fn wait_until(&self, until: Instant) -> bool {
        let mut ended = self.ended.locked();
        while !*ended {
            let Some(left) = until.checked_duration_since(Instant::now()) else { break };
            ended = self.told.wait_timeout(ended, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        *ended
    }
}

#[cfg(test)]
#[path = "../tests/unit/ending.rs"]
mod tests;
