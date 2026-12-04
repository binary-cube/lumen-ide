//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

// process-wide: one time base for the process.
pub(super) static EPOCH: OnceLock<Instant> = OnceLock::new();

// process-wide: the terminals' rows parked on disk, every terminal's, one watcher.
pub(super) static WATCHED: Mutex<Watched> =
    Mutex::new(Watched { sessions: Vec::new(), running: false });
