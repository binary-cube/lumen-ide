//! Tweaks to the Metal layer on macOS so that window resizing doesn't produce
//! "ghosts" (doubled text).
//!
//! Without them, during a resize macOS shows the old frame stretched to the new
//! size (`contentsGravity = resize`), and the new frame appears out of sync with
//! the window animation; the two images overlap for a few frames.

use objc2_core_graphics::CGColorSpace;
use objc2_quartz_core::{CALayer, CAMetalLayer, kCAGravityBottomLeft};

/// Configures the surface's `CAMetalLayer`:
/// - `presentsWithTransaction` off (see [`set_transactional`]: on only while resizing);
/// - `contentsGravity`: old content is no longer stretched to the new size but stays
///   visually anchored to the top-left corner (on macOS the layer's origin is bottom-left,
///   so the matching constant is `BottomLeft`).
#[allow(unsafe_code)]
pub(crate) fn configure_layer(surface: &wgpu::Surface<'_>) {
    // SAFETY: we use the hal handle only to read the layer and set two properties
    // on it; we don't destroy or replace the resource, and the guard is released immediately.
    let Some(hal) = (unsafe { surface.as_hal::<wgpu::hal::api::Metal>() }) else {
        tracing::debug!("the surface doesn't use Metal; the layer stays as is");
        return;
    };
    let layer = hal.render_layer().lock();
    layer.setPresentsWithTransaction(false);
    // SAFETY: `kCAGravityBottomLeft` is an NSString constant exported by QuartzCore, valid
    // for the whole lifetime of the process.
    layer.setContentsGravity(unsafe { kCAGravityBottomLeft });
}

/// `presentsWithTransaction`: the frame is presented in sync with the window's Core
/// Animation transaction (wgpu-hal reads the property every frame and does `commit` +
/// `waitUntilScheduled` + `present`). Needed only while the window is being resized (no
/// stretched frame); otherwise every frame would wait on the main thread.
#[allow(unsafe_code)]
pub(crate) fn set_transactional(surface: &wgpu::Surface<'_>, on: bool) {
    // SAFETY: as in `configure_layer`: one property set on the layer, guard released at once.
    let Some(hal) = (unsafe { surface.as_hal::<wgpu::hal::api::Metal>() }) else { return };
    hal.render_layer().lock().setPresentsWithTransaction(on);
}

/// The layer says its images hold the colors of the display its window is on: shown as they
/// are, unconverted, as with no color space at all — but said the same for every image.
/// With none (what wgpu sets at each configuration), the system marks each image of the
/// pool by itself, and the two may end up read differently (one as the display's, one as
/// sRGB): the whole window then changes its shade at every frame, until the pool is made
/// again. Asked at each frame and before each image: a window moved to another display, or one
/// configured again, is followed. `true` when they changed (the image on screen says others).
/// Only on the main thread, where a window can be asked.
#[allow(unsafe_code)]
pub(crate) fn follow_display_colors(surface: &wgpu::Surface<'_>) -> bool {
    if objc2::MainThreadMarker::new().is_none() {
        return false;
    }
    // SAFETY: as in `configure_layer`: one property set on the layer, guard released at once.
    let Some(hal) = (unsafe { surface.as_hal::<wgpu::hal::api::Metal>() }) else { return false };
    let layer = hal.render_layer().lock();
    display_colors(&layer).is_some_and(|colors| tell_colors(&layer, &colors))
}

/// The colors of the display showing `layer`'s window; `None` without a window. Called on
/// the main thread.
#[allow(unsafe_code)]
fn display_colors(layer: &CALayer) -> Option<objc2::rc::Retained<CGColorSpace>> {
    let mut above = layer.superlayer();
    while let Some(layer) = above {
        if let Some(view) = layer.delegate() {
            // SAFETY: the delegate of a layer AppKit made for a view is that view (the engine
            // finds the window the same way), and `window` gives its window or nothing.
            let window: Option<objc2::rc::Retained<objc2_app_kit::NSWindow>> =
                unsafe { objc2::msg_send![&*view, window] };
            return window?.colorSpace()?.CGColorSpace();
        }
        above = layer.superlayer();
    }
    None
}

/// `layer`'s images said to hold `colors`; `false`, nothing set, when it says so already.
fn tell_colors(layer: &CAMetalLayer, colors: &CGColorSpace) -> bool {
    let changed = layer.colorspace().as_deref() != Some(colors);
    if changed {
        layer.setColorspace(Some(colors));
    }
    changed
}

/// The frame shown with the window's transaction is put on screen now: the transaction is
/// committed at once instead of when the run loop turns. Until then its image is held, so a
/// second frame in the same turn (the focus and the visibility arriving together, a key)
/// would find no free image of the two and wait for the system's limit, a whole second.
/// Only on the main thread: the window's transaction is its (another thread's is its own).
pub(crate) fn commit_transaction() {
    if objc2::MainThreadMarker::new().is_some() {
        objc2_quartz_core::CATransaction::flush();
    }
}

/// The layer taken out of the window (its pool emptied first): once the surface holding it
/// goes, so do all its images — the one on screen too, and one presented while the window
/// was covered, which never reaches the screen and is otherwise held until it's shown again.
/// Making the surface smaller isn't enough there: a covered window gets no image to present.
#[allow(unsafe_code)]
pub(crate) fn detach_layer(surface: &wgpu::Surface<'_>) {
    // SAFETY: as in `configure_layer`: the layer read, changed and taken off its parent; the
    // surface still owns it and drops it; the guard is released at once.
    let Some(hal) = (unsafe { surface.as_hal::<wgpu::hal::api::Metal>() }) else { return };
    let layer = hal.render_layer().lock();
    layer.setDrawableSize(objc2_core_foundation::CGSize::new(1.0, 1.0));
    layer.removeFromSuperlayer();
}

/// A new surface's layer put under everything else in the window: the engine adds it on
/// top of the view's layers (`addSublayer`), so a surface made again (a window given its
/// images back) would cover the pages shown over the views (a draw.io tab, a response's
/// preview) — they'd show only what the app drew under them. The first one was alone there.
#[allow(unsafe_code)]
pub(crate) fn lower_layer(surface: &wgpu::Surface<'_>) {
    // SAFETY: as in `configure_layer`: the layer read and moved among its parent's
    // sublayers (to the first place); the guard is released at once.
    let Some(hal) = (unsafe { surface.as_hal::<wgpu::hal::api::Metal>() }) else { return };
    let layer = hal.render_layer().lock();
    if let Some(parent) = layer.superlayer() {
        parent.insertSublayer_atIndex(&layer, 0);
    }
}

/// The layer's images not on screen are given back: a change of size empties its pool. It's
/// set back to the window's `size` at once — that makes no image (one is made at the next
/// frame), and the layer never stays one pixel large: the system would show that, black,
/// when the window is activated, before a frame of ours comes. The image shown stays up.
#[allow(unsafe_code)]
pub(crate) fn release_spare_drawables(surface: &wgpu::Surface<'_>, (width, height): (u32, u32)) {
    // SAFETY: as in `configure_layer`: one property set on the layer (twice), guard released
    // at once.
    let Some(hal) = (unsafe { surface.as_hal::<wgpu::hal::api::Metal>() }) else { return };
    let layer = hal.render_layer().lock();
    layer.setDrawableSize(objc2_core_foundation::CGSize::new(1.0, 1.0));
    if width > 0 && height > 0 {
        layer.setDrawableSize(objc2_core_foundation::CGSize::new(
            f64::from(width),
            f64::from(height),
        ));
    }
}

#[cfg(test)]
#[path = "../tests/unit/macos.rs"]
mod tests;
