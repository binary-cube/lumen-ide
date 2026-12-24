//! A data view's source and its tables (the component rule): the source opened (its
//! sessions, its worker and the view's client of it), its tables as listed (sorted: tables,
//! then views, by name), their counts, whether they're being listed, why it couldn't be
//! opened or listed; the file's stamp as our own last write left it, its size.
//!
//! The worker is an actor: the model asks it through its client (a channel) and takes its
//! replies when the view is woken (`Take`). What the disk and the bus say (the file written
//! by another program, the source's structure changed) comes through the model's inbox.
//! Reading the file's stamp and size is its effect, on `db-files` (never on the UI thread):
//! a change our own write made isn't read again. The view keeps the table shown, its grid
//! and its drawing.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use database::{DbError, TableInfo, TableKind, TableRef};
use kernel::Subscription;
use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};

use crate::application::list_counts::{self, ListCounts};
use crate::sessions::{FileLease, Sessions};
use crate::worker::{Client, Request, Response, SessionWorker, Ticket};

/// The pool the file's stamp and size are read on.
pub const POOL: &str = "db-files";

/// A file's size and modification time, as last seen.
pub type Stamp = Option<(u64, SystemTime)>;

/// A source opened: what the view runs on.
pub struct Opened {
    /// The project's sessions, or the view's own (a file outside any project).
    pub sessions: Arc<Sessions>,
    pub worker: SessionWorker,
    client: Client,
    /// A file's: its source closes with the last view of it.
    _lease: Option<FileLease>,
    /// What the disk and the bus say, told to the model's inbox.
    _watches: Vec<Subscription>,
}

/// How a source was opened, for the model (`Open`).
pub struct OpenedAsk {
    pub sessions: Arc<Sessions>,
    pub worker: SessionWorker,
    /// The view's client of the worker (its replies wake the view).
    pub client: Client,
    pub lease: Option<FileLease>,
    /// The disk's and the bus's watches (they tell the model's inbox).
    pub watches: Vec<Subscription>,
    /// The file the view shows by itself (its stamp followed), if it's one.
    pub file: Option<PathBuf>,
    /// The file whose size says every table may be counted exactly (`None`: never cheap).
    pub cheap: Option<PathBuf>,
}

/// The tables listed (again): the table asked to be shown next (created, renamed), and the
/// list before (the one shown stays shown, found in it).
pub struct Listed {
    pub reselect: Option<TableRef>,
    pub before: Vec<TableInfo>,
}

/// The model's state.
#[derive(Default)]
pub struct TableData {
    opened: Option<Opened>,
    tables_ticket: Option<Ticket>,
    pub tables: Tracked<Vec<TableInfo>>,
    pub counts: Tracked<ListCounts>,
    pub loading: Tracked<bool>,
    /// Why it couldn't be opened or listed.
    pub error: Tracked<Option<String>>,
    /// The tables came (taken once by the view, which shows one).
    pub listed: Tracked<Option<Handoff<Listed>>>,
    /// The structure changed (the view makes its grid again): counted.
    pub restructured: Tracked<u64>,
    /// Its file's size as last seen (when its tables came, after our own writes).
    pub file_bytes: Tracked<Option<u64>>,
    reselect: Option<TableRef>,
    file: Option<PathBuf>,
    cheap: Option<PathBuf>,
    own: Stamp,
    /// Our own write's stamp asked and not come yet; a disk's stamp come meanwhile, waiting
    /// for it (compared once it's here: never read again for our own write).
    own_pending: bool,
    disk_waiting: Option<Stamp>,
    /// The stamps to read: the disk's change (to compare with ours), our own write, the
    /// sizes once listed; how many of each were asked.
    stamp_disk: bool,
    stamp_own: bool,
    size_listed: bool,
    /// The reads asked of each kind: a late answer of one before is let go.
    disk_reads: u64,
    own_reads: u64,
    size_reads: u64,
    /// Work asked (the effects run).
    asks: Tracked<u64>,
}

impl std::fmt::Debug for TableData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TableData")
            .field("tables", &self.tables.get().len())
            .finish_non_exhaustive()
    }
}

/// What changes it.
pub enum TableMessage {
    /// The source opened: its tables listed.
    Open(Box<OpenedAsk>),
    /// It couldn't be opened.
    Failed(String),
    /// Another source shown: what was opened and listed goes.
    Close,
    /// The tables listed again (their counts asked again).
    Reload,
    /// The worker's replies taken.
    Take,
    /// The disk says the file changed (another program, or our write).
    DiskChanged,
    DiskStamped(u64, Stamp),
    /// The source's structure changed: listed again, the view's grid made again.
    Restructured,
    /// Our own write: the file as it left it noted.
    NoteOwn,
    OwnStamped(u64, Stamp),
    /// The sizes read once listed: the file's, and whether every table may be counted.
    Sized(u64, Option<u64>, bool),
    /// Shown next once listed again (a table created or renamed).
    Reselect(TableRef),
    /// Table `i` counted exactly (unless huge), its estimate until then.
    Want(usize),
    /// Table `i`'s exact rows, as its grid counted them.
    Exact(usize, u64),
    /// The file moved: followed there (its new watch).
    Moved(PathBuf, Subscription),
}

impl TableData {
    /// A view's, before its source is opened: its tables to come.
    pub fn loading() -> Self {
        Self { loading: Tracked::new(true), ..Self::default() }
    }

    /// What it runs on, once opened.
    pub fn opened(&self) -> Option<&Opened> {
        self.opened.as_ref()
    }

    /// Our own last write's stamp is known (read in the background; tests).
    #[cfg(test)]
    pub fn own_known(&self) -> bool {
        self.own.is_some()
    }

    /// A table asked to be shown is still to be listed (a created or renamed one).
    pub fn awaits_reselect(&self) -> bool {
        self.reselect.is_some()
    }

    fn reload(&mut self, write: &mut Write) {
        let client = self.opened.as_ref().map(|o| &o.client);
        self.counts.update(write, |c| c.cancel(client));
        if let Some(open) = &self.opened {
            self.tables_ticket = Some(open.client.send(Request::Tables(Vec::new())));
            self.loading.set_if_changed(write, true);
        }
    }

    fn take(&mut self, write: &mut Write) {
        let Some(open) = &self.opened else { return };
        let mut listed = None;
        let tables = self.tables.get().clone();
        for reply in open.client.poll() {
            if Some(reply.ticket) == self.tables_ticket {
                self.tables_ticket = None;
                listed = Some(reply.result);
            } else {
                let client = Some(&open.client);
                // A count of ours: its estimate replaced, the next ones asked.
                if self.counts.get().is_ours(&reply) {
                    self.counts.update(write, |c| {
                        c.take(&reply, client, &tables);
                    });
                }
            }
        }
        match listed {
            Some(Ok(Response::Tables(tables))) => self.list(tables, write),
            Some(Ok(_)) | None => {}
            Some(Err(DbError::Cancelled)) => self.loading.set_if_changed(write, false),
            Some(Err(e)) => {
                self.loading.set_if_changed(write, false);
                self.error.set(write, Some(crate::grid_source::message(&e)));
            }
        }
    }

    /// The tables listed (tables first, then views, each by name); their estimates shown,
    /// every one counted when that's cheap (once its file's size is read).
    fn list(&mut self, mut tables: Vec<TableInfo>, write: &mut Write) {
        self.loading.set_if_changed(write, false);
        // Each name lowercased once (thousands of tables).
        tables.sort_by_cached_key(|t| (t.kind == TableKind::View, t.table.name.to_lowercase()));
        let mut before = Vec::new();
        self.tables.update(write, |shown| before = std::mem::replace(shown, tables));
        let tables = self.tables.get().clone();
        let client = self.opened.as_ref().map(|o| &o.client);
        self.counts.update(write, |c| c.reset(client, &tables, false));
        let reselect = self.reselect.take();
        self.listed.set(write, Some(Handoff::new(Listed { reselect, before })));
        self.size_listed = true;
        self.size_reads += 1;
        self.asks.update(write, |n| *n += 1);
    }
}

impl TableData {
    /// The source opened: kept with what it holds, its tables read.
    fn open_with(&mut self, asked: OpenedAsk, write: &mut Write) {
        let OpenedAsk { sessions, worker, client, lease, watches, file, cheap } = asked;
        self.file = file;
        self.cheap = cheap;
        self.opened = Some(Opened { sessions, worker, client, _lease: lease, _watches: watches });
        self.error.set_if_changed(write, None);
        self.reload(write);
    }

    /// Closed: its counts let go, its tables emptied.
    fn closed(&mut self, write: &mut Write) {
        let client = self.opened.as_ref().map(|o| &o.client);
        self.counts.update(write, |c| c.cancel(client));
        self.opened = None;
        self.tables_ticket = None;
        self.tables.set(write, Vec::new());
        self.error.set_if_changed(write, None);
        self.loading.set_if_changed(write, false);
    }

    /// The disk's stamp read (the `n`th): everything read again, unless our own write left
    /// it so (waiting for our own stamp first).
    fn disk_stamped(&mut self, n: u64, now: Stamp, write: &mut Write) {
        if n != self.disk_reads {
            return;
        }
        if self.own_pending {
            self.disk_waiting = Some(now);
            return;
        }
        // Unless our own write left it so, everything is read again.
        if now.is_none() || now != self.own {
            self.reload(write);
        }
    }

    /// Our own write's stamp read (the `n`th): a disk change waiting read again unless it's
    /// ours; a file's size kept.
    fn own_stamped(&mut self, n: u64, stamp: Stamp, write: &mut Write) {
        if n != self.own_reads {
            return;
        }
        self.own_pending = false;
        self.own = stamp;
        if let Some(now) = self.disk_waiting.take()
            && (now.is_none() || now != self.own)
        {
            self.reload(write);
        }
        if self.file.is_some() {
            self.file_bytes.set_if_changed(write, stamp.map(|(len, _)| len));
        }
    }

    /// The file's size read (the `n`th): kept; cheap to count, the counts asked again.
    fn sized(&mut self, (n, bytes, cheap): (u64, Option<u64>, bool), write: &mut Write) {
        if n != self.size_reads {
            return;
        }
        if self.file.is_some() {
            self.file_bytes.set_if_changed(write, bytes);
        }
        if cheap {
            let tables = self.tables.get().clone();
            let client = self.opened.as_ref().map(|o| &o.client);
            self.counts.update(write, |c| c.reset(client, &tables, true));
        }
    }
}

impl Model for TableData {
    type Message = TableMessage;
    const NAME: &'static str = "database-table-data";

    fn apply(&mut self, message: TableMessage, write: &mut Write) {
        match message {
            TableMessage::Open(asked) => self.open_with(*asked, write),
            TableMessage::Failed(why) => self.error.set(write, Some(why)),
            TableMessage::Close => self.closed(write),
            TableMessage::Reload => self.reload(write),
            TableMessage::Take => self.take(write),
            TableMessage::DiskChanged => {
                if self.file.is_some() && !self.stamp_disk {
                    self.stamp_disk = true;
                    self.disk_reads += 1;
                    self.asks.update(write, |n| *n += 1);
                }
            }
            TableMessage::DiskStamped(n, now) => self.disk_stamped(n, now, write),
            TableMessage::Restructured => {
                self.restructured.update(write, |n| *n += 1);
                self.reload(write);
            }
            TableMessage::NoteOwn => {
                if self.file.is_some() || self.cheap.is_some() {
                    self.stamp_own = true;
                    self.own_pending = true;
                    self.own_reads += 1;
                    self.asks.update(write, |n| *n += 1);
                }
            }
            TableMessage::OwnStamped(n, stamp) => self.own_stamped(n, stamp, write),
            TableMessage::Sized(n, bytes, cheap) => self.sized((n, bytes, cheap), write),
            TableMessage::Reselect(table) => self.reselect = Some(table),
            TableMessage::Want(i) => {
                let tables = self.tables.get().clone();
                let client = self.opened.as_ref().map(|o| &o.client);
                if self.counts.get().would_ask(i, &tables) {
                    self.counts.update(write, |c| {
                        c.want(i, client, &tables);
                    });
                }
            }
            TableMessage::Exact(i, n) => {
                if self.counts.get().get(i).is_none_or(|c| !c.exact || c.rows != n) {
                    self.counts.update(write, |c| {
                        c.set_exact(i, n);
                    });
                }
            }
            TableMessage::Moved(path, watch) => {
                self.file = Some(path);
                if let Some(open) = &mut self.opened {
                    open._watches.retain(|_| false);
                    open._watches.push(watch);
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, TableMessage>) {
        if std::mem::take(&mut self.stamp_disk)
            && let Some(file) = self.file.clone()
        {
            let n = self.disk_reads;
            let job = move || TableMessage::DiskStamped(n, database_stamp(&file));
            // Fallen: read again (what's shown may be stale).
            run.start_or(Work::on(POOL), ("disk", n), (job, TableMessage::DiskStamped(n, None)));
        }
        if std::mem::take(&mut self.stamp_own)
            && let Some(file) = self.file.clone().or_else(|| self.cheap.clone())
        {
            let n = self.own_reads;
            let job = move || TableMessage::OwnStamped(n, database_stamp(&file));
            run.start_or(Work::on(POOL), ("own", n), (job, TableMessage::OwnStamped(n, None)));
        }
        if std::mem::take(&mut self.size_listed) {
            let n = self.size_reads;
            let (file, cheap) = (self.file.clone(), self.cheap.clone());
            let job = move || {
                let bytes = file.as_deref().and_then(|p| crate::OUTSIDE.size(p));
                let cheap = cheap
                    .as_deref()
                    .and_then(|p| crate::OUTSIDE.size(p))
                    .is_some_and(|len| len <= list_counts::CHEAP_FILE);
                TableMessage::Sized(n, bytes, cheap)
            };
            run.start_or(Work::on(POOL), ("size", n), (job, TableMessage::Sized(n, None, false)));
        }
    }
}

/// `path`'s stamp (its infrastructure's).
fn database_stamp(path: &Path) -> Stamp {
    crate::OUTSIDE.stamp(path)
}

#[cfg(test)]
#[path = "../../tests/unit/application/table_data.rs"]
mod tests;
