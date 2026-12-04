//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

/// The look every bar paints with (set from the settings, read at each paint).
// process-wide: the user's settings, the same for every window.
pub(super) static LOOK: RwLock<ScrollbarLook> = RwLock::new(ScrollbarLook::DEFAULT);
