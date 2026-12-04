//! What the database window hears and reads (the component rule): the project's changes and
//! its sessions' news (told through the model's inbox from whoever publishes them, merged
//! until the window takes them, never under a lock the window reads), the sources whose
//! session last failed, and the reads the tree needs, each through its source's worker.
//!
//! The workers are actors: the model sends them requests through their clients (channels,
//! never I/O of its own) and takes their replies when the window is woken (`Take`). What
//! came — changes, replies, a source whose worker can't be had — goes out to the window
//! (`take_came`), which puts it in its tree (the tree is the window's pure model).

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use database::{DataSourceId, DbError};
use reactive::{Effects, Model, Tracked, Write};

use crate::sessions::Sessions;
use crate::tree::Need;
use crate::worker::{Client, Request, Response, Ticket};

/// What the project said changed (merged until the window takes it).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Change {
    Sources,
    Structure(DataSourceId),
}

/// A read the tree asked, answered.
pub type Read = (Need, Result<Response, DbError>);

/// What came for the window since it last looked.
#[derive(Debug, Default)]
pub struct Taken {
    /// What changed, each once, in the order first heard.
    pub changed: Vec<Change>,
    /// The reads answered, in the order they came.
    pub reads: Vec<Read>,
}

/// A source's reads: its worker's client, what each ticket was.
struct Loader {
    client: Client,
    tickets: HashMap<Ticket, Need>,
}

/// The model's state.
#[derive(Default)]
pub struct ExplorerFeed {
    sessions: Option<Arc<Sessions>>,
    /// What wakes the window (a worker's reply).
    wake: Option<kernel::Wake>,
    loaders: HashMap<DataSourceId, Loader>,
    /// The sources whose session last failed to open (said by `ConnectionChanged`).
    pub failed: Tracked<HashSet<DataSourceId>>,
    /// What was heard since the window last took it, each once (merged until then).
    heard: Cell<Vec<Change>>,
    came: Cell<Vec<Read>>,
    /// The sources whose worker couldn't be had as they were asked (said in the tree at
    /// once).
    unreachable: Cell<Vec<(DataSourceId, DbError)>>,
}

impl std::fmt::Debug for ExplorerFeed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExplorerFeed").field("reading", &self.loaders.len()).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum FeedMessage {
    /// Another project's sessions (or none), the window's waker: what was read goes.
    Project(Option<Arc<Sessions>>, kernel::Wake),
    /// The project said something changed.
    Heard(Change),
    /// A session opened, closed or failed (`failed`, `open`).
    Connection { source: DataSourceId, failed: bool, open: bool },
    /// Reads the tree needs, each through its source's worker (made if needed).
    Ask(Vec<Need>),
    /// Only these sources' readers are kept (the others are gone from the tree).
    Keep(Vec<DataSourceId>),
    /// Source `id`'s reads going are cancelled (it's read again).
    Forget(DataSourceId),
    /// Source `id`'s reader let go (removed from its list).
    Release(DataSourceId),
    /// Every reader let go (the window hidden, the caches purged): asked again when shown.
    ReleaseAll,
    /// The workers' replies taken.
    Take,
}

impl ExplorerFeed {
    /// What came since the window last looked, taken.
    pub fn take_came(&self) -> Taken {
        Taken { changed: self.heard.take(), reads: self.came.take() }
    }

    /// The sources whose worker couldn't be had since last asked, taken.
    pub fn take_unreachable(&self) -> Vec<(DataSourceId, DbError)> {
        self.unreachable.take()
    }

    /// The sources being read (their readers kept).
    pub fn reading(&self) -> Vec<DataSourceId> {
        self.loaders.keys().copied().collect()
    }

    /// Nothing is being read (the window hidden long enough: its readers gone).
    pub fn reading_none(&self) -> bool {
        self.loaders.is_empty()
    }

    fn out(&self, read: Read) {
        let mut all = self.came.take();
        all.push(read);
        self.came.set(all);
    }

    /// Source `id`'s reader, made if needed (`None`, said to the window: it can't be had).
    fn loader(&mut self, id: DataSourceId) -> Option<&mut Loader> {
        if !self.loaders.contains_key(&id) {
            let sessions = self.sessions.clone()?;
            let worker =
                match sessions.get(id).map(Ok).unwrap_or_else(|| sessions.source_worker(id)) {
                    Ok(worker) => worker,
                    Err(e) => {
                        let mut all = self.unreachable.take();
                        all.push((id, e));
                        self.unreachable.set(all);
                        return None;
                    }
                };
            let wake = self.wake.clone().unwrap_or_else(|| Arc::new(|| {}));
            self.loaders
                .insert(id, Loader { client: worker.client(wake), tickets: HashMap::new() });
        }
        self.loaders.get_mut(&id)
    }

    fn ask(&mut self, needs: Vec<Need>) {
        for need in needs {
            let id = match &need {
                Need::Databases(id) | Need::Tables(id) | Need::Structure(id, _) => *id,
            };
            let Some(loader) = self.loader(id) else { continue };
            let request = match &need {
                Need::Databases(_) => Request::Databases,
                Need::Tables(_) => Request::Tables(Vec::new()),
                Need::Structure(_, table) => Request::Structure(table.clone()),
            };
            let ticket = loader.client.send(request);
            loader.tickets.insert(ticket, need);
        }
    }

    fn take(&mut self) {
        let mut done = Vec::new();
        for loader in self.loaders.values_mut() {
            for reply in loader.client.poll() {
                if let Some(need) = loader.tickets.remove(&reply.ticket) {
                    done.push((need, reply.result));
                }
            }
        }
        for came in done {
            self.out(came);
        }
    }
}

impl Model for ExplorerFeed {
    type Message = FeedMessage;
    const NAME: &'static str = "database-explorer-feed";

    fn apply(&mut self, message: FeedMessage, write: &mut Write) {
        match message {
            FeedMessage::Project(sessions, wake) => {
                self.sessions = sessions;
                self.wake = Some(wake);
                self.loaders.clear();
                self.heard.take();
                self.came.take();
                self.unreachable.take();
            }
            FeedMessage::Heard(change) => {
                let mut heard = self.heard.take();
                if !heard.contains(&change) {
                    heard.push(change);
                }
                self.heard.set(heard);
            }
            FeedMessage::Connection { source, failed, open } => {
                if failed {
                    self.failed.update(write, |all| {
                        all.insert(source);
                    });
                } else if open && self.failed.get().contains(&source) {
                    self.failed.update(write, |all| {
                        all.remove(&source);
                    });
                }
            }
            FeedMessage::Ask(needs) => self.ask(needs),
            FeedMessage::Keep(ids) => self.loaders.retain(|id, _| ids.contains(id)),
            FeedMessage::Forget(id) => {
                if let Some(loader) = self.loaders.get_mut(&id) {
                    for ticket in loader.tickets.keys() {
                        loader.client.cancel(*ticket);
                    }
                    loader.tickets.clear();
                }
            }
            FeedMessage::Release(id) => {
                self.loaders.remove(&id);
            }
            FeedMessage::ReleaseAll => self.loaders.clear(),
            FeedMessage::Take => self.take(),
        }
    }

    fn effects(&mut self, _run: &mut Effects<'_, FeedMessage>) {}
}

#[cfg(test)]
#[path = "../../tests/unit/application/explorer_feed.rs"]
mod tests;
