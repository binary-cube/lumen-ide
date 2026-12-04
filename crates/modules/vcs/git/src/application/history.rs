//! A log's history as a model (plan 104v): its commits read a page at a time on the module's
//! pool, the graph carried on from one page to the next. The next page is asked for when the
//! list nears its end, or while a commit asked for isn't read yet. What it reads (the
//! repository, a file, the filter) changes as a whole: a page read for what came before is
//! let go, never put under the new rows.

use std::sync::Arc;

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use version_control::application::{LogRow, file_log_page, log_page};
use version_control::{GraphBuilder, LogFilter, Repository};

/// Commits read per page.
pub const PAGE: usize = 300;

/// The pool the pages are read on.
const POOL: &str = "git-log";

/// What a history reads.
#[derive(Clone)]
pub struct Source {
    pub repo: Arc<dyn Repository>,
    /// One file's history (relative, with `/`) instead of every branch's.
    pub path: Option<String>,
    /// What every branch's history shows (a file's ignores it).
    pub filter: LogFilter,
}

impl std::fmt::Debug for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Source").field("path", &self.path).finish_non_exhaustive()
    }
}

/// A page read: the graph carried on, the rows.
#[derive(Debug)]
pub struct Page {
    graph: GraphBuilder,
    rows: Vec<LogRow>,
}

/// The commits read so far, and what's asked of the next page.
#[derive(Debug, Default)]
pub struct History {
    source: Option<Source>,
    /// The commits read, newest first.
    pub rows: Tracked<Vec<LogRow>>,
    /// Every commit was read.
    pub complete: Tracked<bool>,
    /// The graph so far (`None` while a page is being read: it's with the reader).
    graph: Option<GraphBuilder>,
    /// The pages asked for: one more than were read asks for the next.
    asked: Tracked<u64>,
    read: u64,
    /// What it reads now, counted: a page for an earlier source is let go.
    epoch: u64,
}

/// What changes a history.
#[derive(Debug)]
pub enum HistoryMessage {
    /// Read `source` from its first page (`None`: nothing, everything let go).
    Reset(Option<Source>),
    /// The next page, if some are left (none asked twice while one is read).
    More,
    /// A page read for the source counted `epoch`.
    Read { epoch: u64, page: Page },
}

impl History {
    /// A page is wanted that hasn't come yet (being read, or about to be).
    pub fn reading(&self) -> bool {
        self.source.is_some() && !*self.complete.get() && *self.asked.get() > self.read
    }
}

impl Model for History {
    type Message = HistoryMessage;
    const NAME: &'static str = "git-log";

    fn apply(&mut self, message: HistoryMessage, write: &mut Write) {
        match message {
            HistoryMessage::Reset(source) => {
                self.epoch += 1;
                self.read = 0;
                self.graph = Some(GraphBuilder::default());
                let asked = u64::from(source.is_some());
                self.source = source;
                self.rows.set(write, Vec::new());
                self.complete.set(write, false);
                self.asked.set(write, asked);
            }
            HistoryMessage::More => {
                if self.source.is_some() && !*self.complete.get() && *self.asked.get() == self.read
                {
                    self.asked.update(write, |asked| *asked += 1);
                }
            }
            HistoryMessage::Read { epoch, page: Page { graph, rows } } => {
                if epoch != self.epoch {
                    return;
                }
                self.read += 1;
                self.graph = Some(graph);
                self.complete.set_if_changed(write, rows.len() < PAGE);
                self.rows.update(write, |all| all.extend(rows));
            }
        }
    }

    /// A page asked for and none being read: the graph goes with the reader.
    fn effects(&mut self, run: &mut Effects<'_, HistoryMessage>) {
        if !self.reading() {
            return;
        }
        let (Some(source), Some(mut graph)) = (self.source.clone(), self.graph.take()) else {
            return;
        };
        let (epoch, skip) = (self.epoch, self.rows.get().len());
        let version = (epoch << 32) | *self.asked.get();
        // A page that fell: none more (the list ends where it is).
        let gave =
            HistoryMessage::Read { epoch, page: Page { graph: graph.clone(), rows: Vec::new() } };
        let job = move || {
            let rows = match &source.path {
                Some(path) => file_log_page((source.repo.as_ref(), path), &mut graph, (skip, PAGE)),
                None => log_page((source.repo.as_ref(), &source.filter), &mut graph, (skip, PAGE)),
            };
            HistoryMessage::Read { epoch, page: Page { graph, rows } }
        };
        run.start_or(Work::on(POOL), ("page", version), (job, gave));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/history.rs"]
mod tests;
