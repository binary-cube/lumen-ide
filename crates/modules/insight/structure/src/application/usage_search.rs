//! Where the declaration at the cursor is used, as a model (the component rule): the
//! declaration searched for and what was found. The search is its effect, on the module's
//! pool: a newer declaration makes the one going stop (it looks at a flag as it goes) and its
//! answer is let go; one that fell finds nothing, never a search for ever.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use code_intelligence::usages::UsageQuery;
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use ui_components::Usage;

/// The pool the searches run on (the panels of every window share it).
pub const POOL: &str = "usages";

/// Its threads: a search for each of two windows at once, no more.
pub const THREADS: usize = 2;

/// The search itself: the usages found, asking `stopped` as it goes.
pub type Job = Box<dyn FnOnce(&dyn Fn() -> bool) -> Vec<Usage> + Send>;

/// The model's state.
#[derive(Default)]
pub struct UsageSearch {
    /// The declaration searched for.
    pub query: Option<UsageQuery>,
    /// What was found for it (`None`: searching, or nothing to search).
    pub result: Tracked<Option<Vec<Usage>>>,
    asked: Option<Job>,
    searches: Arc<AtomicU64>,
}

impl std::fmt::Debug for UsageSearch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UsageSearch").field("query", &self.query).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum UsageMessage {
    /// Another declaration: searched by `job` (`None`: nothing to search), or found already
    /// (a language with no rules for it: nothing).
    Search(Option<UsageQuery>, Option<Job>),
    Found(u64, Vec<Usage>),
}

impl std::fmt::Debug for UsageMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Search(..) => "Search",
            Self::Found(..) => "Found",
        })
    }
}

impl Model for UsageSearch {
    type Message = UsageMessage;
    const NAME: &'static str = "usage-search";

    fn apply(&mut self, message: UsageMessage, write: &mut Write) {
        match message {
            UsageMessage::Search(query, job) => {
                // The one going stops.
                self.searches.fetch_add(1, Ordering::SeqCst);
                let nothing = query.is_some() && job.is_none();
                self.query = query;
                self.asked = job;
                self.result.set(write, nothing.then(Vec::new));
            }
            UsageMessage::Found(search, usages) => {
                if search == self.searches.load(Ordering::SeqCst) {
                    self.result.set(write, Some(usages));
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, UsageMessage>) {
        let Some(job) = self.asked.take() else { return };
        let searches = Arc::clone(&self.searches);
        let mine = searches.load(Ordering::SeqCst);
        let search = move || {
            let stopped = || searches.load(Ordering::SeqCst) != mine;
            let usages = if stopped() { Vec::new() } else { job(&stopped) };
            UsageMessage::Found(mine, usages)
        };
        let gave = UsageMessage::Found(mine, Vec::new());
        run.start_or(Work::on(POOL), ("search", mine), (search, gave));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/usage_search.rs"]
mod tests;
