//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

/// Each open project's search memory, by its identity (never its name or path).
// process-wide: each open project's, held weakly by its index: gone with the project.
pub(super) static MEMORY: PerProject<SearchMemory> = PerProject::new();
