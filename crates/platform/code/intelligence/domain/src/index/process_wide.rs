//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

/// Every index's library files, by their packed bytes (plan 76b).
// process-wide: every index's library files, one copy shared.
pub(super) static LIBRARY: std::sync::LazyLock<kernel::Interner<Packed>> =
    std::sync::LazyLock::new(kernel::Interner::default);

/// The versions given (one counter for every index: two never share one).
// process-wide: ids unique within the process.
pub(super) static VERSIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
