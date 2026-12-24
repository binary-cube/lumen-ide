//! The web browsers installed on this computer, as rules (plan 112a). A [`Browser`] is what
//! the system says it is (its own id, its name, how it's started); the ports find them
//! ([`BrowserFinder`]) and start one on a page ([`BrowserLauncher`]), implemented for each
//! system in the infrastructure. What the systems say is read here as data, so it's tested
//! anywhere: a Linux desktop entry and the default list ([`desktop`]), the Windows
//! registry's answers ([`registry`]); a page's command made from them ([`command`]).
//!
//! A browser's program is never shown nor logged: only its name is the user's to see.

pub mod bundle;
pub mod command;
pub mod desktop;
pub mod executable;
pub mod icons;
pub mod picture;
pub mod registry;

use std::path::{Path, PathBuf};

/// A browser installed here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Browser {
    /// The system's own id for it (a bundle's id, a registry key, a desktop entry's file
    /// name): what a choice is remembered by.
    pub id: String,
    /// Its name, as the system shows it.
    pub name: String,
    /// How it's started on a page.
    pub program: Program,
    /// It's the system's default browser.
    pub default: bool,
}

/// How a browser is started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Program {
    /// An application bundle (macOS), opened with the page by the system.
    Bundle(PathBuf),
    /// A command line, its page's place marked as the system marks it (`%1`, `%u`…): made
    /// into a command by [`command::for_page`].
    Command(String),
}

/// Finds the browsers installed here (a worker's job: it reads the disk or the registry).
pub trait BrowserFinder: Send + Sync {
    /// The browsers found, in any order ([`ordered`] sorts them).
    fn installed(&self) -> Vec<Browser>;

    /// `browser`'s own icon, as the system shows it (`None`: the system doesn't give one here:
    /// our mark for it is shown).
    fn picture(&self, browser: &Browser) -> Option<picture::Picture> {
        let _ = browser;
        None
    }

    /// What the list depends on, as a number that changes when it may have changed (the
    /// places applications are installed, the default's setting): a list made for the same
    /// stamp is still right. `0` when it can't be known (looked for each time).
    fn stamp(&self) -> u64 {
        0
    }
}

/// Starts a browser on a page.
pub trait BrowserLauncher: Send + Sync {
    /// `browser` opened on the page `page` (an absolute path).
    fn open(&self, browser: &Browser, page: &Path) -> Result<(), kernel::Failure>;

    /// `page` opened in the system's default browser, the system's own way.
    fn open_default(&self, page: &Path) -> Result<(), kernel::Failure>;
}

/// The browsers as shown: one per id (the first kept), the default first, then by name
/// (ignoring case).
pub fn ordered(mut found: Vec<Browser>) -> Vec<Browser> {
    let mut seen = std::collections::HashSet::new();
    found.retain(|b| seen.insert(b.id.clone()));
    found.sort_by(|a, b| {
        b.default.cmp(&a.default).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    found
}

#[cfg(test)]
#[path = "../tests/unit/lib.rs"]
mod tests;
