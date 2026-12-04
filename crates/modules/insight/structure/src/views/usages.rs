//! Where the declaration at the cursor is used, for the panel: the project's files of the
//! languages it can be used in searched by its language's rules (the project's queries say
//! which), on a thread of the panel's own; a new declaration cancels the search going on, the
//! same one (moved by typing above it) isn't searched again. Its state is a model
//! ([`UsageSearch`]).

use std::path::Path;
use std::sync::Arc;

use code_intelligence::usages::{UsageQuery, find_usages};
use reactive::Store;
use ui_components::Usage;
use workbench_model::ProjectQueries;

use crate::application::usage_search::{Job, UsageMessage, UsageSearch};

/// The files it read (the Task Manager's disk column, on the module's row).
pub(crate) static DISK: workbench_model::DiskIo = workbench_model::DiskIo::new();

/// The usages as the panel asks for them: its model ([`UsageSearch`]).
#[derive(Debug, Default)]
pub(crate) struct Usages {
    store: Store<UsageSearch>,
}

pub(crate) use crate::application::usage_search::{POOL, THREADS};

impl Usages {
    /// The result for the current declaration (`None`: searching, or nothing to search).
    pub(crate) fn result(&self) -> Option<&[Usage]> {
        self.store.model().result.get().as_deref()
    }

    /// Searches `query` (if it's another declaration than the current one) through
    /// `queries`; `wake` redraws when it's found.
    pub(crate) fn request(
        &mut self,
        queries: &Arc<dyn ProjectQueries>,
        query: Option<UsageQuery>,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ) {
        let same = match (&query, &self.store.model().query) {
            (Some(a), Some(b)) => a.same_symbol(b),
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        self.store.set_waker(&wake);
        let job = query.clone().and_then(|query| search(queries, query));
        self.store.send(UsageMessage::Search(query, job));
        self.store.drain();
    }

    /// Takes the finished result. `true` if it came.
    pub(crate) fn poll(&mut self) -> bool {
        self.store.drain().changed
    }
}

/// `query`'s search through `queries`: the files of the languages it can be used in, read
/// by its language's rules (`None`: no rules for it).
fn search(queries: &Arc<dyn ProjectQueries>, query: UsageQuery) -> Option<Job> {
    let (extensions, rules) = queries.usage_search(&query.language, query.kind)?;
    let queries = Arc::clone(queries);
    Some(Box::new(move |stopped: &dyn Fn() -> bool| {
        let filter = workspace::FileFilter::code(extensions);
        let files: Vec<String> =
            queries.file_list().iter().filter(|f| filter.accepts(f)).cloned().collect();
        let read = |path: &Path| {
            let text = queries.read_source(path)?;
            DISK.read(text.len() as u64);
            Some(text)
        };
        find_usages((&files, &query, &rules), (&read, &stopped))
            .into_iter()
            .map(|u| Usage { path: u.path, line: u.line })
            .collect()
    }))
}
