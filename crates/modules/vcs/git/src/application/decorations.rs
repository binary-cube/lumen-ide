//! A project's version control decorations as a model (the component rule): `HEAD`, the
//! branch and an operation in progress; per open document its committed text, its changed
//! lines (the gutter's bars), its blame and annotations, when it was last asked for.
//!
//! What it reads is its effects, on the project's own pools (another project's work never
//! waits for them): `HEAD` and the branch looked at (one look at a time, one asked meanwhile
//! after), the committed texts read in a batch on `git-read`, the blames in a batch on
//! `git-blame` (each batch takes what was asked while the one before ran). A new `HEAD` is
//! announced once from the UI thread. The changed lines are found on the gutter diff's own
//! thread: what's to diff waits in its outbox, what was found comes as a message. Nothing
//! here is written from another thread.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use kernel::DocumentId;
use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};
use version_control::{BlameHunk, Commit, HeadChanged, LineChange, Operation, Repository};
use workbench_model::{LineAnnotation, LineMark};

/// The pools: committed texts and `HEAD`, blames (heavier).
pub const READS: &str = "git-read";
pub const BLAMES: &str = "git-blame";

/// How long a document may go unasked (its tab off screen) before what was read for it goes.
pub const UNASKED: std::time::Duration = std::time::Duration::from_secs(300);

/// A document's git state.
#[derive(Debug, Default)]
pub struct Doc {
    /// The committed text and the `HEAD` it was read at.
    pub base: Option<(String, Option<Arc<str>>)>,
    /// The `HEAD` whose text is being read.
    pub pending: Option<String>,
    /// The changed lines (and their marks), for the document version they were found for.
    pub changes: Vec<LineChange>,
    pub marks: Arc<Vec<LineMark>>,
    pub version: Option<u64>,
    /// The document version whose changed lines are being found.
    pub requested: Option<u64>,
    /// The blame annotations are shown in the gutter.
    pub annotate: bool,
    /// The blame of the committed file, and the `HEAD` it's for.
    pub blame: Option<(String, Arc<Vec<BlameHunk>>)>,
    pub blame_pending: bool,
    /// Per line, its annotation; and the document version they match.
    pub annotations: Arc<Vec<Option<LineAnnotation>>>,
    pub annotations_version: Option<u64>,
    /// When it was last asked for (its tab shown, or kept current).
    pub asked: Option<Instant>,
}

impl Doc {
    /// What was read for it let go (the committed text, the blame, its annotations), its
    /// bars and its annotate switch kept: asked again, it's read again in the background.
    fn let_go(&mut self) {
        if self.base.is_none() && self.blame.is_none() && self.pending.is_none() {
            return;
        }
        self.base = None;
        self.pending = None;
        self.blame = None;
        self.blame_pending = false;
        self.annotations = Arc::new(Vec::new());
        self.annotations_version = None;
        // Found again from the text read next (the bars shown meanwhile are these).
        self.version = None;
        self.requested = None;
    }

    /// The memory it holds (bytes): the committed text, the changed lines, the blame and
    /// its annotations.
    pub fn memory(&self) -> u64 {
        use std::mem::size_of;
        let base = self
            .base
            .as_ref()
            .map_or(0, |(head, text)| head.capacity() + text.as_ref().map_or(0, |t| t.len()));
        let changes = self.changes.capacity() * size_of::<LineChange>()
            + self.marks.capacity() * size_of::<LineMark>();
        let blame = self.blame.as_ref().map_or(0, |(head, hunks)| {
            head.capacity()
                + hunks.capacity() * size_of::<BlameHunk>()
                + hunks
                    .iter()
                    .map(|h| {
                        h.commit.id.capacity()
                            + h.commit.author.capacity()
                            + h.commit.summary.capacity()
                    })
                    .sum::<usize>()
        });
        let annotations = self.annotations.capacity() * size_of::<Option<LineAnnotation>>()
            + self.annotations.iter().flatten().map(|a| a.text.capacity()).sum::<usize>();
        (base + changes + blame + annotations) as u64
    }

    /// The commit annotated on `line` (0-based).
    pub fn commit_on(&self, line: usize) -> Option<&Commit> {
        let (_, blame) = self.blame.as_ref()?;
        let index = version_control::blame_lines(&self.changes, blame, line + 1).pop()??;
        Some(&blame.get(index)?.commit)
    }
}

/// What a look at the repository found: `HEAD`, the branch, on a commit, an operation.
#[derive(Debug, Clone, Default)]
pub struct Looked {
    pub head: Option<String>,
    pub branch: Option<String>,
    pub detached: bool,
    pub operation: Option<Operation>,
}

/// A document shown, as the model needs it: which, its path in the repository (`None`:
/// outside it), its version, its lines, when.
#[derive(Debug, Clone)]
pub struct Shown {
    pub id: DocumentId,
    pub path: Option<String>,
    pub version: u64,
    pub lines: usize,
    pub now: Instant,
}

/// The changed lines to find for a document: which, its version, its committed text.
pub type DiffAsk = (DocumentId, u64, Option<Arc<str>>);

/// What the gutter diff found: a document, its version, its changed lines.
pub type Diffed = Vec<(DocumentId, u64, Vec<LineChange>)>;

/// Each line's annotation, from the changed lines, the blame and the lines' count.
pub type Annotate = fn(&[LineChange], &[BlameHunk], usize) -> Vec<Option<LineAnnotation>>;

/// How each changed group of lines is marked, and each line annotated (the service's).
pub struct Looks {
    pub mark: fn(&LineChange) -> LineMark,
    pub annotations: Annotate,
}

/// The model's state.
pub struct Decorated {
    repo: Arc<dyn Repository>,
    looks: Looks,
    pub looked: Looked,
    /// The repository was looked at at least once (the first look announces nothing).
    pub known: bool,
    pub docs: HashMap<DocumentId, Doc>,
    /// When a document was last asked for (any: the editor drew).
    pub last_asked: Option<Instant>,
    /// A look asked, one going, one asked meanwhile.
    look_asked: bool,
    looking: bool,
    look_again: bool,
    looks_started: u64,
    /// The committed texts and the blames to read (path, `HEAD`), the batches going.
    bases: Vec<(DocumentId, String, String)>,
    blames: Vec<(DocumentId, String, String)>,
    reading_bases: bool,
    reading_blames: bool,
    batches: u64,
    /// The documents shown before `HEAD` was known (the latest of each), synced once it is.
    unsynced: Vec<Shown>,
    /// What's to diff, taken by the service (its gutter diff's thread).
    diff_out: Cell<Vec<DiffAsk>>,
    /// A new `HEAD` to announce (taken once, on the UI thread).
    pub announce: Tracked<Option<Handoff<HeadChanged>>>,
    /// Something was read or found: the decorations draw again.
    pub news: Tracked<u64>,
    asks: Tracked<u64>,
}

impl std::fmt::Debug for Decorated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Decorated").field("docs", &self.docs.len()).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum DecoMessage {
    /// `HEAD` and the branch looked at again (a commit, a checkout, another program's).
    Look,
    Looked(u64, Option<Looked>),
    /// A document shown: what it needs read, diffed, annotated.
    Sync(Shown),
    /// The committed texts read: each document, the `HEAD`, the text.
    Bases(Vec<(DocumentId, String, Option<Arc<str>>)>),
    /// The blames read: each document, the `HEAD`, its hunks.
    Blames(Vec<(DocumentId, String, Vec<BlameHunk>)>),
    Diffed(Diffed),
    /// Only these documents kept; those unasked a while let go what was read for them.
    Keep(Vec<DocumentId>),
    /// The annotations of a document shown or hidden (`toggle`: the other way, else shown).
    Annotate(DocumentId, bool),
    /// The model changed as a test says.
    #[cfg(test)]
    Test(Box<dyn FnOnce(&mut Decorated) + Send>),
}

impl Decorated {
    /// The decorations of `repo`, marked and annotated as `looks` says, nothing read yet.
    pub fn new(repo: Arc<dyn Repository>, looks: Looks) -> Self {
        Self {
            repo,
            looks,
            looked: Looked::default(),
            known: false,
            docs: HashMap::new(),
            last_asked: None,
            look_asked: false,
            looking: false,
            look_again: false,
            looks_started: 0,
            bases: Vec::new(),
            blames: Vec::new(),
            reading_bases: false,
            reading_blames: false,
            batches: 0,
            unsynced: Vec::new(),
            diff_out: Cell::new(Vec::new()),
            announce: Tracked::default(),
            news: Tracked::default(),
            asks: Tracked::default(),
        }
    }

    /// The repository.
    pub fn repo(&self) -> &Arc<dyn Repository> {
        &self.repo
    }

    /// What's to diff, taken.
    pub fn take_diffs(&self) -> Vec<DiffAsk> {
        self.diff_out.take()
    }

    fn work(&mut self, write: &mut Write) {
        self.asks.update(write, |n| *n += 1);
    }

    fn sync(&mut self, shown: Shown, write: &mut Write) {
        let Some(head) = self.looked.head.clone() else {
            // Not known yet (or outside a commit): synced once it is, never lost.
            self.unsynced.retain(|s| s.id != shown.id);
            self.unsynced.push(shown);
            return;
        };
        self.last_asked = Some(shown.now);
        let doc = self.docs.entry(shown.id).or_default();
        doc.asked = Some(shown.now);
        let mut asked = false;
        let fresh = doc.base.as_ref().is_some_and(|(h, _)| *h == head);
        let reading = doc.pending.as_deref() == Some(head.as_str());
        if !fresh && !reading {
            let Some(path) = shown.path.clone() else { return };
            self.bases.push((shown.id, path, head.clone()));
            doc.pending = Some(head.clone());
            asked = true;
        }
        if doc.annotate {
            let stale = doc.blame.as_ref().is_none_or(|(h, _)| *h != head);
            if stale
                && !doc.blame_pending
                && let Some(path) = shown.path.clone()
            {
                self.blames.push((shown.id, path, head));
                doc.blame_pending = true;
                asked = true;
            }
        }
        let version = shown.version;
        if doc.annotate
            && doc.version == Some(version)
            && doc.annotations_version != Some(version)
            && let Some((_, blame)) = &doc.blame
        {
            doc.annotations = Arc::new((self.looks.annotations)(&doc.changes, blame, shown.lines));
            doc.annotations_version = Some(version);
        }
        if doc.version != Some(version)
            && doc.requested != Some(version)
            && let Some((_, base)) = &doc.base
        {
            // Found on the gutter diff's thread: the bars follow a moment later.
            doc.requested = Some(version);
            self.diff_out.get_mut().push((shown.id, version, base.clone()));
        }
        if asked {
            self.work(write);
        }
    }
}

impl Decorated {
    /// What the repository's head is now: on a change (a commit, a checkout, a reset) the
    /// branches as they are and the head's move told; the files waiting for a head synced.
    fn looked_now(&mut self, write: &mut Write, looked: Looked) {
        let was = &self.looked;
        let changed = !self.known
            || looked.head != was.head
            || looked.branch != was.branch
            || looked.detached != was.detached
            || looked.operation != was.operation;
        if changed && self.known {
            // A commit, a checkout, a reset: the branches as they are now.
            crate::refs_store::moved(self.repo.root());
            let event = HeadChanged {
                root: self.repo.root().to_path_buf(),
                head: looked.head.clone(),
                branch: looked.branch.clone(),
            };
            self.announce.set(write, Some(Handoff::new(event)));
        }
        self.known = true;
        self.looked = looked;
        if changed {
            self.news.update(write, |n| *n += 1);
        }
        if self.looked.head.is_some() {
            for shown in std::mem::take(&mut self.unsynced) {
                self.sync(shown, write);
            }
        }
    }

    /// Files' changes computed: kept only for the version last asked for (a newer one is
    /// already requested).
    fn diffed(&mut self, write: &mut Write, diffed: Diffed) {
        let mut any = false;
        for (id, version, changes) in diffed {
            // Only for the version last asked for (a newer one is already requested).
            let Some(doc) = self.docs.get_mut(&id).filter(|d| d.requested == Some(version)) else {
                continue;
            };
            doc.marks = Arc::new(changes.iter().map(self.looks.mark).collect());
            doc.changes = changes;
            doc.version = Some(version);
            any = true;
        }
        if any {
            self.news.update(write, |n| *n += 1);
        }
    }
}

impl Model for Decorated {
    type Message = DecoMessage;
    const NAME: &'static str = "git-decorations";

    fn apply(&mut self, message: DecoMessage, write: &mut Write) {
        match message {
            DecoMessage::Look => {
                if self.looking {
                    self.look_again = true;
                } else {
                    self.look_asked = true;
                    self.work(write);
                }
            }
            DecoMessage::Looked(n, looked) => {
                if n != self.looks_started {
                    return;
                }
                self.looking = false;
                if let Some(looked) = looked {
                    self.looked_now(write, looked);
                }
                if std::mem::take(&mut self.look_again) {
                    self.look_asked = true;
                    self.work(write);
                }
            }
            DecoMessage::Sync(shown) => self.sync(shown, write),
            DecoMessage::Bases(read) => {
                self.reading_bases = false;
                for (id, head, text) in read {
                    let Some(d) = self.docs.get_mut(&id) else { continue };
                    d.base = Some((head, text));
                    d.pending = None;
                    d.version = None;
                    d.requested = None;
                }
                self.news.update(write, |n| *n += 1);
                self.work(write);
            }
            DecoMessage::Blames(read) => {
                self.reading_blames = false;
                for (id, head, hunks) in read {
                    let Some(d) = self.docs.get_mut(&id) else { continue };
                    d.blame = Some((head, Arc::new(hunks)));
                    d.blame_pending = false;
                    d.annotations_version = None;
                }
                self.news.update(write, |n| *n += 1);
                self.work(write);
            }
            DecoMessage::Diffed(diffed) => self.diffed(write, diffed),
            DecoMessage::Keep(open) => {
                self.docs.retain(|id, _| open.contains(id));
                self.unsynced.retain(|s| open.contains(&s.id));
                let Some(last) = self.last_asked else { return };
                for doc in self.docs.values_mut() {
                    if doc.asked.is_some_and(|at| last.saturating_duration_since(at) > UNASKED) {
                        doc.let_go();
                    }
                }
            }
            #[cfg(test)]
            DecoMessage::Test(change) => change(self),
            DecoMessage::Annotate(doc, toggle) => {
                let d = self.docs.entry(doc).or_default();
                d.annotate = if toggle { !d.annotate } else { true };
                d.annotations_version = None;
                self.news.update(write, |n| *n += 1);
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, DecoMessage>) {
        if std::mem::take(&mut self.look_asked) {
            self.looking = true;
            self.looks_started += 1;
            let (repo, n) = (Arc::clone(&self.repo), self.looks_started);
            let job = move || {
                let looked = Looked {
                    head: repo.head_id(),
                    branch: repo.branch(),
                    detached: repo.detached(),
                    operation: repo.operation(),
                };
                DecoMessage::Looked(n, Some(looked))
            };
            run.start_or(Work::on(READS), ("look", n), (job, DecoMessage::Looked(n, None)));
        }
        if !self.reading_bases && !self.bases.is_empty() {
            self.reading_bases = true;
            self.batches += 1;
            let (repo, asked) = (Arc::clone(&self.repo), std::mem::take(&mut self.bases));
            let fallen: Vec<_> =
                asked.iter().map(|(id, _, head)| (*id, head.clone(), None)).collect();
            let job = move || {
                let read = asked.into_iter().map(|(id, path, head)| {
                    let text = repo.text_at(&version_control::Revision::Head, &path);
                    if let Some(text) = &text {
                        crate::decorations::count_read(text.len() as u64);
                    }
                    (id, head, text.map(Arc::from))
                });
                DecoMessage::Bases(read.collect())
            };
            run.start_or(
                Work::on(READS),
                ("bases", self.batches),
                (job, DecoMessage::Bases(fallen)),
            );
        }
        if !self.reading_blames && !self.blames.is_empty() {
            self.reading_blames = true;
            self.batches += 1;
            let (repo, asked) = (Arc::clone(&self.repo), std::mem::take(&mut self.blames));
            let fallen: Vec<_> =
                asked.iter().map(|(id, _, head)| (*id, head.clone(), Vec::new())).collect();
            let job = move || {
                let read = asked.into_iter().map(|(id, path, head)| (id, head, repo.blame(&path)));
                DecoMessage::Blames(read.collect())
            };
            run.start_or(
                Work::on(BLAMES),
                ("blames", self.batches),
                (job, DecoMessage::Blames(fallen)),
            );
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/decorations.rs"]
mod tests;
