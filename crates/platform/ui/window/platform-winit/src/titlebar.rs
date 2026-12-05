//! Unified title bar on macOS: the app content extends under the (transparent) title
//! bar, and the window buttons (close / minimize / zoom) are centered
//! on the height of the app bar.
//!
//! AppKit puts the buttons back where it keeps them whenever it lays its title bar out again
//! (a resize, the focus, a title, a hover over them, a window floating by): the window
//! watches them ([`Watch`]). A move it hears only asks for one putting back at the loop's
//! next turn — never then and there (AppKit tells a move as it makes it, our own ones too,
//! and a window zooming takes back what's set during its animation: answered at once, that
//! was an endless recursion), never a second while one waits, and never more than a few in
//! a row while AppKit keeps moving them back (it's animating: left to it until it's done).
//! Only what's off by more than half a pixel moves (no fight with AppKit's rounding). In
//! full screen the bar is AppKit's own: left alone.

use std::sync::atomic::{AtomicBool, Ordering};

use objc2_app_kit::{NSView, NSWindow, NSWindowButton};
use objc2_foundation::NSPoint;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// A drag started by the app is in progress (the window is movable until it ends).
// process-wide: the event loop's, one for the app.
static DRAGGING: AtomicBool = AtomicBool::new(false);

#[allow(unsafe_code)]
pub(crate) fn ns_window(window: &winit::window::Window) -> Option<objc2::rc::Retained<NSWindow>> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else { return None };
    // SAFETY: `ns_view` is the winit window's view, alive as long as we hold `&Window`;
    // called on the main thread (the event loop).
    let view: &NSView = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    view.window()
}

/// Moves the window with the mouse (a press on the empty part of the bar): movable just
/// for this drag.
pub(crate) fn start_drag(window: &winit::window::Window) {
    if let Some(ns_window) = ns_window(window) {
        ns_window.setMovable(true);
        DRAGGING.store(true, Ordering::Relaxed);
    }
    if let Err(e) = window.drag_window() {
        tracing::debug!(error = %e, "the window move didn't start");
    }
}

/// The mouse is used again in a window (the drag is over): not movable by AppKit again.
pub(crate) fn end_drag(windows: impl Iterator<Item = impl AsRef<winit::window::Window>>) {
    if DRAGGING.swap(false, Ordering::Relaxed) {
        for window in windows {
            if let Some(ns_window) = ns_window(window.as_ref()) {
                ns_window.setMovable(false);
            }
        }
    }
}

/// Centers the window buttons on a bar `height` logical pixels tall, the first at `left`.
pub(crate) fn layout_buttons(window: &winit::window::Window, height: f64, left: f64) {
    let Some(ns_window) = ns_window(window) else { return };
    // The bar's buttons (project, search…) are under the title bar: AppKit would move the
    // window on any press there, even a click with a slight jitter. The app starts the
    // drag itself, only on the empty part of the bar (`start_drag`).
    if !DRAGGING.load(Ordering::Relaxed) {
        ns_window.setMovable(false);
    }
    let _ = place(&ns_window, (height, left));
}

/// The three buttons, if the window has them.
fn buttons(ns_window: &NSWindow) -> Option<[objc2::rc::Retained<objc2_app_kit::NSButton>; 3]> {
    let buttons = [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ]
    .map(|b| ns_window.standardWindowButton(b));
    let [Some(close), Some(mini), Some(zoom)] = buttons else { return None };
    Some([close, mini, zoom])
}

/// The buttons and their bar where they belong (`height` tall, the first at `left`), each
/// moved only when it isn't there already.
#[allow(unsafe_code)]
fn place(ns_window: &NSWindow, (height, left): (f64, f64)) -> bool {
    // Full screen: the bar slides in its own window, AppKit's to lay out.
    if ns_window.styleMask().contains(objc2_app_kit::NSWindowStyleMask::FullScreen) {
        return false;
    }
    let Some([close, mini, zoom]) = buttons(ns_window) else { return false };
    let mut moved = false;
    // The title bar container (the buttons' grandparent) gets the height of our bar.
    // SAFETY: we only read the window's view hierarchy.
    let container = unsafe { close.superview().and_then(|v| v.superview()) };
    if let Some(container) = container {
        let mut frame = container.frame();
        let y = ns_window.frame().size.height - height;
        if off(frame.size.height, height) || off(frame.origin.y, y) {
            frame.size.height = height;
            frame.origin.y = y;
            container.setFrame(frame);
            moved = true;
        }
    }
    let spacing = mini.frame().origin.x - close.frame().origin.x;
    for (i, button) in [&close, &mini, &zoom].into_iter().enumerate() {
        let size = button.frame().size;
        let origin =
            NSPoint::new(left + spacing * i as f64, ((height - size.height) / 2.0).round());
        let at = button.frame().origin;
        if off(at.x, origin.x) || off(at.y, origin.y) {
            button.setFrameOrigin(origin);
            moved = true;
        }
    }
    moved
}

/// Points apart by more than AppKit's rounding (half a pixel): moved by someone else.
fn off(a: f64, b: f64) -> bool {
    (a - b).abs() > ROUNDING
}

/// What AppKit's own rounding of a frame may change (points): less is where we put it.
const ROUNDING: f64 = 0.5;

/// A window's buttons watched: each time AppKit moves them (or their bar), they're put back.
/// Let go with the window (its observers removed).
pub(crate) struct Watch {
    tokens: Vec<
        objc2::rc::Retained<objc2::runtime::ProtocolObject<dyn objc2::runtime::NSObjectProtocol>>,
    >,
}

impl Drop for Watch {
    #[allow(unsafe_code)]
    fn drop(&mut self) {
        let center = objc2_foundation::NSNotificationCenter::defaultCenter();
        for token in &self.tokens {
            // SAFETY: a token this center gave for an observer it holds.
            unsafe { center.removeObserver(token.as_ref()) };
        }
    }
}

/// Watches `window`'s buttons and their bar (see [`Watch`]); `None`: it has none.
#[allow(unsafe_code)]
pub(crate) fn watch_buttons(
    window: &winit::window::Window,
    height: f64,
    left: f64,
) -> Option<Watch> {
    use std::ptr::NonNull;

    use objc2_app_kit::NSViewFrameDidChangeNotification;
    use objc2_foundation::{NSNotification, NSNotificationCenter};

    use objc2_foundation::NSOperationQueue;

    let ns_window = ns_window(window)?;
    let [close, mini, zoom] = buttons(&ns_window)?;
    // SAFETY: we only read the window's view hierarchy.
    let container = unsafe { close.superview().and_then(|v| v.superview()) };
    let weak = objc2::rc::Weak::from_retained(&ns_window);
    let state = std::rc::Rc::new(Putting::default());
    let block = block2::RcBlock::new(move |_: NonNull<NSNotification>| {
        // One putting back at a time, asked for the loop's next turn (our own moves, told
        // while it runs, ask for nothing); none while AppKit keeps moving them (the
        // window's `Resized` at its end puts them back).
        if state.waiting() || state.queued.replace(true) {
            return;
        }
        let (weak, state) = (weak.clone(), std::rc::Rc::clone(&state));
        let later = block2::RcBlock::new(move || {
            let moved = weak.load().is_some_and(|w| place(&w, (height, left)));
            state.settled(moved);
            state.queued.set(false);
        });
        // SAFETY: the main queue runs the block on the main thread, where AppKit is used.
        unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&later) };
    });
    let center = NSNotificationCenter::defaultCenter();
    let mut tokens = Vec::new();
    let views: [Option<&NSView>; 4] =
        [Some(&close), Some(&mini), Some(&zoom), container.as_deref()];
    for view in views.into_iter().flatten() {
        view.setPostsFrameChangedNotifications(true);
        // SAFETY: a notification name AppKit defines, for this view only; posted on the main
        // thread (no queue: the posting thread), where the block runs.
        let token = unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(NSViewFrameDidChangeNotification),
                Some(view),
                None,
                &block,
            )
        };
        tokens.push(token);
    }
    Some(Watch { tokens })
}

/// How many puttings back in a row may each find the buttons moved again before the watch
/// waits (AppKit animating them: a zoom, a resize).
const PUTTINGS_IN_A_ROW: u32 = 8;
/// How long the watch waits then before it puts them back again.
const WAIT_AFTER: std::time::Duration = std::time::Duration::from_millis(600);

/// A window's putting back of its buttons: one queued, and the ones in a row that had to
/// move something (none moved: AppKit left them, the count starts again).
#[derive(Default)]
struct Putting {
    queued: std::cell::Cell<bool>,
    in_a_row: std::cell::Cell<u32>,
    /// Waiting till then (AppKit kept moving them back).
    until: std::cell::Cell<Option<std::time::Instant>>,
}

impl Putting {
    /// A putting back done (`moved`: something had to move).
    fn settled(&self, moved: bool) {
        if !moved {
            self.in_a_row.set(0);
            return;
        }
        let row = self.in_a_row.get() + 1;
        self.in_a_row.set(row);
        if row >= PUTTINGS_IN_A_ROW {
            self.in_a_row.set(0);
            self.until.set(Some(kernel::time::now() + WAIT_AFTER));
        }
    }

    /// Waiting now (AppKit animating the buttons).
    fn waiting(&self) -> bool {
        self.until.get().is_some_and(|until| kernel::time::now() < until)
    }
}
