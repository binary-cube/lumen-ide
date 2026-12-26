use objc2_core_graphics::{kCGColorSpaceDisplayP3, kCGColorSpaceSRGB};

use super::*;

#[allow(unsafe_code)]
fn colors(p3: bool) -> objc2_core_foundation::CFRetained<CGColorSpace> {
    // SAFETY: constant names exported by Core Graphics, valid for the whole process.
    let name = unsafe { if p3 { kCGColorSpaceDisplayP3 } else { kCGColorSpaceSRGB } };
    CGColorSpace::with_name(Some(name)).unwrap()
}

/// A configuration leaves the layer with no colors of its own: they're said again, and
/// another display's take their place.
#[test]
fn a_layer_always_says_its_display_colors() {
    let layer = CAMetalLayer::new();
    layer.setColorspace(None);
    for (wanted, changes) in [(colors(false), true), (colors(false), false), (colors(true), true)] {
        assert_eq!(tell_colors(&layer, &wanted), changes);
        assert!(layer.colorspace().as_deref() == Some(&*wanted));
    }
    layer.setColorspace(None);
    assert!(tell_colors(&layer, &colors(true)));
    assert!(layer.colorspace().as_deref() == Some(&*colors(true)));
}

/// A layer in no window has no display to follow.
#[test]
fn a_layer_without_a_window_has_no_display() {
    assert!(display_colors(&CAMetalLayer::new()).is_none());
}
