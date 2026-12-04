//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

#[cfg(feature = "snapshot")]
use super::*;
#[cfg(feature = "snapshot")]
use std::sync::Mutex;

/// Where the snapshot's mouse rests (`snapshot-point:<tool>`).
#[cfg(feature = "snapshot")]
// process-wide: the snapshots' mouse.
pub static SNAPSHOT_POINT: Mutex<Option<Point>> = Mutex::new(None);
