//! A folder's environment files as a model (the component rule): the folder found from a
//! request file, the two files' texts as last read or written, the tables read (the view
//! fills its form from them), the names last written, and why a save didn't go.
//!
//! Reading and writing are its effects, on the editor's pool. The form's tables reach it at
//! each change; they're written a moment after the last one ([`SAVE_AFTER`], one wait on the
//! process's clock: a newer change replaces it), one save at a time, over the files only if
//! they're still what was read (another's change is never lost: read again instead). Saved
//! now (the view closing), the write goes to its end; asked while one runs, what's waiting
//! is handed to that write, which writes it after its own (the view may be gone by then).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kernel::sync::Locked;

use http_client_domain::Files;
use http_requests::env_edit::{self, Table};
use kernel::work::Work;
use reactive::{Effects, Handoff, Later, Model, Tracked, Write};

/// The pool its reads and writes run on.
const POOL: &str = "http-editor";
/// How long after the last change the files are written.
pub const SAVE_AFTER: Duration = Duration::from_millis(600);

/// What it's opened with: a request file (its environments' folder is found from it) and
/// the project's root.
#[derive(Debug, Clone)]
pub struct EnvData {
    pub file: PathBuf,
    pub root: Option<PathBuf>,
}

/// The files read: their folder, their texts, the tables.
#[derive(Debug)]
pub struct Loaded {
    folder: PathBuf,
    texts: Texts,
    tables: Vec<Table>,
}

/// The two files' texts: the public one, the private one.
type Texts = (Option<String>, Option<String>);

/// The files written: their new texts, or why not (`true`: they changed on disk since read —
/// read again, nothing written).
type Saved = Result<Texts, (String, bool)>;

/// A write waiting for the one going: its environments' names, its tables.
type Waiting = (Vec<String>, Vec<Table>);

/// The model's state.
#[derive(Debug, Default)]
pub struct EnvFiles {
    /// The disk (the domain's port).
    files: Files,
    data: Option<EnvData>,
    pub folder: Tracked<Option<PathBuf>>,
    texts: Texts,
    /// The tables last read (the form is filled from them).
    pub loaded: Tracked<Vec<Table>>,
    /// The environments' names last written (they're the files' now).
    pub written: Tracked<Vec<String>>,
    /// Why the last save didn't go.
    pub error: Tracked<Option<String>>,
    /// The environment the user said to delete (the question's answer), taken once.
    pub delete: Tracked<Option<Handoff<String>>>,
    /// The tables to write; a wait to start for them; the wait over (written once no other
    /// write runs).
    wanted: Option<Vec<Table>>,
    wait: bool,
    due: bool,
    /// A read asked, and whether it's started (once).
    reading: bool,
    read_going: bool,
    saving: bool,
    /// Requests counted (each one's effects run), changes counted (a newer wait replaces one).
    asks: Tracked<u64>,
    saves: u64,
    /// What's to be written after the write going, taken by it.
    // shared with workers: a slot the model puts into and the write going takes from.
    after: Arc<Mutex<Option<Waiting>>>,
}

/// What changes it.
#[derive(Debug)]
pub enum EnvMessage {
    Open(EnvData),
    Read(Loaded),
    /// The read fell without an answer.
    Unread,
    /// The form changed: these tables written a moment after the last change.
    Edited(Vec<Table>),
    /// The wait after change `n` is over.
    Due(u64),
    /// What's waiting written now (the view closing).
    SaveNow,
    Saved(Vec<String>, Saved),
    /// The user said to delete this environment (the question's answer).
    Delete(String),
}

impl EnvFiles {
    /// A change waiting to be written, or a write going on.
    pub fn unsaved(&self) -> bool {
        self.wanted.is_some() || self.saving
    }

    fn ask(&mut self, write: &mut Write) {
        self.asks.update(write, |n| *n += 1);
    }
}

impl Model for EnvFiles {
    type Message = EnvMessage;
    const NAME: &'static str = "http-environments";

    fn apply(&mut self, message: EnvMessage, write: &mut Write) {
        match message {
            EnvMessage::Open(data) => {
                self.data = Some(data);
                self.reading = true;
                self.ask(write);
            }
            EnvMessage::Unread => {
                (self.reading, self.read_going) = (false, false);
                self.error.set(write, Some(i18n::t("http.read_stopped")));
            }
            EnvMessage::Read(Loaded { folder, texts, tables }) => {
                (self.reading, self.read_going) = (false, false);
                self.texts = texts;
                self.folder.set(write, Some(folder));
                self.loaded.set(write, tables);
            }
            EnvMessage::Edited(tables) => {
                self.wanted = Some(tables);
                self.saves += 1;
                self.wait = true;
                self.ask(write);
            }
            EnvMessage::Due(change) => {
                if change == self.saves {
                    self.due = true;
                    self.ask(write);
                }
            }
            EnvMessage::SaveNow => {
                if self.saving {
                    // Handed to the write going: written after it, the view gone or not.
                    if let Some(tables) = self.wanted.take() {
                        let names = tables.iter().map(|t| t.name.clone()).collect();
                        *self.after.locked() = Some((names, tables));
                    }
                } else if self.wanted.is_some() {
                    self.due = true;
                    self.ask(write);
                }
            }
            EnvMessage::Delete(name) => self.delete.set(write, Some(Handoff::new(name))),
            EnvMessage::Saved(names, saved) => {
                self.saving = false;
                match saved {
                    Ok(texts) => {
                        self.texts = texts;
                        self.error.set_if_changed(write, None);
                        self.written.set(write, names);
                    }
                    Err((why, reload)) => {
                        self.error.set(write, Some(why));
                        if reload {
                            self.reading = true;
                        }
                    }
                }
                self.ask(write);
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, EnvMessage>) {
        if self.reading
            && !self.read_going
            && !self.saving
            && let Some(data) = self.data.clone()
        {
            self.read_going = true;
            let files = self.files.clone();
            let job = move || EnvMessage::Read(read(&files, &data));
            run.start_or(Work::on(POOL), ("read", *self.asks.get()), (job, EnvMessage::Unread));
        }
        if std::mem::take(&mut self.wait) {
            let (later, change) = (Later { delay: SAVE_AFTER, work: Work::on(POOL) }, self.saves);
            run.start_after(later, ("wait", change), move || EnvMessage::Due(change));
        }
        if !self.due || self.saving || self.reading {
            return;
        }
        let Some(folder) = self.folder.get().clone() else { return };
        let Some(tables) = self.wanted.take() else { return };
        self.due = false;
        self.saving = true;
        let names: Vec<String> = tables.iter().map(|t| t.name.clone()).collect();
        let job = Save {
            files: self.files.clone(),
            folder,
            tables,
            texts: self.texts.clone(),
            root: self.root(),
        };
        // Written to its end, the view closed or not; then what was handed to it meanwhile.
        let failed = EnvMessage::Saved(names.clone(), Err((i18n::t("http.write_stopped"), false)));
        let after = Arc::clone(&self.after);
        let job = move || {
            let (mut names, mut next) = (names, job);
            loop {
                let (files, folder) = (next.files.clone(), next.folder.clone());
                let root = next.root.clone();
                let saved = next.run();
                let Ok(texts) = &saved else { return EnvMessage::Saved(names, saved) };
                let Some((more, tables)) = after.locked().take() else {
                    return EnvMessage::Saved(names, saved);
                };
                names = more;
                next = Save { files, folder, tables, texts: texts.clone(), root };
            }
        };
        // A write that fell: said so, and the next one may go.
        run.start_kept_or(Work::on(POOL), ("save", self.saves), (job, failed));
    }
}

impl EnvFiles {
    /// A model reaching the disk through `files`.
    pub fn new(files: Files) -> Self {
        Self { files, ..Self::default() }
    }

    fn root(&self) -> Option<PathBuf> {
        self.data.as_ref().and_then(|d| d.root.clone())
    }
}

/// The folder of `data`'s request file read: its files' texts and their tables.
fn read(files: &Files, data: &EnvData) -> Loaded {
    let folder = http_environments::folder_for(&data.file, data.root.as_deref());
    let read = |name: &str| files.read_text(&folder.join(name));
    let texts = (read(http_requests::env::PUBLIC), read(http_requests::env::PRIVATE));
    let tables = env_edit::tables(texts.0.as_deref(), texts.1.as_deref());
    Loaded { folder, texts, tables }
}

/// A write of the tables, over the texts read.
struct Save {
    files: Files,
    folder: PathBuf,
    tables: Vec<Table>,
    texts: Texts,
    root: Option<PathBuf>,
}

impl Save {
    fn run(self) -> Saved {
        let Self { files, folder, tables, texts: (public, private), root } = self;
        let failed = |e: String| (e, false);
        // Written over what's on disk only if it's what was read: another's change (the text
        // editor's, git's) is never lost.
        let read = |name: &str| files.read_text(&folder.join(name));
        let disk = (read(http_requests::env::PUBLIC), read(http_requests::env::PRIVATE));
        if disk != (public.clone(), private.clone()) {
            return Err((i18n::t("http.changed_outside"), true));
        }
        let (new_public, new_private) =
            env_edit::write(&tables, public.as_deref(), private.as_deref()).map_err(failed)?;
        files
            .write(&folder.join(http_requests::env::PUBLIC), new_public.as_bytes())
            .map_err(|e| failed(e.to_string()))?;
        if let Some(text) = &new_private {
            files
                .write(&folder.join(http_requests::env::PRIVATE), text.as_bytes())
                .map_err(|e| failed(e.to_string()))?;
            // The user's own file: never committed.
            if let Some(root) = &root {
                files.ignore_private(root);
            }
        }
        Ok((Some(new_public), new_private))
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/env_files.rs"]
mod tests;
