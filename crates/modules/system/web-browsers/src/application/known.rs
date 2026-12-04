//! The browsers known: looked for on a worker at the first need (the finder's port), the
//! result taken at the next read; looked for again at most once in [`LOOK_AGAIN`] while
//! something reads them, and then read again only when the finder's stamp changed (an
//! application installed, the default changed). A page is opened on a worker too, the list
//! made there first if it isn't known yet.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use browsers::{Browser, BrowserFinder, BrowserLauncher};
use kernel::work::Pending;

use crate::POOL;

/// How long a list is trusted before the system is asked whether it changed (a browser is
/// installed rarely; asking costs a worker a moment, and only while a menu or a module asks).
pub const LOOK_AGAIN: Duration = Duration::from_secs(5 * 60);

/// What a look found: the stamp it was made for, and the list (`None`: the same as before).
type Looked = (u64, Option<Vec<Browser>>);

/// The browsers known, and the look under way.
pub struct Known {
    finder: Arc<dyn BrowserFinder>,
    launcher: Arc<dyn BrowserLauncher>,
    list: Option<Vec<Browser>>,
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
    pub fn new(finder: Arc<dyn BrowserFinder>, launcher: Arc<dyn BrowserLauncher>) -> Self {
        Self { finder, launcher, list: None, stamp: 0, looked: None, look: Pending::default() }
    }

    /// The browsers, the default first (`None`: being looked for); a look started when none
    /// was made yet, or the last is older than [`LOOK_AGAIN`].
    pub fn listed(&mut self) -> Option<&[Browser]> {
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
                (stamp, Some(browsers::ordered(finder.installed())))
            });
        }
        self.list.as_deref()
    }

    /// `page` opened in the browser known by `id` (`None`, or one not found: the default), on a
    /// worker.
    pub fn open(&mut self, page: PathBuf, id: Option<String>) {
        // A look ended but not read yet: its list, not another look.
        self.take_look();
        let known = self.list.clone();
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
    /// The look's result, once it ended: the list and the stamp it was made for.
    fn take_look(&mut self) {
        if let Some((stamp, list)) = self.look.take() {
            self.stamp = stamp;
            if let Some(list) = list {
                self.list = Some(list);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/known.rs"]
mod tests;
