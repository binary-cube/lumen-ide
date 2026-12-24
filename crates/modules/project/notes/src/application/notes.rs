//! A project's notes as a model (the component rule), shared by the Notes window and the
//! bars of the pages open (a `reactive::Shared`, one per project, made at its first use):
//! the notebook, every note's metadata and first words, whether they're read, what the
//! pages' search found, and what the disk did for what was asked.
//!
//! - **Reads** are effects on the module's pool, through the disk's port: everything at
//!   first, again when the notebook's file changes on disk; one note when its files do.
//! - **Writes** run one at a time, in the order asked, to their end even if every view
//!   closed (`start_kept_or`); the notebook's waiting write keeps only its latest state. A
//!   change of the notebook on disk while writes are queued is read once they're done (our
//!   own write coming back isn't taken for an older state).
//! - **The pages' search** starts after a quiet (typing), a newer one replacing it.
//! - **What a view asked** comes back in [`NotesModel::done`] with the request's number
//!   it gave, for that view to follow (a note made opened, an attachment's link put).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use kernel::work::{Priority, Work};
use notes_domain::{
    Attachment, Change, Loaded, Node, Note, NoteId, NoteMeta, Notebook, NotesStore, Place, TextHit,
};
use reactive::{Effects, Later, Model, Tracked, Write};

/// The pool the notes are read and written on.
pub const POOL: &str = "notes";
/// How long typing rests before the pages are searched.
const SEARCH_QUIET: Duration = Duration::from_millis(250);

/// A view's request, by the number it gave (0: none followed).
pub type Request = u64;

/// What the disk did for a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// A note made: its main page.
    Created { request: Request, id: NoteId, page: PathBuf },
    /// A page added to a note.
    PageAdded { request: Request, id: NoteId, name: String, page: PathBuf },
    /// Attachments copied in (their names, in the order given; those that failed left out).
    Attached { request: Request, id: NoteId, names: Vec<String> },
    /// Something asked failed: why, for the user.
    Failed { request: Request, why: String },
}

/// A write, run one at a time.
#[derive(Debug, Clone)]
pub(super) enum Job {
    SaveNotebook(Notebook),
    SaveMeta(NoteId, NoteMeta),
    Create { request: Request, id: NoteId, meta: NoteMeta, text: String },
    AddPage { request: Request, id: NoteId, name: String, text: String },
    Attach { request: Request, id: NoteId, items: Vec<Attachment> },
    Trash(Vec<NoteId>),
    DeleteAttachment(NoteId, String),
}

/// What changes the model.
#[derive(Debug)]
pub enum NotesMessage {
    /// Attachment `name` of note `id` deleted for good (shown gone at once).
    DeleteAttachment {
        id: NoteId,
        name: String,
    },
    /// Read everything (the first view shown; asked again).
    Load,
    Loaded(Box<Loaded>),
    /// Files changed on disk (the project's events): what they belong to read again.
    Changed(Vec<PathBuf>),
    /// Notes read again: each, or `None` when it's gone.
    Reread(Vec<(NoteId, Option<Note>)>),
    /// The notebook's file read again (alone: the notes are as they were).
    NotebookRead(Box<Notebook>),
    /// The notebook changed (a move, a folder, a pin, a label); `Refused` is said.
    Apply(Change),
    /// A note made, titled, placed at `at`, its main page holding `text`.
    Create {
        request: Request,
        title: String,
        at: Place,
        text: String,
    },
    /// Note `id`'s metadata changed (its title, color, labels).
    SetMeta(NoteId, NoteMeta),
    /// Nodes deleted: taken out of the notebook, their notes put in the trash.
    Delete {
        nodes: Vec<Node>,
        keep_contents: bool,
    },
    AddPage {
        request: Request,
        id: NoteId,
        name: String,
        text: String,
    },
    Attach {
        request: Request,
        id: NoteId,
        items: Vec<Attachment>,
    },
    /// The pages searched for `words` (none: the search let go).
    Search(Vec<String>),
    Searched {
        version: u64,
        hits: Vec<TextHit>,
    },
    /// A write ended: what it did, if a view asked; the note it failed to make, if any.
    Wrote {
        done: Option<Done>,
        uncreated: Option<NoteId>,
    },
    /// The first read didn't come back (its worker gone): nothing is known of the disk.
    LoadFailed,
}

/// What the pages' search found for its words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextSearch {
    pub words: Vec<String>,
    pub hits: Vec<TextHit>,
    /// The search for these words is going.
    pub searching: bool,
}

/// The model's state.
pub struct NotesModel {
    store: Arc<dyn NotesStore>,
    pub notebook: Tracked<Notebook>,
    pub notes: Tracked<HashMap<NoteId, Note>>,
    /// Read at least once (the views say "no notes" only then).
    pub loaded: Tracked<bool>,
    load_asked: bool,
    loads: u64,
    /// The notebook's file to read again.
    notebook_asked: bool,
    /// Notes to read again.
    reread: HashSet<NoteId>,
    rereads: u64,
    /// A set of notes is being read (the next waits for it: a newer read of the slot would
    /// drop the older's result).
    rereading: bool,
    jobs: VecDeque<Job>,
    writing: bool,
    /// The running write's end, for the writes left if the model is let go meanwhile.
    running: Option<Arc<super::leftover::Turn>>,
    writes: u64,
    /// Everything to read again once the writes are done (a read they made stale).
    load_after_writes: bool,
    /// The notebook's file to read again once the writes are done.
    notebook_after_writes: bool,
    /// A full read runs (a notebook's read waits for it: it reads the notebook too).
    loading: bool,
    /// The writes started when the running full read, notebook read and reread began: one
    /// started since makes their result older than what's shown.
    read_from: (u64, u64, u64),
    /// Changes asked before the first read: applied once the notebook is known (applied to
    /// an empty one, the next save would wipe the file).
    early: Vec<NotesMessage>,
    /// The first read failed: changes are refused (a save would overwrite the file unread).
    blind: bool,
    pub search: Tracked<TextSearch>,
    searches: u64,
    search_asked: bool,
    /// What the disk did for what was asked, in order (each view takes what's its).
    pub done: Tracked<Vec<Done>>,
    /// Moves with every message: the effects run after each (a read or a write asked by a
    /// message that changes nothing shown still starts).
    asked: Tracked<u64>,
}

impl std::fmt::Debug for NotesModel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotesModel").field("notes", &self.notes.get().len()).finish_non_exhaustive()
    }
}

impl NotesModel {
    /// A model reaching the disk through `store`.
    pub fn new(store: Arc<dyn NotesStore>) -> Self {
        Self {
            store,
            notebook: Tracked::default(),
            notes: Tracked::default(),
            loaded: Tracked::default(),
            load_asked: false,
            loads: 0,
            notebook_asked: false,
            reread: HashSet::new(),
            rereads: 0,
            rereading: false,
            jobs: VecDeque::new(),
            writing: false,
            running: None,
            writes: 0,
            load_after_writes: false,
            notebook_after_writes: false,
            loading: false,
            read_from: (0, 0, 0),
            early: Vec::new(),
            blind: false,
            search: Tracked::default(),
            searches: 0,
            search_asked: false,
            done: Tracked::default(),
            asked: Tracked::default(),
        }
    }

    /// The disk it reaches (a page's path, the notes' folder).
    pub fn store(&self) -> &Arc<dyn NotesStore> {
        &self.store
    }

    /// The writes not started yet, to finish without the model (its last view gone).
    pub fn leftover(&self) -> Option<super::leftover::Leftover> {
        if self.jobs.is_empty() {
            return None;
        }
        Some(super::leftover::Leftover {
            store: Arc::clone(&self.store),
            jobs: self.jobs.iter().cloned().collect(),
            after: self.running.clone().filter(|_| self.writing),
        })
    }

    /// Note `id`, as read.
    pub fn note(&self, id: NoteId) -> Option<&Note> {
        self.notes.get().get(&id)
    }

    /// A write queued; the notebook's save waiting last replaced by the latest (one waiting
    /// before another job stays: a note's files are written before the notebook names it).
    fn queue(&mut self, job: Job) {
        if let Job::SaveNotebook(_) = job
            && let Some(waiting @ Job::SaveNotebook(_)) = self.jobs.back_mut()
        {
            *waiting = job;
            return;
        }
        self.jobs.push_back(job);
    }

    /// Something to say back to the view that asked.
    fn tell(&mut self, write: &mut Write, done: Done) {
        self.done.update(write, |all| all.push(done));
    }

    /// The notebook changed by `change`: kept and written; refused, said.
    fn change(&mut self, change: Change, write: &mut Write) {
        if self.blind {
            self.tell(write, Done::Failed { request: 0, why: i18n::t("notes.write_failed") });
            return;
        }
        let mut notebook = self.notebook.get().clone();
        match notebook.apply(change) {
            Ok(()) => {
                self.queue(Job::SaveNotebook(notebook.clone()));
                self.notebook.set(write, notebook);
            }
            Err(why) => {
                tracing::debug!(?why, "a notebook's change was refused");
                self.tell(write, Done::Failed { request: 0, why: refused_text(&why) });
            }
        }
    }

    /// The files at `paths` changed: the notebook read again (later if writes are queued),
    /// or the notes they belong to.
    fn changed(&mut self, paths: &[PathBuf]) {
        let dir = self.store.dir();
        for path in paths {
            let Some(inside) = self.store.inside(path) else {
                // The notes' folder itself (or above it): everything.
                if dir.starts_with(path) {
                    self.ask_load();
                }
                continue;
            };
            let first = inside.split('/').next().unwrap_or_default();
            match NoteId::parse(first).filter(|id| id.to_string() == first) {
                Some(id) => {
                    self.reread.insert(id);
                }
                None if first == notes_domain::NOTEBOOK_FILE => self.ask_notebook(),
                None => {}
            }
        }
    }

    /// Everything read again (once the writes are done, if some are queued).
    fn ask_load(&mut self) {
        if self.writing || !self.jobs.is_empty() {
            self.load_after_writes = true;
        } else {
            self.load_asked = true;
        }
    }

    /// The notebook's file read again — once the writes are done (our own write coming
    /// back is read after it, never taken for an older state).
    fn ask_notebook(&mut self) {
        if self.writing || !self.jobs.is_empty() {
            self.notebook_after_writes = true;
        } else {
            self.notebook_asked = true;
        }
    }

    /// Writes are queued or running: what's read now could be older than what's shown.
    fn writes_pending(&self) -> bool {
        self.writing || !self.jobs.is_empty()
    }

    /// A read begun when `from` writes had started is older than what's shown: a write
    /// waits, or one started since.
    fn stale(&self, from: u64) -> bool {
        self.writes_pending() || self.writes != from
    }
}

/// Why a change was refused, for the user.
fn refused_text(why: &notes_domain::Refused) -> String {
    use notes_domain::Refused;
    let key = match why {
        Refused::IntoItself => "notes.refused_into_itself",
        Refused::Unknown => "notes.refused_gone",
        Refused::Taken | Refused::Full => "notes.refused_full",
        Refused::EmptyName => "notes.refused_empty",
    };
    i18n::t(key)
}

impl NotesModel {
    /// Everything read: kept, and the messages that came before it applied.
    fn loaded_all(&mut self, loaded: Loaded, write: &mut Write) {
        self.loading = false;
        self.blind = false;
        let Loaded { notebook, notes } = loaded;
        self.notebook.set_if_changed(write, notebook);
        let notes: HashMap<NoteId, Note> = notes.into_iter().map(|n| (n.id, n)).collect();
        self.notes.set_if_changed(write, notes);
        self.loaded.set_if_changed(write, true);
        for message in std::mem::take(&mut self.early) {
            self.apply(message, write);
        }
    }

    /// Nothing could be read: blind (every write refused), said once.
    fn load_failed(&mut self, write: &mut Write) {
        self.loading = false;
        if !*self.loaded.get() {
            self.blind = true;
            self.early.clear();
            self.loaded.set(write, true);
            self.tell(write, Done::Failed { request: 0, why: i18n::t("notes.write_failed") });
        }
    }

    /// Notes read again: kept, the gone ones taken out; the notebook read again when one is missing from it or one went.
    fn reread_done(&mut self, read: Vec<(NoteId, Option<Note>)>, write: &mut Write) {
        self.rereading = false;
        let mut gone = Vec::new();
        self.notes.update(write, |notes| {
            for (id, note) in read {
                match note {
                    Some(note) => {
                        notes.insert(id, note);
                    }
                    None => {
                        notes.remove(&id);
                        gone.push(id);
                    }
                }
            }
        });
        // A note gone from disk, or one new there: the notebook read again, placing
        // them from what's on disk (never ours written over a notebook changed with
        // them, a pull bringing both).
        let notebook = self.notebook.get();
        let missing = self.notes.get().keys().any(|id| !notebook.holds(Node::Note(*id)));
        if missing || !gone.is_empty() {
            self.ask_notebook();
        }
    }

    /// A new note: shown at once, written behind.
    fn create(
        &mut self,
        (request, title, text): (Request, String, String),
        at: Place,
        write: &mut Write,
    ) {
        let id = NoteId::of(kernel::id::new_uuid());
        let meta = NoteMeta::new(&title, kernel::clock::unix_now());
        // Shown at once; written behind.
        let note = Note {
            id,
            meta: meta.clone(),
            pages: vec![meta.main.clone()],
            excerpt: notes_domain::excerpt::excerpt(&text, notes_domain::excerpt::EXCERPT),
            attachments: Vec::new(),
        };
        self.jobs.push_back(Job::Create { request, id, meta, text });
        self.notes.update(write, |notes| {
            notes.insert(id, note);
        });
        self.change(Change::AddNote { id, at }, write);
    }

    /// A note's details changed (tidied; unchanged: nothing), written behind.
    fn set_meta(&mut self, id: NoteId, meta: NoteMeta, write: &mut Write) {
        let meta = meta.tidied();
        let Some(note) = self.notes.get().get(&id) else { return };
        if note.meta == (NoteMeta { updated: note.meta.updated, ..meta.clone() }) {
            return;
        }
        let meta = NoteMeta { updated: kernel::clock::unix_now(), ..meta };
        self.notes.update(write, |notes| {
            if let Some(note) = notes.get_mut(&id) {
                note.meta = meta.clone();
            }
        });
        self.queue(Job::SaveMeta(id, meta));
    }

    /// Nodes deleted (a folder's notes kept when asked): their notes trashed behind.
    fn delete(&mut self, nodes: Vec<Node>, keep_contents: bool, write: &mut Write) {
        let notebook = self.notebook.get();
        let mut gone: Vec<NoteId> = Vec::new();
        for node in &nodes {
            match (node, keep_contents) {
                (Node::Folder(_), true) => {}
                (node, _) => gone.extend(notebook.notes_within(*node)),
            }
        }
        self.change(Change::Remove { nodes, keep_contents }, write);
        if !gone.is_empty() {
            self.notes.update(write, |notes| {
                for id in &gone {
                    notes.remove(id);
                }
            });
            self.queue(Job::Trash(gone));
        }
    }

    /// An attachment deleted (read again once deleted: what's left on the disk).
    fn delete_attachment(&mut self, id: NoteId, name: String, write: &mut Write) {
        let mut had = false;
        self.notes.update(write, |notes| {
            if let Some(note) = notes.get_mut(&id) {
                let before = note.attachments.len();
                note.attachments.retain(|a| a.name != name);
                had = note.attachments.len() != before;
            }
        });
        if had {
            self.queue(Job::DeleteAttachment(id, name));
            // Read again once deleted: what's left on the disk.
            self.reread.insert(id);
        }
    }

    /// A write ended: a note not made on the disk not shown either; what it did said; a read waiting for the writes asked.
    fn wrote(&mut self, done: Option<Done>, uncreated: Option<NoteId>, write: &mut Write) {
        self.writing = false;
        if let Some(id) = uncreated {
            // Not made on the disk: not shown either.
            self.notes.update(write, |notes| {
                notes.remove(&id);
            });
            if self.notebook.get().holds(Node::Note(id)) {
                self.change(
                    Change::Remove { nodes: vec![Node::Note(id)], keep_contents: false },
                    write,
                );
            }
        }
        // A page added or a file attached: the note read again (its pages).
        if let Some(Done::PageAdded { id, .. } | Done::Attached { id, .. }) = &done {
            self.reread.insert(*id);
        }
        if let Some(done) = done {
            self.tell(write, done);
        }
        if self.jobs.is_empty() {
            if std::mem::take(&mut self.load_after_writes) {
                self.load_asked = true;
                self.notebook_after_writes = false;
            } else if std::mem::take(&mut self.notebook_after_writes) {
                self.notebook_asked = true;
            }
        }
    }
}

impl Model for NotesModel {
    type Message = NotesMessage;
    const NAME: &'static str = "notes";

    fn apply(&mut self, message: NotesMessage, write: &mut Write) {
        self.asked.update(write, |n| *n = n.wrapping_add(1));
        match message {
            NotesMessage::Load => self.ask_load(),
            message @ (NotesMessage::Apply(_)
            | NotesMessage::Create { .. }
            | NotesMessage::SetMeta(..)
            | NotesMessage::Delete { .. }
            | NotesMessage::AddPage { .. }
            | NotesMessage::Attach { .. }
            | NotesMessage::DeleteAttachment { .. })
                if !*self.loaded.get() =>
            {
                self.early.push(message);
            }
            // Older than a write started since: read again (now, or once the writes end).
            NotesMessage::Loaded(_) if self.stale(self.read_from.0) => {
                self.loading = false;
                self.ask_load();
            }
            NotesMessage::NotebookRead(_) if self.stale(self.read_from.1) => self.ask_notebook(),
            NotesMessage::NotebookRead(notebook) => {
                self.notebook.set_if_changed(write, *notebook);
            }
            NotesMessage::Loaded(loaded) => self.loaded_all(*loaded, write),
            NotesMessage::LoadFailed => self.load_failed(write),
            NotesMessage::Changed(paths) => self.changed(&paths),
            NotesMessage::Reread(read) if self.stale(self.read_from.2) => {
                // Older than a write since (a deletion, a new title): read again after them.
                self.rereading = false;
                self.reread.extend(read.into_iter().map(|(id, _)| id));
            }
            NotesMessage::Reread(read) => self.reread_done(read, write),
            NotesMessage::Apply(change) => self.change(change, write),
            NotesMessage::Create { request, .. } if self.blind => {
                self.tell(write, Done::Failed { request, why: i18n::t("notes.write_failed") });
            }
            NotesMessage::Create { request, title, at, text } => {
                self.create((request, title, text), at, write)
            }
            NotesMessage::SetMeta(id, meta) => self.set_meta(id, meta, write),
            NotesMessage::Delete { nodes, keep_contents } => {
                self.delete(nodes, keep_contents, write)
            }
            // A note gone (deleted while its page stays open): nothing made again for it.
            NotesMessage::AddPage { request, id, .. }
            | NotesMessage::Attach { request, id, .. }
                if !self.notes.get().contains_key(&id) =>
            {
                let why = refused_text(&notes_domain::Refused::Unknown);
                self.tell(write, Done::Failed { request, why });
            }
            NotesMessage::DeleteAttachment { id, name } => self.delete_attachment(id, name, write),
            NotesMessage::AddPage { request, id, name, text } => {
                self.queue(Job::AddPage { request, id, name, text });
            }
            NotesMessage::Attach { request, id, items } => {
                self.queue(Job::Attach { request, id, items });
            }
            NotesMessage::Search(words) => {
                self.searches += 1;
                self.search_asked = !words.is_empty();
                let searching = !words.is_empty();
                self.search
                    .set_if_changed(write, TextSearch { words, hits: Vec::new(), searching });
            }
            NotesMessage::Searched { version, hits } => {
                if version == self.searches {
                    self.search.update(write, |s| {
                        s.hits = hits;
                        s.searching = false;
                    });
                }
            }
            NotesMessage::Wrote { done, uncreated } => self.wrote(done, uncreated, write),
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, NotesMessage>) {
        self.start_write(run);
        if std::mem::take(&mut self.load_asked) {
            self.loads += 1;
            self.loading = true;
            self.read_from.0 = self.writes;
            let store = Arc::clone(&self.store);
            let gave = NotesMessage::LoadFailed;
            let job = move || NotesMessage::Loaded(Box::new(store.load()));
            run.start_or(
                Work::on(POOL).priority(Priority::Soon),
                ("load", self.loads),
                (job, gave),
            );
        }
        if !self.loading && std::mem::take(&mut self.notebook_asked) {
            self.loads += 1;
            self.read_from.1 = self.writes;
            let store = Arc::clone(&self.store);
            let ids: Vec<NoteId> = self.notes.get().keys().copied().collect();
            let gave = NotesMessage::NotebookRead(Box::new(self.notebook.get().clone()));
            let job = move || NotesMessage::NotebookRead(Box::new(store.load_notebook(&ids)));
            run.start_or(Work::on(POOL), ("notebook", self.loads), (job, gave));
        }
        let settled = *self.loaded.get() && !self.loading;
        if settled && !self.rereading && !self.reread.is_empty() && !self.writes_pending() {
            self.rereads += 1;
            self.rereading = true;
            self.read_from.2 = self.writes;
            let ids: Vec<NoteId> = self.reread.drain().collect();
            let store = Arc::clone(&self.store);
            let job = move || {
                NotesMessage::Reread(ids.iter().map(|id| (*id, store.read_note(*id))).collect())
            };
            run.start_or(
                Work::on(POOL),
                ("reread", self.rereads),
                (job, NotesMessage::Reread(Vec::new())),
            );
        }
        if std::mem::take(&mut self.search_asked) {
            let words = self.search.get().words.clone();
            let ids: Vec<NoteId> = self.notes.get().keys().copied().collect();
            let (store, version) = (Arc::clone(&self.store), self.searches);
            let later = Later { delay: SEARCH_QUIET, work: Work::on(POOL) };
            run.start_after(later, ("search", version), move || NotesMessage::Searched {
                version,
                hits: store.search(&ids, &words),
            });
        }
    }
}

impl NotesModel {
    /// The next write started, if none runs.
    fn start_write(&mut self, run: &mut Effects<'_, NotesMessage>) {
        if self.writing {
            return;
        }
        let Some(job) = self.jobs.pop_front() else { return };
        self.writing = true;
        self.writes += 1;
        let store = Arc::clone(&self.store);
        let request = match &job {
            Job::Create { request, .. }
            | Job::AddPage { request, .. }
            | Job::Attach { request, .. } => *request,
            _ => 0,
        };
        let uncreated = match &job {
            Job::Create { id, .. } => Some(*id),
            _ => None,
        };
        let failed = Done::Failed { request, why: i18n::t("notes.write_failed") };
        let gave = NotesMessage::Wrote { done: Some(failed), uncreated };
        let (running, turn) = super::leftover::Running::new();
        self.running = Some(turn);
        let work = move || {
            let _running = running;
            let done = write_job(store.as_ref(), job);
            let uncreated = uncreated.filter(|_| matches!(done, Some(Done::Failed { .. })));
            NotesMessage::Wrote { done, uncreated }
        };
        run.start_kept_or(Work::on(POOL), ("write", self.writes), (work, gave));
    }
}

/// `job` done on the disk: what to tell (a failure said; a write of the notebook or of
/// metadata tells nothing when it works).
pub(super) fn write_job(store: &dyn NotesStore, job: Job) -> Option<Done> {
    let failed = |request: Request, e: std::io::Error| {
        tracing::warn!(error = %e, "a note's file wasn't written");
        Some(Done::Failed {
            request,
            why: i18n::tr!("notes.write_failed_because", reason = e.to_string()),
        })
    };
    match job {
        Job::SaveNotebook(notebook) => {
            store.save_notebook(&notebook).err().and_then(|e| failed(0, e))
        }
        Job::SaveMeta(id, meta) => store.save_meta(id, &meta).err().and_then(|e| failed(0, e)),
        Job::Create { request, id, meta, text } => match store.create_note(id, &meta, &text) {
            Ok(note) => Some(Done::Created { request, id, page: store.page_file(id, note.main()) }),
            Err(e) => failed(request, e),
        },
        Job::AddPage { request, id, name, text } => match store.add_page(id, &name, &text) {
            Ok(name) => {
                let page = store.page_file(id, &name);
                Some(Done::PageAdded { request, id, name, page })
            }
            Err(e) => failed(request, e),
        },
        Job::Attach { request, id, items } => {
            let mut names = Vec::new();
            for item in &items {
                match store.attach(id, item) {
                    Ok(name) => names.push(name),
                    Err(e) => tracing::warn!(error = %e, "a file wasn't attached to a note"),
                }
            }
            if names.is_empty() && !items.is_empty() {
                return Some(Done::Failed { request, why: i18n::t("notes.attach_failed") });
            }
            Some(Done::Attached { request, id, names })
        }
        Job::Trash(ids) => store.trash(&ids).err().and_then(|e| failed(0, e)),
        Job::DeleteAttachment(id, name) => {
            store.delete_attachment(id, &name).err().and_then(|e| failed(0, e))
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/notes.rs"]
mod tests;
