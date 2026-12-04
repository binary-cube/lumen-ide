//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

use super::*;

// process-wide: one text system for the math font, made once.
pub(super) static SHARED: Mutex<Weak<Mutex<TextSystem>>> = Mutex::new(Weak::new());
