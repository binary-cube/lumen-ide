//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

/// The open projects' sources, by the project's identity.
// process-wide: each open project's, let go when it closes.
pub(super) static PROJECTS: Mutex<Vec<Arc<Sessions>>> = Mutex::new(Vec::new());

/// The idle watch's next sweep, while it's on (on the process's clock: dropped, it's off).
// process-wide: the one idle watch of the app.
pub(super) static WATCHING: Mutex<Option<kernel::work::Deadline>> = Mutex::new(None);
