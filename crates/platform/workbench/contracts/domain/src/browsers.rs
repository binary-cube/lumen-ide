//! The web browsers installed on this computer, for modules that open a page in one (a page's
//! preview offering "Open in ›") without knowing who finds them: whoever does answers.

use std::path::PathBuf;

use kernel::Request;

/// A browser, as a menu shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserChoice {
    /// What it's known and remembered by (the system's own id for it).
    pub id: String,
    /// Its name, as the system shows it.
    pub name: String,
    /// It's the system's default browser.
    pub default: bool,
    /// Its mark among the app's icons (`None`: the generic one).
    pub icon: Option<&'static str>,
}

/// The browsers installed here, the default first. Asked for the first time, they're looked
/// for in the background: asked again later, they're there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstalledBrowsers;

impl Request for InstalledBrowsers {
    /// `None`: being looked for (ask again in a moment).
    type Answer = Option<Vec<BrowserChoice>>;
}

/// Opens `page` (an absolute path to a page) in the browser known by `browser` (`None`: the
/// default one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenInBrowser {
    pub page: PathBuf,
    pub browser: Option<String>,
}

impl Request for OpenInBrowser {
    /// Whether it was started (it opens in the background).
    type Answer = bool;
}
