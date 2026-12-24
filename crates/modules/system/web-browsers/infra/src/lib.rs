//! The web browsers installed on this computer, found and started (plan 112b): the ports of
//! `browsers` implemented for each system.
//! - macOS ([`macos`]): Launch Services, the applications that open a web link and the
//!   default one; started with `open -a`.
//! - Windows ([`windows`]): the registry, through `reg query` (`StartMenuInternet`, the
//!   `https` link's chosen program); started by their command.
//! - Linux ([`linux`]): the desktop entries opening web links in the XDG data folders, the
//!   default from `mimeapps.list`; started by their `Exec`.
//!
//! Each browser's own icon too: macOS gives it; on Linux it's the entry's, in the icon theme's
//! folders; on Windows it's in the program's own file.
//!
//! Finding reads the disk, the registry or the system's database: a worker's job, never the
//! UI thread's. Each finder's stamp says when its list may have changed (the folders
//! applications are installed in, the default's file), so a list is looked for again only
//! then.

pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
pub mod windows;

use std::path::Path;

use browsers::{Browser, BrowserFinder, BrowserLauncher, Program};

/// This system's finder.
pub fn finder() -> Box<dyn BrowserFinder> {
    #[cfg(target_os = "macos")]
    return Box::new(macos::LaunchServices);
    #[cfg(target_os = "windows")]
    return Box::new(windows::RegistryFinder::new(windows::RegExe));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    return Box::new(linux::DesktopFinder::from_environment());
}

/// This system's launcher.
pub fn launcher() -> Box<dyn BrowserLauncher> {
    Box::new(Launcher)
}

/// Starts a browser on a page: a bundle with `open -a`, a command line made into its words
/// (the page in its mark's place). Started apart: it lives on after the app.
#[derive(Debug, Default, Clone, Copy)]
pub struct Launcher;

impl BrowserLauncher for Launcher {
    fn open(&self, browser: &Browser, page: &Path) -> Result<(), kernel::Failure> {
        launch(browser, page).map_err(not_started)
    }

    fn open_default(&self, page: &Path) -> Result<(), kernel::Failure> {
        open_default(page).map_err(not_started)
    }
}

/// A browser that couldn't be started: what the system said.
fn not_started(why: String) -> kernel::Failure {
    kernel::Failure::new(kernel::FailureKind::Other).detail(why)
}

/// `browser` started on `page`.
fn launch(browser: &Browser, page: &Path) -> Result<(), String> {
    {
        let page_text = page.to_string_lossy();
        let words = match &browser.program {
            Program::Bundle(bundle) => vec![
                "open".to_owned(),
                "-a".to_owned(),
                bundle.to_string_lossy().into_owned(),
                page_text.into_owned(),
            ],
            Program::Command(line) => browsers::command::for_page(line, &page_text)
                .ok_or_else(|| "the browser has no program".to_owned())?,
        };
        let Some((program, args)) = words.split_first() else {
            return Err("nothing to run".to_owned());
        };
        start(program, args)
    }
}

/// `page` opened in the system's default browser (its own way of opening a page: `open`,
/// `xdg-open`, the shell's association), started apart.
pub fn open_default(page: &Path) -> Result<(), String> {
    let page = page.to_string_lossy().into_owned();
    if cfg!(target_os = "macos") {
        start("open", &[page])
    } else if cfg!(target_os = "windows") {
        start("rundll32", &["url.dll,FileProtocolHandler".to_owned(), page])
    } else {
        start("xdg-open", &[page])
    }
}

/// The programs that hand a page to a browser and end at once (waited for: nothing left
/// behind).
const HANDING_OVER: [&str; 2] = ["open", "xdg-open"];

/// `program` started apart with `args`, nothing left behind it (on a worker: it waits). One
/// that hands over and ends is waited for; a browser itself (Linux's command) is started by a
/// shell that ends at once, the browser living on alone; on Windows a program started isn't
/// one to reap.
fn start(program: &str, args: &[String]) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut command = if cfg!(unix) && !HANDING_OVER.contains(&program) {
        let mut shell = Command::new("/bin/sh");
        shell.args(["-c", "\"$@\" &", "sh", program]).args(args);
        shell
    } else {
        let mut command = Command::new(program);
        command.args(args);
        command
    };
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if cfg!(unix) {
        child.wait().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// The side an icon is decoded at (pixels): several times a button's, cut to its shape then.
pub(crate) const ICON_SIDE: u32 = 128;

/// An image decoded, as a browser's picture.
pub(crate) fn picture_of(image: &image_decode::Decoded) -> Option<browsers::picture::Picture> {
    let size = (image.width as usize, image.height as usize);
    browsers::picture::Picture::of(size, &image.pixels)
}

/// A number made of the modification times of `paths` (missing ones count as none): it
/// changes when any of them changes.
pub(crate) fn stamp_of<'a>(paths: impl IntoIterator<Item = &'a Path>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for path in paths {
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        modified.hash(&mut hasher);
    }
    hasher.finish().max(1)
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
