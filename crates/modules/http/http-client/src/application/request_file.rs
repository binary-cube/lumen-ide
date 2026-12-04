//! A request's block in its `.http` file as a model (the component rule): the file's text as
//! last read or written, which request it is (its index, its block's text, its label), the
//! draft read (the view fills its form from it), the environments its fields' `{{` offers,
//! and why a write didn't go.
//!
//! Reading and writing are its effects, on the editor's pool. The form's draft reaches it at
//! each change; it's written a moment after the last one ([`SAVE_AFTER`], one wait on the
//! process's clock: a newer change replaces it), one write at a time, into its block only
//! if the block is still what was read (changed in the file: read again instead). A write
//! asked with a send is told once written ([`RequestFile::sent`]).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use http_client_domain::Files;
use http_requests::draft::Draft;
use kernel::work::Work;
use reactive::{Effects, Later, Model, Tracked, Write};

use crate::runs::Runs;

/// The pool its reads and writes run on (its threads named so in the Task Manager).
pub const POOL: &str = "http-editor";
/// How long after the last change the request is written to its file.
pub const SAVE_AFTER: Duration = Duration::from_millis(600);

/// The environments its fields' `{{` offers.
pub type Environments = Arc<http_requests::env::Environments>;

/// What it's opened with: the file, which request of it (`None`: a new one, written at its
/// end).
#[derive(Debug, Clone)]
pub struct EditorData {
    pub runs: Arc<Runs>,
    pub file: PathBuf,
    pub index: Option<usize>,
}

/// Which request of the file it is, as last read or written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Place {
    /// The file's text.
    pub text: String,
    pub index: Option<usize>,
    /// Its block: what a write finds it by (never another's, never one changed meanwhile).
    pub block: Option<String>,
    /// Its label as its runs go by.
    pub label: Option<String>,
}

/// The file read: where the request is, and its draft.
type Loaded = Result<(Place, Draft), String>;

/// Why it wasn't written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unsaved {
    /// Its block changed in the file (typed in the text, another request removed): read
    /// again rather than written over.
    Changed,
    Failed(String),
}

/// The model's state.
#[derive(Debug, Default)]
pub struct RequestFile {
    /// The disk (the domain's port).
    files: Files,
    data: Option<EditorData>,
    pub place: Tracked<Place>,
    /// The draft last read (the form is filled from it).
    pub loaded: Tracked<Option<Draft>>,
    pub environments: Tracked<Option<Environments>>,
    pub error: Tracked<Option<String>>,
    /// Written for a send: counted once written (the view runs it then).
    pub sent: Tracked<u64>,
    wanted: Option<Draft>,
    send: bool,
    wait: bool,
    due: bool,
    /// A read asked, and whether it's started (once).
    reading: bool,
    read_going: bool,
    saving: bool,
    environments_asked: bool,
    asks: Tracked<u64>,
    changes: u64,
}

/// What changes it.
#[derive(Debug)]
pub enum RequestMessage {
    Open(EditorData),
    /// The file read again (what's not written yet stays to write).
    Reload,
    Read(Loaded),
    Environments(Environments),
    /// The form changed: this draft written a moment after the last change.
    Edited(Draft),
    /// What's waiting written now; then run, if `send`.
    SaveNow {
        send: bool,
    },
    Due(u64),
    Saved(Result<Place, Unsaved>),
    /// Nothing to write for a send: what's written runs.
    Ready,
}

impl RequestFile {
    /// A model reaching the disk through `files`.
    pub fn new(files: Files) -> Self {
        Self { files, ..Self::default() }
    }

    /// A change waiting to be written, or a write going on.
    pub fn unsaved(&self) -> bool {
        self.wanted.is_some() || self.saving
    }

    fn ask(&mut self, write: &mut Write) {
        self.asks.update(write, |n| *n += 1);
    }
}

impl Model for RequestFile {
    type Message = RequestMessage;
    const NAME: &'static str = "http-request-file";

    fn apply(&mut self, message: RequestMessage, write: &mut Write) {
        match message {
            RequestMessage::Open(data) => {
                self.data = Some(data);
                self.reading = true;
                self.environments_asked = true;
                self.ask(write);
            }
            RequestMessage::Reload => {
                self.reading = true;
                self.ask(write);
            }
            RequestMessage::Read(Ok((place, draft))) => {
                (self.reading, self.read_going) = (false, false);
                self.place.set(write, place);
                self.loaded.set(write, Some(draft));
            }
            RequestMessage::Read(Err(why)) => {
                (self.reading, self.read_going) = (false, false);
                self.error.set(write, Some(why));
            }
            RequestMessage::Environments(read) => self.environments.set(write, Some(read)),
            RequestMessage::Edited(draft) => {
                self.wanted = Some(draft);
                self.changes += 1;
                self.wait = true;
                self.error.set_if_changed(write, None);
                self.ask(write);
            }
            RequestMessage::SaveNow { send } => {
                self.send |= send;
                self.due = true;
                self.ask(write);
            }
            RequestMessage::Due(change) => {
                if change == self.changes {
                    self.due = true;
                    self.ask(write);
                }
            }
            RequestMessage::Ready => self.sent.update(write, |n| *n += 1),
            RequestMessage::Saved(saved) => {
                self.saving = false;
                match saved {
                    Ok(place) => {
                        self.place.set(write, place);
                        // Written: a variable added to the environment meanwhile shows.
                        self.environments_asked = true;
                        if std::mem::take(&mut self.send) {
                            self.sent.update(write, |n| *n += 1);
                        }
                    }
                    // Changed in the file meanwhile: read again, said.
                    Err(Unsaved::Changed) => {
                        self.send = false;
                        self.wanted = None;
                        self.reading = true;
                        self.error.set(write, Some(i18n::t("http.changed_outside")));
                    }
                    Err(Unsaved::Failed(why)) => {
                        self.send = false;
                        self.error.set(write, Some(why));
                    }
                }
                self.ask(write);
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, RequestMessage>) {
        let Some(data) = self.data.clone() else { return };
        if std::mem::take(&mut self.environments_asked) {
            let data = data.clone();
            run.start(Work::on(POOL), ("environments", *self.asks.get()), move || {
                let root = data.runs.root();
                RequestMessage::Environments(Arc::new(http_environments::of(
                    &data.file,
                    root.as_deref(),
                )))
            });
        }
        if self.reading && !self.read_going && !self.saving {
            self.read_going = true;
            let place = self.place.get().clone();
            let data = data.clone();
            let files = self.files.clone();
            let job = move || RequestMessage::Read(read(&files, (&data, &place)));
            let gave = RequestMessage::Read(Err(i18n::t("http.read_stopped")));
            run.start_or(Work::on(POOL), ("read", *self.asks.get()), (job, gave));
        }
        if std::mem::take(&mut self.wait) {
            let (later, change) = (Later { delay: SAVE_AFTER, work: Work::on(POOL) }, self.changes);
            run.start_after(later, ("wait", change), move || RequestMessage::Due(change));
        }
        if !self.due || self.saving || self.reading {
            return;
        }
        self.due = false;
        let Some(draft) = self.wanted.take() else {
            // Nothing changed: a send runs what's written.
            if std::mem::take(&mut self.send) {
                run.send(RequestMessage::Ready);
            }
            return;
        };
        self.saving = true;
        let block = self.place.get().block.clone();
        // Written to its end, the tab closed or not.
        let failed = RequestMessage::Saved(Err(Unsaved::Failed(i18n::t("http.write_stopped"))));
        let files = self.files.clone();
        let job = move || RequestMessage::Saved(save(&files, &data, (block, &draft)));
        // A write that fell: said so, and the next one may go.
        run.start_kept_or(Work::on(POOL), ("save", self.changes), (job, failed));
    }
}

/// The file read and the request's draft made: its block where it is now, else the request
/// by its label, else the one at its place.
fn read(files: &Files, (data, known): (&EditorData, &Place)) -> Loaded {
    let text = files.read_text(&data.file).unwrap_or_default();
    let parsed = http_requests::parse(&text);
    let index = known
        .block
        .as_deref()
        .and_then(|b| http_requests::draft::find_block(&text, b))
        .or_else(|| {
            let label = known.label.as_deref()?;
            parsed.requests.iter().position(|r| r.label() == label)
        })
        .or(known.index)
        .or(data.index);
    let (draft, block, label) = match index.and_then(|i| parsed.requests.get(i)) {
        Some(request) => {
            let span = http_requests::draft::block_of(&text, request);
            let block = text[span].to_owned();
            (Draft::of(request, &block), Some(block), Some(request.label()))
        }
        None => {
            let mut draft = Draft::new(&i18n::t("http.new_request_title"));
            draft.url = "https://".into();
            (draft, None, None)
        }
    };
    Ok((Place { text, index, block, label }, draft))
}

/// `draft` written into its block (found again as it was read: if it changed or went, not
/// written over), or appended for a new one.
fn save(
    files: &Files,
    data: &EditorData,
    (block, draft): (Option<String>, &Draft),
) -> Result<Place, Unsaved> {
    let text = files.read_text(&data.file).unwrap_or_default();
    let index = match &block {
        Some(block) => {
            Some(http_requests::draft::find_block(&text, block).ok_or(Unsaved::Changed)?)
        }
        None => None,
    };
    let written = http_requests::draft::write_into(&text, index, draft);
    files.write(&data.file, written.as_bytes()).map_err(|e| Unsaved::Failed(e.to_string()))?;
    let parsed = http_requests::parse(&written);
    let new_block = draft.to_text();
    let index = http_requests::draft::find_block(&written, &new_block)
        .or_else(|| index.or_else(|| parsed.requests.len().checked_sub(1)));
    let label = index.and_then(|i| parsed.requests.get(i)).map(|r| r.label());
    Ok(Place { text: written, index, block: Some(new_block), label })
}

#[cfg(test)]
#[path = "../../tests/unit/application/request_file.rs"]
mod tests;
