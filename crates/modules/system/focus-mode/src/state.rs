//! Whether Focus mode is on: the module's, for all the app's windows (each asks at its frames),
//! shared by its button, its command and its emphasis. Off at start: a mode for a while, not a
//! setting.

use std::sync::atomic::{AtomicBool, Ordering};

/// On or off.
#[derive(Debug, Default)]
pub struct FocusState(AtomicBool);

impl FocusState {
    pub fn is_on(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, on: bool) {
        self.0.store(on, Ordering::Relaxed);
    }

    /// On if it was off, off if it was on; returns the new state.
    pub fn toggle(&self) -> bool {
        !self.0.fetch_xor(true, Ordering::Relaxed)
    }
}

#[cfg(test)]
#[path = "../tests/unit/state.rs"]
mod tests;
