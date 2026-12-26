//! A window's display followed (macOS): moved to one with other colors, or its display given
//! another color profile, the window is drawn again, since its image on screen still says
//! the colors of the display it was drawn for.

use std::ptr::NonNull;
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_app_kit::NSWindowDidChangeBackingPropertiesNotification;
use objc2_foundation::{NSNotification, NSNotificationCenter};

/// A window's display watched. Let go with the window (its observer removed).
pub(crate) struct DisplayWatch(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl Drop for DisplayWatch {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        // SAFETY: a token this center gave for an observer it holds.
        unsafe { NSNotificationCenter::defaultCenter().removeObserver(self.0.as_ref()) };
    }
}

/// `window` asked for a frame each time its display's colors (or its scale) change; `None`:
/// it has no window of the system's.
#[allow(unsafe_code)]
pub(crate) fn watch(window: &Arc<winit::window::Window>) -> Option<DisplayWatch> {
    let ns_window = crate::titlebar::ns_window(window)?;
    let weak = Arc::downgrade(window);
    let block = block2::RcBlock::new(move |_: NonNull<NSNotification>| {
        if let Some(window) = weak.upgrade() {
            window.request_redraw();
        }
    });
    // SAFETY: a notification name AppKit defines, for this window only; posted on the main
    // thread (no queue: the posting thread), where the block runs.
    let token = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWindowDidChangeBackingPropertiesNotification),
            Some(&ns_window),
            None,
            &block,
        )
    };
    Some(DisplayWatch(token))
}
