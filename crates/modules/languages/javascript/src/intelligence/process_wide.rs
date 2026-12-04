//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

// process-wide: compiled once, read only.
pub(super) static DECL: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\b(?:let|const|var)\s+([A-Za-z_$][\w$]*)").ok());
