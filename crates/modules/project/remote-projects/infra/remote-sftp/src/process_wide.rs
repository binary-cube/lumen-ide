//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

// process-wide: ids unique within the process.
pub(super) static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
