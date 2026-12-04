//! The panel's search for files and folders as a model (the component rule), on a thread of
//! its own: matching a large project's paths (or walking it, before it's indexed) never
//! holds up typing. A newer text overtakes the one waiting (it's never searched, its answer
//! let go); one that falls answers nothing found.

use std::sync::Arc;

use kernel::work::Work;
use reactive::{Effects, Model, Seen, Store, Tracked, Write};
use workbench_model::ProjectQueries;
use workspace::{PathQuery, PathResults};

/// Its pool's name (the Task Manager puts it on the module's row): one thread.
pub(crate) const THREAD: &str = "tree-search";

/// The threads its pool may have: one search at a time.
pub(crate) const THREADS: usize = 1;

/// A search asked: through which queries, for what, with up to how many folders and files.
pub struct Asked {
    pub queries: Arc<dyn ProjectQueries>,
    pub text: String,
    pub most: (usize, usize),
}

/// The model's state.
#[derive(Default)]
pub struct PathFinding {
    asked: Option<Asked>,
    /// The results found last.
    pub found: Tracked<Option<PathResults>>,
    /// Searches counted (the newest one's answer is kept).
    searches: Tracked<u64>,
}

/// What changes it.
pub enum FindMessage {
    Search(Asked),
    /// Nothing to search: the one going on is let go.
    Cancel,
    Found(u64, PathResults),
}

impl Model for PathFinding {
    type Message = FindMessage;
    const NAME: &'static str = "tree-search";

    fn apply(&mut self, message: FindMessage, write: &mut Write) {
        match message {
            FindMessage::Search(asked) => {
                self.asked = Some(asked);
                self.searches.update(write, |n| *n += 1);
            }
            FindMessage::Cancel => {
                self.asked = None;
                self.searches.update(write, |n| *n += 1);
            }
            FindMessage::Found(n, results) => {
                if n == *self.searches.get() {
                    self.found.set(write, Some(results));
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, FindMessage>) {
        let Some(Asked { queries, text, most: (folders, files) }) = self.asked.take() else {
            return;
        };
        let n = *self.searches.get();
        let job = move || {
            FindMessage::Found(n, queries.paths(&PathQuery { text: &text, folders, files }))
        };
        run.start_or(
            Work::on(THREAD),
            ("search", n),
            (job, FindMessage::Found(n, PathResults::default())),
        );
    }
}

/// The panel's side of it: the model, and what it found taken once.
#[derive(Debug, Default)]
pub(crate) struct PathSearch {
    store: Store<PathFinding>,
    seen: Seen,
}

impl PathSearch {
    /// Searches what `asked` says; `wake` redraws when found. One asked for meanwhile is
    /// dropped.
    pub(crate) fn request(&mut self, asked: Asked, wake: Option<Arc<dyn Fn() + Send + Sync>>) {
        self.store.set_waker(&wake);
        self.store.send(FindMessage::Search(asked));
        self.store.drain();
    }

    /// Nothing to search: the one going on is dropped.
    pub(crate) fn cancel(&mut self) {
        self.store.send(FindMessage::Cancel);
        self.store.drain();
    }

    /// The results found since the last call, if any.
    pub(crate) fn take(&mut self) -> Option<PathResults> {
        self.store.drain();
        if !self.seen.changed(self.store.model().found.stamp()) {
            return None;
        }
        self.store.model().found.get().clone()
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/path_search.rs"]
mod tests;
