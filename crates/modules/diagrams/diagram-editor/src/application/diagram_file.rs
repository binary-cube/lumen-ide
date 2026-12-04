//! A `.drawio` file as a model (the component rule): the read asked and whether one goes,
//! what was read last (its text's fingerprint and the document), and the exports asked and
//! how each went.
//!
//! Reading and exporting are its effects, through the disk's port. A newer read (or a save
//! since) makes an older answer old: it's let go. A read that falls is said as an error. An
//! export runs to its end, the view closed or not, one at a time in the order asked; one
//! that falls is said as failed.

use std::collections::VecDeque;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use diagram_editor_domain::DiagramStore;
use diagram_model::{Document, Page};
use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};

use crate::export::{Exported, Format};

/// The pools the file is read and exported on.
const READ_POOL: &str = "diagram-read";
const EXPORT_POOL: &str = "diagram-export";

/// A read's answer: the text's fingerprint and the document, or why not.
pub type Read = Result<(u64, Document), String>;

/// An export asked: the page, as what, where to.
pub struct Export {
    pub page: Page,
    pub format: Format,
    pub to: PathBuf,
}

/// The model's state.
pub struct DiagramFile {
    store: Arc<dyn DiagramStore>,
    path: PathBuf,
    /// A read asked, one going.
    read_asked: bool,
    pub loading: bool,
    /// What was read last (taken once).
    pub read: Tracked<Option<Handoff<Read>>>,
    /// Reads and saves counted: an answer for an older one is let go.
    reads: Tracked<u64>,
    /// The exports asked (one at a time), one going; how each went, in order.
    exports: VecDeque<Export>,
    exporting: bool,
    exports_started: u64,
    pub exported: Tracked<Vec<Exported>>,
    /// Requests counted (each one's effects run).
    asks: Tracked<u64>,
}

impl std::fmt::Debug for DiagramFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagramFile").field("loading", &self.loading).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum FileMessage {
    /// The file read (again).
    Read,
    /// Read `n`'s answer.
    ReadEnded(u64, Read),
    /// Written by a save: a read started before it is old.
    Saved,
    Export(Export),
    Exported(Exported),
}

impl DiagramFile {
    /// The file at `path`, reached through `store`.
    pub fn new(store: Arc<dyn DiagramStore>, path: PathBuf) -> Self {
        Self {
            store,
            path,
            read_asked: false,
            loading: false,
            read: Tracked::default(),
            reads: Tracked::default(),
            exports: VecDeque::new(),
            exporting: false,
            exports_started: 0,
            exported: Tracked::default(),
            asks: Tracked::default(),
        }
    }

    /// The disk it reaches (a save's, on the UI thread as before).
    pub fn store(&self) -> &Arc<dyn DiagramStore> {
        &self.store
    }

    /// The reads and saves counted (tests: a read for an older one).
    #[cfg(test)]
    pub fn reads(&self) -> u64 {
        *self.reads.get()
    }
}

impl Model for DiagramFile {
    type Message = FileMessage;
    const NAME: &'static str = "diagram-file";

    fn apply(&mut self, message: FileMessage, write: &mut Write) {
        match message {
            FileMessage::Read => {
                self.read_asked = true;
                self.loading = true;
                self.reads.update(write, |n| *n += 1);
            }
            FileMessage::ReadEnded(n, read) => {
                if n == *self.reads.get() {
                    self.loading = false;
                    self.read.set(write, Some(Handoff::new(read)));
                }
            }
            FileMessage::Saved => {
                self.loading = false;
                self.reads.update(write, |n| *n += 1);
            }
            FileMessage::Export(export) => {
                self.exports.push_back(export);
                self.asks.update(write, |n| *n += 1);
            }
            FileMessage::Exported(done) => {
                self.exporting = false;
                self.exported.update(write, |all| all.push(done));
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, FileMessage>) {
        if std::mem::take(&mut self.read_asked) {
            let (store, path, n) = (Arc::clone(&self.store), self.path.clone(), *self.reads.get());
            let gave = FileMessage::ReadEnded(n, Err("the read stopped".into()));
            let job = move || FileMessage::ReadEnded(n, read(store.as_ref(), &path));
            run.start_or(Work::on(READ_POOL), ("read", n), (job, gave));
        }
        if self.exporting {
            return;
        }
        let Some(Export { page, format, to }) = self.exports.pop_front() else { return };
        self.exporting = true;
        self.exports_started += 1;
        let store = Arc::clone(&self.store);
        let job = move || {
            let written = crate::export::render(&page, format)
                .and_then(|bytes| store.write(&to, &bytes).map_err(|e| e.to_string()));
            FileMessage::Exported(written.map(|()| to))
        };
        let gave = FileMessage::Exported(Err("the export stopped".into()));
        // A write: it runs even if the view closes before it begins.
        run.start_kept_or(Work::on(EXPORT_POOL), ("export", self.exports_started), (job, gave));
    }
}

/// A text's fingerprint.
pub fn fingerprint(text: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// `path` read and parsed (the size checked first: a huge file isn't read whole).
fn read(store: &dyn DiagramStore, path: &Path) -> Read {
    let len = store.size(path).map_err(|e| e.to_string())?;
    if len > diagram_model::MAX_FILE as u64 {
        return Err(diagram_model::Error::TooLarge.to_string());
    }
    let text = store.read_text(path).map_err(|e| e.to_string())?;
    let doc = Document::read(&text).map_err(|e| e.to_string())?;
    Ok((fingerprint(&text), doc))
}

#[cfg(test)]
#[path = "../../tests/unit/application/diagram_file.rs"]
mod tests;
