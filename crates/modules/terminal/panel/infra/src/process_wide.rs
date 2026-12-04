//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

// process-wide: ids unique within the process.
pub(super) static NEXT_ID: AtomicU64 = AtomicU64::new(1);

// process-wide: found once on this machine.
pub(super) static SHELLS: OnceLock<Vec<Shell>> = OnceLock::new();
