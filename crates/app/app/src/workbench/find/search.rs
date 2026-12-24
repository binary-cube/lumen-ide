//! A large document's find: the whole search for a new query (typed in the bar, an option
//! changed) runs on a worker, its answer taken at the next wake; the bar's typing never
//! waits for it. Small documents and edits (only their lines searched again) stay here.

use document::WholeSearch;

use super::super::*;

/// Documents at least this large (bytes) have their whole searches on a worker.
const ON_WORKER: usize = 1 << 20;

/// The worker searching them.
const FIND_THREAD: &str = "find";

/// A whole search's answer for a document: the query's generation, the document's version,
/// the matches.
pub(in crate::workbench) type Found = (DocumentId, u64, u64, Vec<std::ops::Range<usize>>);

/// Where a tab's whole search is sent (the workbench's channel and waker).
pub(in crate::workbench) struct FindSink {
    /// The way back to the window (none without a window to wake: done at once).
    back: Option<kernel::work::ReturnTo<Found>>,
}

impl FindSink {
    /// The search `tab`'s find needs now, if any: on the worker (without a waker — tests,
    /// snapshots — here, at once).
    pub(in crate::workbench) fn start(&self, tab: &mut Tab) {
        let Some(search) = tab.find.whole_search(&tab.doc, ON_WORKER) else { return };
        let id = tab.doc.id();
        let Some(back) = self.back.clone() else {
            let WholeSearch { generation, version, .. } = search;
            tab.find.found(generation, version, search.run());
            return;
        };
        kernel::work::run(FIND_THREAD, move || {
            let matches = search.run();
            back.send((id, search.generation, search.version, matches));
        });
    }
}

impl Workbench {
    pub(in crate::workbench) fn find_sink(&self) -> FindSink {
        FindSink {
            back: self.from_app.waker.as_ref().map(|w| self.inboxes.found.to(Arc::clone(&w.0))),
        }
    }

    /// The active tab's whole search, when it needs one (before its matches are drawn).
    pub(in crate::workbench) fn start_find_search(&mut self) {
        let sink = self.find_sink();
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.find_open
        {
            sink.start(tab);
        }
    }

    /// The whole searches answered: their tabs' matches, the match after the cursor selected
    /// (and shown) where the bar asked for it meanwhile. `true`: a redraw.
    pub fn poll_find(&mut self, text: &mut TextSystem) -> bool {
        let done: Vec<Found> = self.inboxes.found.drain();
        let mut changed = false;
        for (id, generation, version, matches) in done {
            let palette = &self.palette;
            for tab in all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
                if tab.doc.id() != id {
                    continue;
                }
                changed = true;
                if tab.find.found(generation, version, matches.clone()) {
                    tab.find.select_from_cursor(&mut tab.doc);
                    tab.view.reveal_cursor((&tab.doc, &tab.folds), (text, palette));
                }
            }
        }
        changed
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/workbench/find/search.rs"]
mod tests;
