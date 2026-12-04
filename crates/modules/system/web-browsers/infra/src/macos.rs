//! macOS: the browsers are the applications Launch Services says open a web link
//! (`NSWorkspace`'s applications for an `https` address: the list the system offers for its
//! default browser, a terminal that takes links among them), the default the one it opens
//! with;
//! each known by its bundle's id, named by its bundle's name, started with `open -a`.

use std::path::{Path, PathBuf};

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
