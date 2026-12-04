//! "Search in Project" as a model (the component rule): what the newest search found (the
//! files' text, the files and folders by name), the place a `name:line` opens at, and every
//! occurrence being found (the lines so far, whether it's done or stopped at its limit, what it
//! matches with). Searching and finding every occurrence are its effects: a newer one wins
//! (an older result is let go), a scan going on is stopped by the next and when the model
//! goes. The lines found come in batches through its inbox.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use indexing_domain::exact::{ExactState, Files, Found, Scan};
use indexing_domain::search::{Asked, Searched, search};
use kernel::work::Work;
use reactive::{Effects, Inbox, Model, Tracked, Write};
use workbench_model::ProjectQueries;

/// The pool searches run on.
const SEARCH_POOL: &str = "project-search";
/// The pool every occurrence is found on.
const EXACT_POOL: &str = "find-in-files";

/// The model's state.
#[derive(Default)]
pub struct Search {
    inbox: Option<Inbox<SearchMessage>>,
    queries: Option<Arc<dyn ProjectQueries>>,
    /// What the newest search found.
    pub results: Tracked<Option<Searched>>,
    /// `User.php:12:5`: the place (0-based line, column) the files found open at.
    pub place: Tracked<Option<(u32, u32)>>,
    /// Every occurrence: its state, the lines found so far, what it matches with.
    pub exact: Tracked<Option<ExactState>>,
    pub found: Tracked<Vec<Found>>,
    pub matcher: Option<document::Matcher>,
    /// The requests made (a search, a scan, nothing): each one written, so its effects run.
    requests: Tracked<u64>,
    /// The searches asked (counted: a result of an older one is let go), the one to start,
    /// whether one is going.
    searches: u64,
    asked: Option<Asked>,
    searching: bool,
    /// The scans asked (counted), the one to start, the stop of the one going.
    scans: u64,
    scan: Option<Files>,
    stop: Arc<AtomicBool>,
}

impl std::fmt::Debug for Search {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Search")
            .field("searches", &self.searches)
            .field("scans", &self.scans)
            .finish_non_exhaustive()
    }
}

impl Drop for Search {
    /// Gone: a scan going on stops.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What changes it.
pub enum SearchMessage {
    /// The project searched, and how its workers reach the model.
    Open(Arc<dyn ProjectQueries>, Inbox<SearchMessage>),
    /// Searched for: the files' text, the files and folders by name.
    Search(Asked),
    Searched(u64, Searched),
    /// Every occurrence of `matcher` in `files` (the index left aside).
    Exact(document::Matcher, Files),
    Lines(u64, Vec<Found>),
    /// The scan ended: whether at its limit (`None`: stopped).
    Scanned(u64, Option<bool>),
    /// Nothing searched any more (a file name's pattern listed instead, an error said): what
    /// was found goes, what's going is let go.
    Clear,
}

impl std::fmt::Debug for SearchMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            Self::Open(..) => "Open",
            Self::Search(_) => "Search",
            Self::Searched(..) => "Searched",
            Self::Exact(..) => "Exact",
            Self::Lines(..) => "Lines",
            Self::Scanned(..) => "Scanned",
            Self::Clear => "Clear",
        };
        f.write_str(name)
    }
}

impl Search {
    /// A search or a scan going on.
    pub fn busy(&self) -> bool {
        self.searching
            || self.asked.is_some()
            || self.scan.is_some()
            || self.exact.get().is_some_and(|e| !e.done)
    }

    /// The scan going on stopped, what it found let go; a request counted.
    fn end_scan(&mut self, write: &mut Write) {
        self.requests.update(write, |n| *n += 1);
        self.stop.store(true, Ordering::Relaxed);
        self.scans += 1;
        self.scan = None;
        self.matcher = None;
        self.exact.set_if_changed(write, None);
        if !self.found.get().is_empty() {
            self.found.set(write, Vec::new());
        }
    }
}

impl Model for Search {
    type Message = SearchMessage;
    const NAME: &'static str = "project-search";

    fn apply(&mut self, message: SearchMessage, write: &mut Write) {
        match message {
            SearchMessage::Open(queries, inbox) => {
                self.queries = Some(queries);
                self.inbox = Some(inbox);
            }
            SearchMessage::Search(asked) => {
                self.end_scan(write);
                let (_, place) = workspace::split_location(&asked.query);
                self.place.set_if_changed(write, place);
                self.searches += 1;
                self.asked = Some(asked);
            }
            SearchMessage::Searched(number, searched) => {
                if number != self.searches {
                    return;
                }
                self.searching = false;
                self.results.set(write, Some(searched));
            }
            SearchMessage::Exact(matcher, files) => {
                self.end_scan(write);
                self.searches += 1;
                self.asked = None;
                self.searching = false;
                self.place.set_if_changed(write, None);
                self.results.set(write, None);
                self.matcher = Some(matcher);
                self.stop = Arc::default();
                self.scan = Some(files);
                self.exact.set(write, Some(ExactState { done: false, capped: false }));
            }
            SearchMessage::Lines(number, lines) => {
                if number == self.scans {
                    self.found.update(write, |found| found.extend(lines));
                }
            }
            SearchMessage::Scanned(number, capped) => {
                if number == self.scans {
                    let capped = capped.unwrap_or(false);
                    self.exact.set(write, Some(ExactState { done: true, capped }));
                }
            }
            SearchMessage::Clear => {
                self.end_scan(write);
                self.searches += 1;
                self.asked = None;
                self.searching = false;
                self.place.set_if_changed(write, None);
                self.results.set(write, None);
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, SearchMessage>) {
        let Some(queries) = self.queries.clone() else { return };
        if let Some(asked) = self.asked.take() {
            self.searching = true;
            let (number, queries) = (self.searches, Arc::clone(&queries));
            let job = move || SearchMessage::Searched(number, search(queries.as_ref(), &asked));
            // A search that fell: nothing found, the wait over.
            let gave = SearchMessage::Searched(number, Searched::default());
            run.start_or(Work::on(SEARCH_POOL), ("search", number), (job, gave));
        }
        if let (Some(files), Some(matcher), Some(inbox)) =
            (self.scan.take(), self.matcher.clone(), self.inbox.clone())
        {
            let number = self.scans;
            let scan = Scan { queries, matcher, files, stop: Arc::clone(&self.stop) };
            let job = move || {
                let capped = scan.run(|lines| inbox.send(SearchMessage::Lines(number, lines)));
                SearchMessage::Scanned(number, capped)
            };
            // A scan that fell: ended with what it found.
            let gave = SearchMessage::Scanned(number, None);
            run.start_or(Work::on(EXACT_POOL), ("scan", number), (job, gave));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/search.rs"]
mod tests;
