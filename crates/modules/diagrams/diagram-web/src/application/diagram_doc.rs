//! A `.drawio` file shown in draw.io's page, as a model (the component rule): the file, the
//! page's conversation about it ([`Session`]), its reads, writes and looks at the disk, our
//! page written into the install, the exports.
//!
//! What touches the disk is its effects, on the `diagram-web-file` worker: a read answers
//! only if it's the newest (and for the file still shown); one write at a time, a newer
//! text waiting in place of an older one (each never over someone else's change: the
//! file's rules); the file looked at for a change no event told; the exports one at a time,
//! each to its end. The project's events about the file reach its inbox. What the page and
//! the view are to do (a text to send, a tab to close, a notice) waits in its outbox, taken
//! at the view's poll. A job that falls ends its wait: a read or a look with nothing new, a
//! write said as failed.

use std::cell::Cell;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

use i18n::tr;
use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use workbench_model::Notification;

use crate::file::{self, Wrote};
use crate::protocol::{Effect, Session};

/// The worker the file's reads and writes run on.
pub const FILE_THREAD: &str = "diagram-web-file";

/// How often the file is looked at while the tab is shown (a change no event told).
pub const LOOK_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// A file's stamp: its size and modification time.
pub type Stamp = (u64, SystemTime);

/// A change to the conversation (a page's message, a new title, a new page): what it asks.
pub type Change = Box<dyn FnOnce(&mut Session) -> Vec<Effect> + Send>;

/// What the view is to do.
#[derive(Debug)]
pub enum Out {
    /// What the conversation asks of the page or the tab (never a write: the model's).
    Effect(Effect),
    /// The diagram changed (it isn't quiet).
    Changed,
    Notice(Notification),
}

/// The model's state.
#[derive(Default)]
pub struct DiagramDoc {
    /// The file shown.
    pub path: Tracked<Option<PathBuf>>,
    session: Session,
    /// The read asked; its number (an older answer is let go); the file read once (later
    /// reads are changes on disk).
    read_asked: bool,
    reads: u64,
    pub read_once: bool,
    /// The write going, and the newest text waiting for it.
    writing: bool,
    next_write: Option<Arc<str>>,
    writes: u64,
    /// The file's stamp as last looked at, when, and whether a look goes.
    stamp: Option<Stamp>,
    pub looked_at: Option<Instant>,
    look_asked: bool,
    looking: bool,
    looks: u64,
    /// The folder our page was written into (the page is shown from it), and one being
    /// written.
    pub page_dir: Option<Arc<Path>>,
    page_asked: Option<Arc<Path>>,
    writing_page: bool,
    pages: u64,
    /// The exports asked (where, what), one going, counted.
    exports: VecDeque<(PathBuf, Vec<u8>)>,
    exporting: bool,
    export_count: u64,
    /// What the view is to do, taken at its poll.
    outbox: Cell<Vec<Out>>,
    /// Requests counted (each one's effects run).
    asks: Tracked<u64>,
}

impl std::fmt::Debug for DiagramDoc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagramDoc").field("path", self.path.get()).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum DocMessage {
    /// This file shown, the conversation begun with its title and configuration.
    Open {
        path: PathBuf,
        config: serde_json::Value,
    },
    /// The file read (again).
    Read,
    ReadEnded {
        serial: u64,
        path: PathBuf,
        result: Result<Option<Arc<str>>, String>,
    },
    /// The conversation changed (what it asks done).
    Session(Change),
    /// A write of `xml` ended (on the worker, or here when the tab closes).
    Written {
        xml: Arc<str>,
        result: Result<Wrote, String>,
    },
    /// The file looked at, if it's due (`now`: the caller's clock).
    Look(Instant),
    Looked(Option<Stamp>),
    /// The file was written on disk (by anyone), or renamed or moved.
    DiskChanged(PathBuf),
    Renamed {
        from: PathBuf,
        to: PathBuf,
    },
    /// Our page written into the install at `dir` (once).
    WritePage(Arc<Path>),
    PageWritten {
        dir: Arc<Path>,
        result: Result<(), String>,
    },
    /// An export written where the user chose.
    Export {
        path: PathBuf,
        bytes: Vec<u8>,
    },
    Exported {
        path: PathBuf,
        result: Result<(), String>,
    },
    /// The model changed as a test says (what the conversation asks not followed).
    #[cfg(test)]
    Test(Box<dyn FnOnce(&mut DiagramDoc) + Send>),
}

/// The file's name, shown by draw.io and in the notices.
pub fn title(path: &Path) -> String {
    path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

impl DiagramDoc {
    /// A look at the file's stamp asked, when one is due (read once, none under way).
    fn look(&mut self, now: Instant) {
        let due = self.looked_at.is_none_or(|t| now.duration_since(t) >= LOOK_EVERY);
        if due && self.read_once && !self.looking && self.path.get().is_some() {
            self.looking = true;
            self.look_asked = true;
            self.looked_at = Some(now);
        }
    }

    /// The file's stamp looked at: changed on disk, it's read again; gone (deleted, moved
    /// without our hearing it), nothing read in its place.
    fn looked(&mut self, stamp: Option<Stamp>) {
        self.looking = false;
        if stamp.is_some() && self.stamp.is_some() && stamp != self.stamp {
            self.read();
        }
        if stamp.is_some() {
            self.stamp = stamp;
        }
    }

    /// Our page written into the install at `dir` (or why not, told).
    fn page_written(&mut self, dir: Arc<Path>, result: Result<(), String>) {
        self.writing_page = false;
        match result {
            Ok(()) => self.page_dir = Some(dir),
            Err(reason) => {
                tracing::warn!(%reason, "draw.io's page wasn't written");
                self.notice(Notification::error(tr!("diagram_web.page_failed", reason = reason)));
            }
        }
    }

    /// An export written where the user chose (or why not), told.
    fn exported(&mut self, path: &Path, result: Result<(), String>) {
        self.exporting = false;
        self.notice(match result {
            Ok(()) => Notification::success(tr!("diagram_web.exported", name = title(path))),
            Err(reason) => Notification::error(tr!(
                "diagram_web.write_failed",
                name = title(path),
                reason = reason
            )),
        });
    }

    /// The page's conversation (read only: it changes through [`DocMessage::Session`]).
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// The conversation itself (tests: changed without following what it asks).
    #[cfg(test)]
    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The file read once, looked at `at` (tests).
    #[cfg(test)]
    pub fn pretend_looked(&mut self, at: Instant) {
        self.read_once = true;
        self.looked_at = Some(at);
    }

    /// What the view is to do, taken.
    pub fn take_out(&self) -> Vec<Out> {
        self.outbox.take()
    }

    fn out(&mut self, out: Out) {
        self.outbox.get_mut().push(out);
    }

    fn notice(&mut self, notice: Notification) {
        self.out(Out::Notice(notice));
    }

    /// What the conversation asks, done: a write is the model's, the rest the view's.
    fn follow(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::Write(xml) => {
                    self.out(Out::Changed);
                    self.next_write = Some(xml);
                }
                other => self.out(Out::Effect(other)),
            }
        }
    }

    /// Something is to start: a read, a write, a look, our page, an export.
    fn work_waits(&self) -> bool {
        self.read_asked
            || (!self.writing && self.next_write.is_some())
            || self.look_asked
            || self.page_asked.is_some()
            || (!self.exporting && !self.exports.is_empty())
    }

    fn read(&mut self) {
        if self.path.get().is_some() {
            self.reads += 1;
            self.read_asked = true;
        }
    }

    fn name(&self) -> String {
        self.path.get().as_deref().map(title).unwrap_or_default()
    }

    fn read_ended(&mut self, path: &Path, result: Result<Option<Arc<str>>, String>) {
        match result {
            // Not there yet: a new diagram.
            Ok(xml) if !self.read_once => {
                self.read_once = true;
                let effects = self.session.file_read(xml.unwrap_or_else(|| Arc::from("")));
                self.follow(effects);
            }
            Ok(Some(xml)) => {
                self.out(Out::Changed);
                let effects = self.session.disk_changed(xml);
                self.follow(effects);
            }
            // Gone since (deleted, moved): what the page shows stays.
            Ok(None) => {}
            Err(reason) => self.notice(Notification::error(tr!(
                "diagram_web.read_failed",
                name = title(path),
                reason = reason
            ))),
        }
    }

    fn written(&mut self, xml: &Arc<str>, result: Result<Wrote, String>) {
        let name = self.name();
        let effects = match result {
            Ok(Wrote::Done) => self.session.written(xml, true),
            // Changed by someone else: theirs stays, ours beside it, told.
            Ok(Wrote::Conflict { disk, kept }) => {
                self.notice(Notification::info(tr!(
                    "diagram_web.conflict",
                    name = name,
                    kept = title(&kept)
                )));
                self.session.conflict(disk)
            }
            Err(reason) => {
                self.notice(Notification::error(tr!(
                    "diagram_web.write_failed",
                    name = name,
                    reason = reason
                )));
                self.session.written(xml, false)
            }
        };
        self.follow(effects);
    }
}

impl Model for DiagramDoc {
    type Message = DocMessage;
    const NAME: &'static str = "diagram-web";

    fn apply(&mut self, message: DocMessage, write: &mut Write) {
        match message {
            DocMessage::Open { path, config } => {
                self.session = Session::new(title(&path), config);
                self.read_once = false;
                self.path.set(write, Some(path));
                self.read();
            }
            DocMessage::Read => self.read(),
            DocMessage::ReadEnded { serial, path, result } => {
                if serial == self.reads && self.path.get().as_ref() == Some(&path) {
                    self.read_ended(&path, result);
                }
            }
            DocMessage::Session(change) => {
                let effects = change(&mut self.session);
                self.follow(effects);
            }
            DocMessage::Written { xml, result } => {
                self.writing = false;
                self.written(&xml, result);
            }
            DocMessage::Look(now) => self.look(now),
            DocMessage::Looked(stamp) => self.looked(stamp),
            DocMessage::DiskChanged(path) => {
                if self.read_once && self.path.get().as_ref() == Some(&path) {
                    self.read();
                }
            }
            DocMessage::Renamed { from, to } => {
                if self.path.get().as_deref() != Some(from.as_path()) || from == to {
                    return;
                }
                self.session.set_title(title(&to));
                self.path.set(write, Some(to));
                // Its first read was of the old path (let go): read where it is now.
                if !self.read_once {
                    self.read();
                }
            }
            DocMessage::WritePage(dir) => {
                if self.page_dir.as_ref() != Some(&dir) && !self.writing_page {
                    self.writing_page = true;
                    self.page_asked = Some(dir);
                }
            }
            DocMessage::PageWritten { dir, result } => self.page_written(dir, result),
            DocMessage::Export { path, bytes } => self.exports.push_back((path, bytes)),
            #[cfg(test)]
            DocMessage::Test(change) => change(self),
            DocMessage::Exported { path, result } => self.exported(&path, result),
        }
        // Only work to start moves it (a look not due, a notice, moves nothing: no frame).
        if self.work_waits() {
            self.asks.update(write, |n| *n += 1);
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, DocMessage>) {
        let work = || Work::on(FILE_THREAD);
        if std::mem::take(&mut self.read_asked)
            && let Some(path) = self.path.get().clone()
        {
            let serial = self.reads;
            let ended = move |path, result| DocMessage::ReadEnded { serial, path, result };
            let gave = ended(path.clone(), Ok(None));
            let job = move || {
                let result = file::read(&path);
                ended(path, result)
            };
            run.start_or(work(), ("read", serial), (job, gave));
        }
        if !self.writing
            && let (Some(xml), Some(path)) = (self.next_write.take(), self.path.get().clone())
        {
            self.writing = true;
            self.writes += 1;
            // Never over someone else's change (a `git pull`, another editor): checked there.
            let expected = self.session.on_disk();
            let failed = Err("the write stopped".to_owned());
            let gave = DocMessage::Written { xml: Arc::clone(&xml), result: failed };
            let job = move || {
                let result = file::write_over(&path, &xml, expected.as_deref());
                DocMessage::Written { xml, result }
            };
            // A write: it runs even if the tab closes before it begins.
            run.start_kept_or(work(), ("write", self.writes), (job, gave));
        }
        if std::mem::take(&mut self.look_asked)
            && let Some(path) = self.path.get().clone()
        {
            self.looks += 1;
            let job = move || DocMessage::Looked(crate::OUTSIDE.stamp(&path));
            run.start_or(work(), ("look", self.looks), (job, DocMessage::Looked(None)));
        }
        if let Some(dir) = self.page_asked.take() {
            self.pages += 1;
            let gave =
                DocMessage::PageWritten { dir: Arc::clone(&dir), result: Err("stopped".into()) };
            let job = move || {
                let result = crate::page::write(&dir).map_err(|e| e.to_string());
                DocMessage::PageWritten { dir, result }
            };
            run.start_or(work(), ("page", self.pages), (job, gave));
        }
        if !self.exporting
            && let Some((path, bytes)) = self.exports.pop_front()
        {
            self.exporting = true;
            self.export_count += 1;
            let gave = DocMessage::Exported { path: path.clone(), result: Err("stopped".into()) };
            let job = move || {
                let result = crate::OUTSIDE.write(&path, &bytes).map_err(|e| e.to_string());
                DocMessage::Exported { path, result }
            };
            run.start_kept_or(work(), ("export", self.export_count), (job, gave));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/diagram_doc.rs"]
mod tests;
