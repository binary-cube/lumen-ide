//! The browsers known: looked for on a worker at the first need (the finder's port), the
//! result taken at the next read; looked for again at most once in [`LOOK_AGAIN`] while
//! something reads them, and then read again only when the finder's stamp changed (an
//! application installed, the default changed). A page is opened on a worker too, the list
//! made there first if it isn't known yet.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use browsers::picture::Picture;
use browsers::{Browser, BrowserFinder, BrowserLauncher};
use icons::Pictures;
use kernel::work::Pending;

use crate::POOL;

/// How long a list is trusted before the system is asked whether it changed (a browser is
/// installed rarely; asking costs a worker a moment, and only while a menu or a module asks).
pub const LOOK_AGAIN: Duration = Duration::from_secs(5 * 60);

/// What a look found: the stamp it was made for, and the list (`None`: the same as before).
type Looked = (u64, Option<Vec<(Browser, Option<Picture>)>>);

/// The names the browsers' own icons go by among the app's, in the list's order (the ones past
/// them show our marks).
const PICTURED: [&str; 12] = [
    "browser-own-1",
    "browser-own-2",
    "browser-own-3",
    "browser-own-4",
    "browser-own-5",
    "browser-own-6",
    "browser-own-7",
    "browser-own-8",
    "browser-own-9",
    "browser-own-10",
    "browser-own-11",
    "browser-own-12",
];

/// A browser as shown: with its icon's name (its own icon, else our mark for it; `None`: the
/// generic one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub browser: Browser,
    pub icon: Option<&'static str>,
}

/// The browsers known, and the look under way.
pub struct Known {
    finder: Arc<dyn BrowserFinder>,
    launcher: Arc<dyn BrowserLauncher>,
    list: Option<Vec<Shown>>,
    /// Their own icons, for the app's to draw.
    pictures: Arc<Pictures>,
    /// The finder's stamp the list was made for.
    stamp: u64,
    /// When the system was last asked.
    looked: Option<Instant>,
    look: Pending<Looked>,
}

impl std::fmt::Debug for Known {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Known").field("browsers", &self.list.as_ref().map(Vec::len)).finish()
    }
}

impl Known {
    /// The browsers `finder` finds, `launcher` opens; their icons put in `pictures`.
    pub fn new(
        (finder, launcher): (Arc<dyn BrowserFinder>, Arc<dyn BrowserLauncher>),
        pictures: Arc<Pictures>,
    ) -> Self {
        let look = Pending::default();
        Self { finder, launcher, list: None, pictures, stamp: 0, looked: None, look }
    }

    /// The browsers, the default first (`None`: being looked for); a look started when none
    /// was made yet, or the last is older than [`LOOK_AGAIN`].
    pub fn listed(&mut self) -> Option<&[Shown]> {
        self.take_look();
        let stale = self.looked.is_none_or(|at| kernel::time::since(at) >= LOOK_AGAIN);
        if stale && !self.look.is_busy() {
            self.looked = Some(kernel::time::now());
            let finder = Arc::clone(&self.finder);
            let (known, had) = (self.stamp, self.list.is_some());
            self.look.start(POOL, move || {
                let stamp = finder.stamp();
                // The same places as when it was made: the same list (nothing read).
                if had && stamp != 0 && stamp == known {
                    return (stamp, None);
                }
                let found = browsers::ordered(finder.installed());
                let pictured = found.into_iter().map(|b| {
                    let picture = finder.picture(&b);
                    (b, picture)
                });
                (stamp, Some(pictured.collect()))
            });
        }
        self.list.as_deref()
    }

    /// `page` opened in the browser known by `id` (`None`, or one not found: the default), on a
    /// worker.
    pub fn open(&mut self, page: PathBuf, id: Option<String>) {
        // A look ended but not read yet: its list, not another look.
        self.take_look();
        let known = self
            .list
            .as_ref()
            .map(|list| list.iter().map(|shown| shown.browser.clone()).collect::<Vec<_>>());
        let (finder, launcher) = (Arc::clone(&self.finder), Arc::clone(&self.launcher));
        kernel::work::run(POOL, move || {
            let list = known.unwrap_or_else(|| browsers::ordered(finder.installed()));
            let chosen = match id {
                Some(id) => list.into_iter().find(|b| b.id == id),
                None => None,
            };
            let opened = match &chosen {
                Some(browser) => launcher.open(browser, &page),
                None => launcher.open_default(&page),
            };
            if let Err(e) = opened {
                tracing::warn!(error = %e, "the page didn't open in the browser");
            }
        });
    }
}

impl Known {
    /// The browsers found, each with its icon: its own one among the app's, else our mark.
    fn show(&mut self, found: Vec<(Browser, Option<Picture>)>) {
        let mut pictures = Vec::new();
        let mut names = PICTURED.iter().copied();
        let list = found
            .into_iter()
            .map(|(browser, picture)| {
                let own = picture
                    .and_then(|p| icons::Picture::new(p.side, p.rgba))
                    .and_then(|picture| Some((names.next()?, picture)));
                let mark = browsers::icons::icon_for(&browser.id, &browser.name);
                let icon = own.as_ref().map(|(name, _)| *name).or(mark);
                pictures.extend(own);
                Shown { browser, icon }
            })
            .collect();
        self.pictures.replace(pictures);
        self.list = Some(list);
    }

    /// The look's result, once it ended: the list and the stamp it was made for.
    fn take_look(&mut self) {
        if let Some((stamp, list)) = self.look.take() {
            self.stamp = stamp;
            if let Some(list) = list {
                self.show(list);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/known.rs"]
mod tests;
