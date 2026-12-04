//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

// process-wide: one HTTP client for the process.
pub(super) static TRANSPORT: std::sync::OnceLock<Arc<http_transport::UreqTransport>> =
    std::sync::OnceLock::new();
