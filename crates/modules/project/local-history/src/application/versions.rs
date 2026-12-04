//! A project's versions as its views see them (plan 104s): the files some view shows, each
//! one's list of versions and the file's hash now, read on a worker. One store per project,
//! shared by its service and its views: a view watching a file sends [`VersionsMessage::Watch`]
//! (and `Unwatch` when it goes); the service, once it kept a version of a file, sends `Kept`
//! from its worker — the views showing that file read its list again, nobody asks. A file no
//! view shows is let go (nothing kept for it).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use history::{HistoryStore, Revision, WorkingFiles, text_hash};
use kernel::work::{Priority, Work};
use reactive::{Effects, Model, Tracked, Write};

/// The pool the lists are read on (the module's).
const POOL: &str = "local-history";

/// A file's list as read: its versions, newest first, and the file's hash now (the version
/// matching it is marked).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listed {
    pub revisions: Vec<Revision>,
    pub current: Option<u64>,
}

/// A file some view shows.
#[derive(Debug)]
pub struct Watched {
    /// The file on disk (its hash read with the list).
    file: PathBuf,
    /// The views showing it.
    watchers: usize,
    /// How many times its list was asked (shown, a version kept, reloaded), and the ask the
    /// list shown was read for: below, it's read again.
    wanted: u64,
    read: u64,
    /// The list, as last read.
    pub listed: Tracked<Listed>,
}

impl Watched {
    /// Its list is being read (asked since the last one came).
    pub fn reading(&self) -> bool {
        self.read < self.wanted
    }
}

/// A project's watched files.
#[derive(Debug)]
pub struct Versions {
    /// Where versions are kept, and the working files (the domain's ports).
    store: Arc<dyn HistoryStore>,
    working: Arc<dyn WorkingFiles>,
    files: HashMap<String, Watched>,
    /// Every ask so far (a file shown, a version kept, a reload): the reads' version, growing
    /// with each (the store starts a read only for a newer one).
    asks: u64,
}

/// What reaches a project's versions.
#[derive(Debug)]
pub enum VersionsMessage {
    /// A view shows `path` (relative to the project, the store's key), `file` on disk.
    Watch { path: String, file: PathBuf },
    /// A view showing `path` went.
    Unwatch { path: String },
    /// A version of `path` was kept (the service's worker).
    Kept { path: String },
    /// `path`'s list read again (the user asked).
    Reload { path: String },
    /// Lists read: each file, the ask it was read for, its list.
    Read(Vec<(String, u64, Listed)>),
}

impl Versions {
    pub fn new(store: Arc<dyn HistoryStore>, working: Arc<dyn WorkingFiles>) -> Self {
        Self { store, working, files: HashMap::new(), asks: 0 }
    }

    /// `path`'s state, while a view shows it.
    pub fn file(&self, path: &str) -> Option<&Watched> {
        self.files.get(path)
    }

    fn ask(&mut self, path: &str, write: &mut Write) {
        if let Some(watched) = self.files.get_mut(path) {
            self.asks += 1;
            watched.wanted += 1;
            // The view says it's reading.
            watched.listed.update(write, |_| {});
        }
    }
}

impl Model for Versions {
    type Message = VersionsMessage;
    const NAME: &'static str = "local-history-versions";

    fn apply(&mut self, message: VersionsMessage, write: &mut Write) {
        match message {
            VersionsMessage::Watch { path, file } => {
                let watched = self.files.entry(path).or_insert_with(|| Watched {
                    file,
                    watchers: 0,
                    wanted: 1,
                    read: 0,
                    listed: Tracked::default(),
                });
                watched.watchers += 1;
                watched.listed.update(write, |_| {});
                self.asks += 1;
            }
            VersionsMessage::Unwatch { path } => {
                let Some(watched) = self.files.get_mut(&path) else { return };
                watched.watchers = watched.watchers.saturating_sub(1);
                if watched.watchers == 0 {
                    self.files.remove(&path);
                }
            }
            VersionsMessage::Kept { path } | VersionsMessage::Reload { path } => {
                self.ask(&path, write);
            }
            VersionsMessage::Read(read) => {
                for (path, asked, listed) in read {
                    let Some(watched) = self.files.get_mut(&path) else { continue };
                    watched.read = watched.read.max(asked);
                    watched.listed.set(write, listed);
                }
            }
        }
    }

    /// The lists asked and not read yet, read together on a worker (a newer ask replaces
    /// a read that hasn't begun, and drops the result of one that has).
    fn effects(&mut self, run: &mut Effects<'_, VersionsMessage>) {
        let asked: Vec<(String, PathBuf, u64)> = self
            .files
            .iter()
            .filter(|(_, w)| w.reading())
            .map(|(path, w)| (path.clone(), w.file.clone(), w.wanted))
            .collect();
        if asked.is_empty() {
            return;
        }
        let version = self.asks;
        let (store, working) = (Arc::clone(&self.store), Arc::clone(&self.working));
        let work = Work::on(POOL).priority(Priority::Soon);
        // A read that fell: nothing read, asked again at the next look.
        let gave = VersionsMessage::Read(Vec::new());
        let job = move || {
            let read = asked
                .into_iter()
                .map(|(path, file, wanted)| {
                    let revisions = store.revisions(&path);
                    let current = working.read(&file).map(|text| text_hash(&text));
                    (path, wanted, Listed { revisions, current })
                })
                .collect();
            VersionsMessage::Read(read)
        };
        run.start_or(work, ("read", version), (job, gave));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/versions.rs"]
mod tests;
