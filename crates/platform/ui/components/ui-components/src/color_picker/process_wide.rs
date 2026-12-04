//! This file's process-wide state, each with why it's the process's (`check-deps`: no new
//! one without a reason).

/// See [`super::ColorPicker::enable_eyedropper`].
// process-wide: whether this system has an eyedropper, told once by the app.
pub(super) static EYEDROPPER: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
