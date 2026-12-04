//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

/// The view of every open project, chosen last (kept while the app runs).
// process-wide: the user's last choice, kept while the app runs.
pub(super) static ALL_PROJECTS: AtomicBool = AtomicBool::new(false);

// process-wide: the user's settings, the same for every window.
pub(super) static PREFERENCES: Mutex<Option<Preferences>> = Mutex::new(None);

/// The tests changing the preferences (or the hubs' timing) take turns.
#[cfg(test)]
// process-wide: tests only: one test at a time touches what the process shares.
pub(crate) static PREFERENCES_TESTS: Mutex<()> = Mutex::new(());
