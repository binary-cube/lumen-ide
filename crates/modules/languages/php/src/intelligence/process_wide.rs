//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

// process-wide: compiled once, read only.
pub(super) static INCLUDE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r#"\b(?:include|require)(?:_once)?\s*\(?\s*(?:__DIR__\s*\.\s*)?['"]([^'"]+)['"]"#)
        .ok()
});

// process-wide: compiled once, read only.
pub(super) static NAMESPACE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?m)^namespace\s+[^;{]+;[^\n]*").ok());

// process-wide: compiled once, read only.
pub(super) static TYPE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*(?:abstract\s+|final\s+|readonly\s+)*(?:class|interface|trait|enum)\s")
        .ok()
});

// process-wide: compiled once, read only.
pub(super) static USE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?m)^use\s+[^;(]+;[^\n]*").ok());
