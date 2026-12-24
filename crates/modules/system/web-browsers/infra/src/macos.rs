//! macOS: the browsers are the applications Launch Services says open a web link
//! (`NSWorkspace`'s applications for an `https` address: the list the system offers for its
//! default browser), without what takes links but isn't one ([`browsers::bundle`]: a terminal,
//! a tool's own copy); the default the one it opens with;
//! each known by its bundle's id, named by its bundle's name, started with `open -a`.

use std::path::{Path, PathBuf};

use browsers::picture::Picture;
use browsers::{Browser, BrowserFinder, Program};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSString, NSURL};

/// The address asked about: any web link's applications are the browsers.
const PROBE: &str = "https://example.org/";

/// Where applications are installed (the list may have changed when one of them did), and
/// the file Launch Services keeps the user's choices in.
const WATCHED: [&str; 3] = [
    "/Applications",
    "Library/Preferences/com.apple.LaunchServices/com.apple.launchservices.secure.plist",
    "Applications",
];

/// Finds the browsers through Launch Services.
#[derive(Debug, Default, Clone, Copy)]
pub struct LaunchServices;

impl BrowserFinder for LaunchServices {
    fn installed(&self) -> Vec<Browser> {
        autoreleasepool(|_| {
            let (bundles, default) = applications();
            bundles
                .into_iter()
                .filter(|bundle| {
                    let chosen = default.as_deref() == Some(bundle.as_path());
                    browsers::bundle::offered(
                        bundle,
                        browsers::bundle::AppFacts { browses: browses(bundle), default: chosen },
                    )
                })
                .map(|bundle| {
                    let name = bundle
                        .file_stem()
                        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                    let id = bundle_id(&bundle).unwrap_or_else(|| name.clone());
                    Browser {
                        default: default.as_deref() == Some(bundle.as_path()),
                        id,
                        name,
                        program: Program::Bundle(bundle),
                    }
                })
                .collect()
        })
    }

    fn picture(&self, browser: &Browser) -> Option<Picture> {
        let Program::Bundle(bundle) = &browser.program else { return None };
        autoreleasepool(|_| icon_of(bundle))
    }

    fn stamp(&self) -> u64 {
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        let paths: Vec<PathBuf> = WATCHED
            .iter()
            .map(|p| if p.starts_with('/') { PathBuf::from(p) } else { home.join(p) })
            .collect();
        crate::stamp_of(paths.iter().map(PathBuf::as_path))
    }
}

/// The bundles that open a web link (the same list the system offers for its default
/// browser), and the default one.
fn applications() -> (Vec<PathBuf>, Option<PathBuf>) {
    let probe = NSString::from_str(PROBE);
    // SAFETY: `URLWithString:`, `URLsForApplicationsToOpenURL:` (macOS 12+) and
    // `URLForApplicationToOpenURL:` are called with their declared types; the objects returned
    // are retained (`Retained`) or read before the pool around this call drains.
    #[allow(unsafe_code)]
    unsafe {
        let url: Option<Retained<NSURL>> = msg_send![class!(NSURL), URLWithString: &*probe];
        let Some(url) = url else { return (Vec::new(), None) };
        // Through its type, so AppKit is linked (the class found by name otherwise isn't).
        let workspace = objc2_app_kit::NSWorkspace::sharedWorkspace();
        let listed: Option<Retained<AnyObject>> =
            msg_send![&*workspace, URLsForApplicationsToOpenURL: &*url];
        let mut bundles = Vec::new();
        if let Some(listed) = listed {
            let count: usize = msg_send![&*listed, count];
            for i in 0..count {
                let item: *mut NSURL = msg_send![&*listed, objectAtIndex: i];
                bundles.extend(item.as_ref().and_then(path_of));
            }
        }
        let default: Option<Retained<NSURL>> =
            msg_send![&*workspace, URLForApplicationToOpenURL: &*url];
        (bundles, default.as_deref().and_then(path_of))
    }
}

/// The side an application's icon is drawn at (pixels): several times a button's, cut to its
/// shape then.
const ICON_SIDE: usize = 128;

/// The icon the system shows for `bundle`, drawn into memory.
fn icon_of(bundle: &Path) -> Option<Picture> {
    use objc2::AnyThread;
    use objc2_app_kit::{
        NSBitmapImageRep, NSDeviceRGBColorSpace, NSGraphicsContext, NSImageInterpolation,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    let path = NSString::from_str(&bundle.to_string_lossy());
    let icon = objc2_app_kit::NSWorkspace::sharedWorkspace().iconForFile(&path);
    let side = ICON_SIDE as isize;
    // SAFETY: no planes given: the rep allocates its own buffer, `side` rows of `side * 4`
    // bytes, freed with it.
    #[allow(unsafe_code)]
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            side,
            side,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            side * 4,
            32,
        )
    }?;
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
    // This thread's own drawing state: put back after.
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    context.setImageInterpolation(NSImageInterpolation::High);
    let length = ICON_SIDE as f64;
    icon.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(length, length)));
    context.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();
    let data = rep.bitmapData();
    if data.is_null() {
        return None;
    }
    // SAFETY: the rep's own buffer, of exactly this many bytes (asked above), alive and not
    // written while it's read.
    #[allow(unsafe_code)]
    let pixels = unsafe { std::slice::from_raw_parts(data, ICON_SIDE * ICON_SIDE * 4) };
    Picture::of_premultiplied(ICON_SIDE, pixels)
}

/// A file address's path.
fn path_of(url: &NSURL) -> Option<PathBuf> {
    // SAFETY: `path` is called on a valid `NSURL`; the string is copied at once.
    #[allow(unsafe_code)]
    let path: Option<Retained<NSString>> = unsafe { msg_send![url, path] };
    path.map(|p| PathBuf::from(p.to_string()))
}

/// The bundle's identifier (`org.example.browser`).
fn bundle_id(bundle: &Path) -> Option<String> {
    let path = NSString::from_str(&bundle.to_string_lossy());
    // SAFETY: `bundleWithPath:` and `bundleIdentifier` are called with their declared types;
    // the identifier is copied at once.
    #[allow(unsafe_code)]
    unsafe {
        let found: Option<Retained<AnyObject>> =
            msg_send![class!(NSBundle), bundleWithPath: &*path];
        let id: Option<Retained<NSString>> = msg_send![&*found?, bundleIdentifier];
        id.map(|s| s.to_string())
    }
}

/// The bundle says it browses the web (its description's `NSUserActivityTypes`).
fn browses(bundle: &Path) -> bool {
    let path = NSString::from_str(&bundle.to_string_lossy());
    let key = NSString::from_str("NSUserActivityTypes");
    let browsing = NSString::from_str(browsers::bundle::BROWSING);
    // SAFETY: `bundleWithPath:`, `objectForInfoDictionaryKey:`, `isKindOfClass:` and
    // `containsObject:` are called with their declared types, the last one only on an array.
    #[allow(unsafe_code)]
    unsafe {
        let found: Option<Retained<AnyObject>> =
            msg_send![class!(NSBundle), bundleWithPath: &*path];
        let Some(found) = found else { return false };
        let types: Option<Retained<AnyObject>> =
            msg_send![&*found, objectForInfoDictionaryKey: &*key];
        let Some(types) = types else { return false };
        let is_array: bool = msg_send![&*types, isKindOfClass: class!(NSArray)];
        is_array && msg_send![&*types, containsObject: &*browsing]
    }
}
