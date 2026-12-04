//! The project's diagrams folder as a model (the component rule): the folder, its entries
//! as listed last, whether a listing is going, and what the disk did for what was asked (a
//! diagram or a folder made, an entry put in the trash).
//!
//! Listing and the changes are its effects, on the module's pool, through the disk's port.
//! A newer listing replaces one going; one that falls keeps what was listed. A change runs
//! to its end, the panel closed or not, one at a time in the order asked; one that falls
//! is said as failed. The folder is
//! listed again after each.

use std::path::PathBuf;
use std::sync::Arc;

use diagram_files_domain::{DiagramDisk, Done, Entry, Job};
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};

/// The pool the folder is listed and its diagrams made on.
pub const POOL: &str = "diagram-list";

/// The model's state.
pub struct DiagramFiles {
    disk: Arc<dyn DiagramDisk>,
    dir: Option<PathBuf>,
    /// The entries as listed last.
    pub entries: Tracked<Vec<Entry>>,
    /// A listing is going (its rows not in yet).
    pub listing: bool,
    list_asked: bool,
    lists: u64,
    /// The changes asked and not started (one at a time, in order), one going; changes
    /// counted.
    jobs: std::collections::VecDeque<Job>,
    running: bool,
    started: u64,
    /// What the disk did, in order (the panel takes what it hasn't yet).
    pub done: Tracked<Vec<Done>>,
    /// Requests counted (each one's effects run).
    asks: Tracked<u64>,
}

impl std::fmt::Debug for DiagramFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagramFiles").field("dir", &self.dir).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum FilesMessage {
    /// The folder shown (not listed yet).
    Show(PathBuf),
    /// The folder listed (again).
    List,
    /// Listing `n`'s entries.
    Listed(u64, Vec<Entry>),
    /// A change asked of the disk.
    Run(Job),
    Ran(Done),
}

impl DiagramFiles {
    /// A model reaching the disk through `disk`.
    pub fn new(disk: Arc<dyn DiagramDisk>) -> Self {
        Self {
            disk,
            dir: None,
            entries: Tracked::default(),
            listing: false,
            list_asked: false,
            lists: 0,
            jobs: std::collections::VecDeque::new(),
            running: false,
            started: 0,
            done: Tracked::default(),
            asks: Tracked::default(),
        }
    }

    fn list(&mut self) {
        if self.dir.is_some() {
            self.lists += 1;
            self.list_asked = true;
            self.listing = true;
        }
    }
}

impl Model for DiagramFiles {
    type Message = FilesMessage;
    const NAME: &'static str = "diagram-files";

    fn apply(&mut self, message: FilesMessage, write: &mut Write) {
        match message {
            FilesMessage::Show(dir) => {
                self.dir = Some(dir);
                self.entries.set(write, Vec::new());
            }
            FilesMessage::List => {
                self.list();
                self.asks.update(write, |n| *n += 1);
            }
            FilesMessage::Listed(n, entries) => {
                if n == self.lists {
                    self.listing = false;
                    self.entries.set(write, entries);
                }
            }
            FilesMessage::Run(job) => {
                self.jobs.push_back(job);
                self.asks.update(write, |n| *n += 1);
            }
            FilesMessage::Ran(done) => {
                self.running = false;
                self.done.update(write, |all| all.push(done));
                self.list();
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, FilesMessage>) {
        if !self.running
            && let Some(job) = self.jobs.pop_front()
        {
            self.running = true;
            self.started += 1;
            let disk = Arc::clone(&self.disk);
            let gave = FilesMessage::Ran(Done::Failed("the change stopped".into()));
            // A write (a diagram made, an entry trashed): it runs even if the panel closes.
            let work = Work::on(POOL);
            run.start_kept_or(
                work,
                ("job", self.started),
                (move || FilesMessage::Ran(disk.run(&job)), gave),
            );
        }
        if !std::mem::take(&mut self.list_asked) {
            return;
        }
        let Some(dir) = self.dir.clone() else { return };
        let (disk, n) = (Arc::clone(&self.disk), self.lists);
        let gave = FilesMessage::Listed(n, self.entries.get().clone());
        run.start_or(
            Work::on(POOL),
            ("list", n),
            (move || FilesMessage::Listed(n, disk.list(&dir)), gave),
        );
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/diagram_files.rs"]
mod tests;
