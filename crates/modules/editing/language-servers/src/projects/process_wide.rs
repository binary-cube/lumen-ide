//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

/// How long a project behind another's waits before its servers stop, whatever the setting
/// says (tests).
// process-wide: how long it waits, set by a test or a measurement.
pub(super) static BEHIND_AFTER: Mutex<Option<Duration>> = Mutex::new(None);

/// How long a server without documents waits before it stops, whatever the setting says
/// (measurements: seconds instead of the setting's minutes).
// process-wide: how long it waits, set by a test or a measurement.
pub(super) static IDLE_AFTER: Mutex<Option<std::time::Duration>> = Mutex::new(None);

// process-wide: how servers start, set by the app or by a test.
pub(super) static LAUNCH: Mutex<Option<LaunchWith>> = Mutex::new(None);

/// [`LEFT_AFTER`], whatever it and the setting say (tests).
// process-wide: how long it waits, set by a test or a measurement.
pub(super) static LEFT_FORCED: Mutex<Option<Duration>> = Mutex::new(None);

/// How long a question waits for its answer (tests: shorter, to see a timeout).
// process-wide: how long it waits, set by a test or a measurement.
pub(super) static REQUEST_TIMEOUT: Mutex<Option<std::time::Duration>> = Mutex::new(None);
