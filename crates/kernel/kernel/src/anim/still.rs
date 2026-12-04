//! Motion turned off for the whole app ([`still`]: the user chose it, Settings → Appearance →
//! Animations, or the system asks for less motion): every movement is at its end at once and
//! asks no frame — a zero time everywhere (`look::INSTANT`), nothing else changes.

use std::sync::atomic::{AtomicBool, Ordering};

// process-wide: the user's choice (or the system's), the same for every window.
static STILL: AtomicBool = AtomicBool::new(false);

/// Motion off (`true`) or on, for the whole app.
pub fn set_still(on: bool) {
    STILL.store(on, Ordering::Relaxed);
}

/// Motion is off: every movement at its end at once.
pub fn still() -> bool {
    STILL.load(Ordering::Relaxed) || test::still_here()
}

/// A test turns motion off on its own thread only (tests run side by side in one process).
#[cfg(any(test, feature = "test-clock"))]
pub fn still_on_this_thread(on: bool) {
    test::STILL_HERE.with(|s| s.set(on));
}

#[cfg(any(test, feature = "test-clock"))]
mod test {
    thread_local! {
        // process-wide: per thread — a test's own choice.
        pub(super) static STILL_HERE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    pub(super) fn still_here() -> bool {
        STILL_HERE.with(std::cell::Cell::get)
    }
}

#[cfg(not(any(test, feature = "test-clock")))]
mod test {
    #[inline]
    pub(super) fn still_here() -> bool {
        false
    }
}
