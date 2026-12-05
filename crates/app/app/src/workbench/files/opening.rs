//! Files shown without the window waiting: read on a worker (`file-open`), their tab made
//! when they're here. The viewer that shows a file is chosen there too (it may read its
//! start), and a large file (opened over its bytes) first sends its start, shown at once,
//! its whole document taking that tab's place once its lines are counted — the start is a
//! prefix of the whole, so the cursor and the scroll stay where they are.
//!
//! A proxy: a large file's start stands in its tab for the whole until the whole is here
//! (`Tab::partial`: locked, plain text), then the whole takes its place.
//!
//! A place to go to in it (a definition, a search's result) is kept on its reading and gone
//! to when its whole document is here (`place.rs`). What changes a file's text as soon as
//! it's open (lines replaced) opens it with `open_file`, here and now.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use document::{
    Document, DocumentStorage, TextCheck, decode_as, large_format, open_document, probe_text,
};

use super::place::Place;
use super::{ViewerChoice, viewer_for};
use crate::workbench::Workbench;

/// The worker files are read on.
const OPEN_THREAD: &str = "file-open";

/// The bytes of a large file shown before its lines are counted (whole lines).
const START_BYTES: usize = 256 * 1024;

/// What a file's reading sends.
enum Opened {
    /// A large file's start (plain text, locked).
    Start(Document),
    /// The file: its document, or the viewer showing it in its place (none), or why not.
    Whole(io::Result<(Option<Document>, Option<ViewerChoice>)>),
}

/// A file being read to be shown.
pub(in crate::workbench) struct Opening {
    path: PathBuf,
    read: Receiver<Opened>,
    /// Its start is shown (a tab of it gone since: closed, not made again).
    started: bool,
    /// Its reading ended (its last message taken): let go after this poll.
    done: bool,
    /// Where the cursor goes once its whole document is here.
    then: Option<Place>,
}

impl std::fmt::Debug for Opening {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Opening").field("path", &self.path).finish_non_exhaustive()
    }
}

impl Workbench {
    /// Shows the file in a new tab, or activates the tab where it's already open, without
    /// waiting for it: read on a worker, its tab made when it's here (a large one's start at
    /// once). Without a waker (tests, snapshots): here and now, as [`Self::open_file`].
    pub fn show_file(&mut self, path: &Path) -> io::Result<()> {
        self.show_file_then(path, None)
    }

    /// [`Self::show_file`], the cursor put at `then` once the file's whole text is here (the
    /// latest place asked while it's read).
    pub(in crate::workbench) fn show_file_then(
        &mut self,
        path: &Path,
        then: Option<Place>,
    ) -> io::Result<()> {
        let Some(waker) = self.waker.as_ref().map(|w| Arc::clone(&w.0)) else {
            return self.open_file(path);
        };
        if self.tools.bottom_size == crate::workbench::tools::windows::BottomSize::Full {
            self.tools.bottom_size = crate::workbench::tools::windows::BottomSize::Kept;
            self.layout();
        }
        if !self.exists(path) && self.fetch_to_open(path) {
            return Ok(());
        }
        let path = crate::workbench::simplify_path(self.ports.disk.canonical(path)?);
        let shown = self.tabs.iter().position(|t| t.doc.path() == Some(path.as_path()));
        if let Some(i) = shown {
            self.activate(i);
            // Only its start shown: the place waits for the whole, below.
            if !self.tabs[i].partial {
                return Ok(());
            }
        }
        if let Some(reading) = self.opening.iter_mut().find(|o| o.path == path) {
            reading.then = then.or(reading.then);
            // Its start's tab closed meanwhile: the whole makes a tab of its own.
            if shown.is_none() {
                reading.started = false;
            }
            return Ok(());
        }
        if shown.is_some() {
            return Ok(());
        }
        self.read_in_background(path, (waker, false));
        if let Some(reading) = self.opening.last_mut() {
            reading.then = then;
        }
        Ok(())
    }

    /// Reopens `path` (a session's tab) as [`Self::open_file`] does, except a large file:
    /// its start shown at once, its whole read on a worker (as [`Self::show_file`] reads it),
    /// so a session never waits for gigabytes to be counted or converted.
    pub(in crate::workbench) fn reopen_file(&mut self, path: &Path) -> io::Result<()> {
        let Some(waker) = self.waker.as_ref().map(|w| Arc::clone(&w.0)) else {
            return self.open_file(path);
        };
        let large = matches!(probe_text(path, &*self.ports.disk), Ok(TextCheck::Large));
        let replaced = matches!(
            viewer_for(&self.support.viewers, path),
            Some((_, ui_workbench::ViewerKind::Replace))
        );
        if !large || replaced {
            return self.open_file(path);
        }
        let path = crate::workbench::simplify_path(self.ports.disk.canonical(path)?);
        if let Some(i) = self.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())) {
            self.activate(i);
            return Ok(());
        }
        let Some(start) = start_of(&path, &*self.ports.disk) else {
            return self.open_file(&path);
        };
        self.finish_open(path.clone(), (Some(start), None), true)?;
        self.read_in_background(path, (waker, true));
        Ok(())
    }

    /// `path` read on the worker, its tab made (or its start's filled) at a poll.
    /// `started`: its start is shown already.
    fn read_in_background(&mut self, path: PathBuf, (waker, started): (kernel::Wake, bool)) {
        let viewers = self.support.viewers.clone();
        let disk = Arc::clone(&self.ports.disk);
        let (tx, read) = std::sync::mpsc::channel();
        let reading = path.clone();
        kernel::work::run(OPEN_THREAD, move || {
            let sent = |opened| {
                if tx.send(opened).is_ok() {
                    waker();
                }
            };
            read_file(&reading, (&viewers, &*disk), (started, sent));
        });
        self.opening.push(Opening { path, read, started, done: false, then: None });
    }

    /// The files read meanwhile shown. `true`: a redraw.
    pub(in crate::workbench) fn poll_opening(&mut self) -> bool {
        if self.opening.is_empty() {
            return false;
        }
        let mut arrived = Vec::new();
        for opening in &mut self.opening {
            loop {
                match opening.read.try_recv() {
                    Ok(opened) => arrived.push((opening.path.clone(), opened)),
                    Err(TryRecvError::Empty) => break,
                    // Read whole (its last message taken) or its worker gone.
                    Err(TryRecvError::Disconnected) => {
                        opening.done = true;
                        break;
                    }
                }
            }
        }
        let changed = !arrived.is_empty();
        for (path, opened) in arrived {
            self.opened(path, opened);
        }
        self.opening.retain(|o| !o.done);
        changed
    }

    /// The files being read now.
    pub(in crate::workbench) fn opening_paths(&self) -> impl Iterator<Item = &Path> {
        self.opening.iter().map(|o| o.path.as_path())
    }

    /// What `path`'s reading sent, applied.
    fn opened(&mut self, path: PathBuf, opened: Opened) {
        let shown = self.tabs.iter().position(|t| t.doc.path() == Some(path.as_path()));
        let started = self.opening.iter().any(|o| o.path == path && o.started);
        let whole = matches!(opened, Opened::Whole(Ok((Some(_), _))));
        match opened {
            Opened::Start(doc) => {
                if shown.is_none()
                    && self.finish_open(path.clone(), (Some(doc), None), true).is_ok()
                    && let Some(o) = self.opening.iter_mut().find(|o| o.path == path)
                {
                    o.started = true;
                }
            }
            Opened::Whole(Ok((Some(doc), provider))) if self.has_partial(&path) => {
                self.fill_partial(&path, (doc, provider));
            }
            Opened::Whole(Ok((doc, provider))) => match (shown, doc) {
                // Opened meanwhile another way, or its start's tab closed: left as it is.
                (Some(_), _) => {}
                (None, _) if started => {}
                (None, doc) => {
                    if let Some(doc) = &doc {
                        tracing::info!(path = %path.display(), lines = doc.buffer().line_count(), "file opened");
                    }
                    if let Err(e) = self.finish_open(path.clone(), (doc, provider), false) {
                        self.open_failed(&path, &e);
                    }
                }
            },
            Opened::Whole(Err(e)) => {
                // Its start shown: that tab goes (nothing more can be shown).
                if let Some(i) = shown.filter(|&i| self.tabs[i].partial) {
                    self.close_tab(i);
                }
                // In another group: left locked (never written), its reading over.
                self.open_failed(&path, &e);
            }
        }
        // Its whole text is in a tab now: the place asked for is gone to before the next frame.
        let then = self.opening.iter_mut().find(|o| o.path == path).and_then(|o| o.then.take());
        let shown = self.tabs.iter().any(|t| t.doc.path() == Some(path.as_path()) && !t.partial);
        if let Some(place) = then.filter(|_| whole && shown) {
            self.pending_place = Some((path, place));
        }
    }

    /// A tab (in any group) shows only `path`'s start.
    fn has_partial(&self, path: &Path) -> bool {
        crate::workbench::tab::all_tabs(&self.tabs, &self.editors.groups)
            .any(|t| t.partial && t.doc.path() == Some(path))
    }

    /// `path`'s whole document in the place of its start, in every group showing it: its
    /// `.editorconfig` rules taken, the cursor kept (the start is a prefix of the whole).
    fn fill_partial(&mut self, path: &Path, (mut doc, provider): (Document, Option<ViewerChoice>)) {
        let ruler = crate::workbench::apply_editorconfig(&mut doc, path, &*self.ports.disk);
        let mut viewer = provider.and_then(|p| self.side_viewer(path, p));
        let lines = doc.buffer().line_count();
        let mut doc = Some(doc);
        let tabs = crate::workbench::tab::all_tabs_mut(&mut self.tabs, &mut self.editors.groups);
        for tab in tabs.filter(|t| t.partial && t.doc.path() == Some(path)) {
            // One start per file (a split reads the file whole for itself).
            let Some(mut whole) = doc.take() else { break };
            whole.set_selections(tab.doc.selections().clamp(whole.buffer().len()));
            tab.doc = whole;
            tab.partial = false;
            tab.view.set_ruler(ruler);
            if tab.viewer.is_none() {
                tab.viewer = viewer.take();
            }
        }
        tracing::info!(path = %path.display(), lines, "file opened");
    }

    /// The user told `path` didn't open, and why.
    fn open_failed(&mut self, path: &Path, error: &io::Error) {
        tracing::error!(path = %path.display(), error = %error, "opening failed");
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let message = i18n::tr!("files.open_failed", name = name, reason = error.to_string());
        workbench_model::WorkbenchHost::notify(self, workbench_model::Notification::error(message));
    }
}

/// `path` read (on the worker): the viewer showing it chosen, a large file's start sent
/// first, then the file.
fn read_file(
    path: &Path,
    (viewers, disk): (&[Arc<dyn ui_workbench::ViewerProvider>], &dyn DocumentStorage),
    (started, send): (bool, impl Fn(Opened)),
) {
    let provider = viewer_for(viewers, path);
    if let Some((_, ui_workbench::ViewerKind::Replace)) = &provider {
        send(Opened::Whole(Ok((None, provider))));
        return;
    }
    if !started
        && matches!(probe_text(path, disk), Ok(TextCheck::Large))
        && let Some(start) = start_of(path, disk)
    {
        send(Opened::Start(start));
    }
    let started = kernel::time::now();
    let doc = open_document(path, disk);
    tracing::debug!(path = %path.display(), elapsed = ?kernel::time::since(started), "file read");
    send(Opened::Whole(doc.map(|doc| (Some(doc), provider))));
}

/// A large file's first [`START_BYTES`], cut after its last whole line, as a locked document
/// (`None`: it can't be read so).
fn start_of(path: &Path, disk: &dyn DocumentStorage) -> Option<Document> {
    let (_, head) = disk.head(path, START_BYTES).ok()?;
    let mut decoded = decode_as(&head, large_format(&head).0);
    // Whole lines only (a character cut at its end, with its line, goes).
    let end = decoded.text.rfind('\n').map_or(0, |at| at + 1);
    decoded.text.truncate(end);
    let mut doc = Document::from_decoded(Some(path.to_path_buf()), decoded);
    doc.set_read_only(true);
    Some(doc)
}
