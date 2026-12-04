//! Who to wake, known only later: a view learns the app's waker at its paint (and again in
//! another window), while the workers it started wake through the slot they were given. The
//! lock only moves the waker in or out; the wake itself runs after it's let go.

use std::sync::{Arc, Mutex};

use crate::Wake;
use crate::sync::Locked;

/// A waker set later, shared with the workers that wake it (a clone is the same slot).
#[derive(Clone, Default)]
pub struct WakeSlot(Arc<Mutex<Option<Wake>>>);

impl std::fmt::Debug for WakeSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WakeSlot").field("set", &self.is_set()).finish()
    }
}

impl WakeSlot {
    /// `wake` is who to wake from now on (the latest one given: a view moved to another
    /// window wakes that one). `None` keeps what was there.
    pub fn set(&self, wake: Option<&Wake>) {
        let Some(wake) = wake else { return };
        let mut slot = self.0.locked();
        if !slot.as_ref().is_some_and(|w| Arc::ptr_eq(w, wake)) {
            *slot = Some(Arc::clone(wake));
        }
    }

    /// A waker is known.
    pub fn is_set(&self) -> bool {
        self.0.locked().is_some()
    }

    /// Whoever it holds woken (nobody yet: nothing).
    pub fn wake(&self) {
        let wake = self.0.locked().clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// A waker that wakes whoever the slot holds when it's called (one set after it was
    /// handed out too).
    pub fn waker(&self) -> Wake {
        let slot = self.clone();
        Arc::new(move || slot.wake())
    }
}

#[cfg(test)]
#[path = "../tests/unit/wake.rs"]
mod tests;
