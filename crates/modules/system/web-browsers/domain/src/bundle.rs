//! macOS: which of the applications that open a web link are browsers a person opens pages in.
//! The system lists every application that takes links: a terminal does too (it fetches
//! them), and so do the copies a tool downloads for itself (a test runner's).

use std::path::{Component, Path};

/// What an application says it does with web pages, in its description
/// (`NSUserActivityTypes`): a browser says it, as the system asks of one offered as the
/// default.
pub const BROWSING: &str = "NSUserActivityTypeBrowsingWeb";

/// The application at `path` is offered: it's the system's `default` (chosen by the user,
/// whatever it is), or it `browses` the web and isn't a copy kept in a cache.
pub fn offered(path: &Path, (browses, default): (bool, bool)) -> bool {
    default || (browses && !in_cache(path))
}

/// `path` is in a folder a program keeps for itself: a hidden one (`~/.cache/…`), or a
/// `Caches` one.
fn in_cache(path: &Path) -> bool {
    path.components().any(|c| match c {
        Component::Normal(name) => name == "Caches" || name.as_encoded_bytes().starts_with(b"."),
        _ => false,
    })
}

#[cfg(test)]
#[path = "../tests/unit/bundle.rs"]
mod tests;
