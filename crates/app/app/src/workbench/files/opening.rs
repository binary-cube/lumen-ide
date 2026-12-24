//! Files shown without the window waiting: read on a worker (`file-open`), their tab made
//! when they're here. The viewer that shows a file is chosen there too (it may read its
//! start), and a large file (opened over its bytes) first sends its start, shown at once,
//! its whole document taking that tab's place once its lines are counted — the start is a
//! prefix of the whole, so the cursor and the scroll stay where they are. A large file's
//! whole is read on a worker of its own (`file-open-large`, seconds long), so the small
//! files shown meanwhile never wait behind it.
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

use languages::SNIFF_BYTES;
use syntax_ts::DocumentSyntax;

use super::place::Place;
use super::{ViewerChoice, viewer_for};
use crate::workbench::Workbench;

/// The worker files are read on.
const OPEN_THREAD: &str = "file-open";

/// The worker a large file's whole is read on (its lines counted, seconds long): apart, so
/// the small files never wait behind it.
const LARGE_OPEN_THREAD: &str = "file-open-large";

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
    /// Browsed: the tab it makes is its group's provisional one (plan 117).
    browsed: bool,
    /// Browsed, and overtaken by a file browsed since: it makes no tab when it's here.
    overtaken: bool,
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
        let Some(waker) = self.from_app.waker.as_ref().map(|w| Arc::clone(&w.0)) else {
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
        if let Some(reading) = self.file_work.opening.iter_mut().find(|o| o.path == path) {
            reading.then = then.or(reading.then);
            // Asked again: no longer a browsed read that the next file browsed overtakes
            // (a browse marks it again right after).
            (reading.browsed, reading.overtaken) = (false, false);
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
        if let Some(reading) = self.file_work.opening.last_mut() {
            reading.then = then;
        }
        Ok(())
    }

    /// Reopens `path` (a session's tab) as [`Self::open_file`] does, except a large file:
    /// its start shown at once, its whole read on a worker (as [`Self::show_file`] reads it),
    /// so a session never waits for gigabytes to be counted or converted.
    pub(in crate::workbench) fn reopen_file(&mut self, path: &Path) -> io::Result<()> {
        let Some(waker) = self.from_app.waker.as_ref().map(|w| Arc::clone(&w.0)) else {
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

    /// Reopens `path` (a session's tab) without reading anything here: a tab holding its
    /// place at once (empty, locked, as a large file's start is shown), given `restoring`;
    /// its file read on the worker, a large one's start first, then the whole (or the viewer
    /// showing it) in that tab's place, with what it had. Without a waker (tests,
    /// snapshots): [`Self::reopen_file`], here and now.
    pub(in crate::workbench) fn hold_place(
        &mut self,
        path: &Path,
        restoring: crate::workbench::Restoring,
    ) -> io::Result<()> {
        let Some(waker) = self.from_app.waker.as_ref().map(|w| Arc::clone(&w.0)) else {
            self.reopen_file(path)?;
            self.restore_tab(restoring);
            return Ok(());
        };
        // Keyed as the tree and `open_file` key it (a link followed, the disk's case).
        let path = crate::workbench::simplify_path(self.ports.disk.canonical(path)?);
        if let Some(i) = self.tabs.iter().position(|t| t.doc.path() == Some(path.as_path())) {
            self.activate(i);
            return Ok(());
        }
        let mut doc = Document::new("");
        doc.mark_saved(path.clone());
        doc.set_read_only(true);
        let font = self.look.code_font.clone();
        let mut tab =
            crate::workbench::Tab::new((doc, kernel::LanguageId::PLAIN_TEXT), (font, None));
        tab.partial = true;
        tab.restoring = Some(restoring);
        self.push_tab(tab);
        self.read_in_background(path, (waker, false));
        // Its tab is made: closed meanwhile, the file makes none of its own.
        if let Some(reading) = self.file_work.opening.last_mut() {
            reading.started = true;
        }
        Ok(())
    }

    /// The active tab given what its session's tab had (opened here and now).
    fn restore_tab(&mut self, restoring: crate::workbench::Restoring) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            apply_restoring(tab, restoring);
        }
    }

    /// `path` read on the worker, its tab made (or its start's filled) at a poll.
    /// `started`: its start is shown already.
    fn read_in_background(&mut self, path: PathBuf, (waker, started): (kernel::Wake, bool)) {
        let viewers = self.support.viewers.clone();
        let disk = Arc::clone(&self.ports.disk);
        let (tx, read) = std::sync::mpsc::channel();
        let reading = path.clone();
        kernel::work::run(OPEN_THREAD, move || {
            let sent = move |opened| {
                if tx.send(opened).is_ok() {
                    waker();
                }
            };
            let Some(provider) = read_file(&reading, (&viewers, &*disk), (started, &sent)) else {
                return;
            };
            kernel::work::run(LARGE_OPEN_THREAD, move || {
                read_whole(&reading, (&*disk, provider), &sent);
            });
        });
        let (browsed, overtaken) = (false, false);
        self.file_work.opening.push(Opening {
            path,
            read,
            started,
            done: false,
            then: None,
            browsed,
            overtaken,
        });
    }

    /// The files read meanwhile shown. `true`: a redraw.
    pub(in crate::workbench) fn poll_opening(&mut self) -> bool {
        if self.file_work.opening.is_empty() {
            return false;
        }
        let mut arrived = Vec::new();
        for opening in &mut self.file_work.opening {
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
        self.file_work.opening.retain(|o| !o.done);
        changed
    }

    /// The files being read now.
    pub(in crate::workbench) fn opening_paths(&self) -> impl Iterator<Item = &Path> {
        self.file_work.opening.iter().map(|o| o.path.as_path())
    }

    /// `path` browsed: its reading (if it's being read) is the browsed one; the others
    /// browsed before it are overtaken.
    pub(in crate::workbench) fn browse_reads(&mut self, path: &Path) {
        for reading in &mut self.file_work.opening {
            if reading.path == path {
                (reading.browsed, reading.overtaken) = (true, false);
            } else if reading.browsed {
                reading.overtaken = true;
            }
        }
    }

    /// `path` asked for itself: its reading (if it's being read) makes its tab whatever is
    /// browsed next.
    pub(in crate::workbench) fn keep_reads(&mut self, path: &Path) {
        for reading in self.file_work.opening.iter_mut().filter(|o| o.path == path) {
            (reading.browsed, reading.overtaken) = (false, false);
        }
    }

    /// What `path`'s reading sent, applied.
    fn opened(&mut self, path: PathBuf, opened: Opened) {
        // A file browsed, overtaken by another since: nothing made (a place it holds, its
        // start's tab, is filled as usual).
        let overtaken = self.file_work.opening.iter().any(|o| o.path == path && o.overtaken);
        if overtaken && !self.has_partial(&path) {
            return;
        }
        let shown = self.tabs.iter().position(|t| t.doc.path() == Some(path.as_path()));
        let started = self.file_work.opening.iter().any(|o| o.path == path && o.started);
        let whole = matches!(opened, Opened::Whole(Ok((Some(_), _))));
        // A browsed read: the tab it makes is the provisional one (said only meanwhile).
        let browsed = self.file_work.opening.iter().any(|o| o.path == path && o.browsed);
        self.file_work.browsing = browsed.then(|| path.clone());
        match opened {
            Opened::Start(doc) if self.has_partial(&path) => self.show_start(&path, doc),
            Opened::Start(doc) => {
                if shown.is_none()
                    && self.finish_open(path.clone(), (Some(doc), None), true).is_ok()
                    && let Some(o) = self.file_work.opening.iter_mut().find(|o| o.path == path)
                {
                    o.started = true;
                }
            }
            Opened::Whole(Ok((Some(doc), provider))) if self.has_partial(&path) => {
                self.fill_partial(&path, (doc, provider));
            }
            Opened::Whole(Ok((None, Some(provider)))) if self.has_partial(&path) => {
                self.view_in_place(&path, provider);
            }
            // Nothing to show it with: the places held for it go.
            Opened::Whole(Ok((None, None))) if self.has_partial(&path) => {
                self.drop_places(&path);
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
                // Its start or its place shown: those tabs go (nothing more can be shown).
                if self.drop_places(&path) {
                    // A session's tab: skipped quietly, as a file gone since is.
                    tracing::warn!(path = %path.display(), error = %e, "can't reopen");
                } else {
                    self.open_failed(&path, &e);
                }
            }
        }
        self.file_work.browsing = None;
        // Its whole text is in a tab now: the place asked for is gone to before the next frame.
        let then =
            self.file_work.opening.iter_mut().find(|o| o.path == path).and_then(|o| o.then.take());
        let shown = self.tabs.iter().any(|t| t.doc.path() == Some(path.as_path()) && !t.partial);
        if let Some(place) = then.filter(|_| whole && shown) {
            self.going_to.place = Some((path, place));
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
        // Its language (a session's place was plain text till now; a large file's text, kept
        // in its file, stays plain) and its module's bar, as `finish_open` gives them.
        let language = (!doc.buffer().is_outside()).then(|| {
            let head = doc.buffer().snapshot().slice(0..SNIFF_BYTES.min(doc.buffer().len()));
            self.support.languages.detect(path, &head)
        });
        let mut toolbar = language.as_ref().and_then(|l| self.toolbar_for(path, Some(l.as_str())));
        let lock = self.lock_for(path);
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
            if let Some(language) = language.clone().filter(|l| tab.syntax.language() != l) {
                tab.syntax = DocumentSyntax::new(language);
            }
            if tab.toolbar.is_none() {
                tab.toolbar = toolbar.take();
            }
            // A session's place: what it had, and its file as seen now.
            if let Some(restoring) = tab.restoring.take() {
                tab.seen_on_disk(&*self.ports.disk);
                apply_restoring(tab, restoring);
            }
            lock_opened(tab, lock);
        }
        tracing::info!(path = %path.display(), lines, "file opened");
    }

    /// A large file's start in the place a session's tab held for it (empty till now): shown
    /// at once, locked, its whole still coming.
    fn show_start(&mut self, path: &Path, start: Document) {
        let tabs = crate::workbench::tab::all_tabs_mut(&mut self.tabs, &mut self.editors.groups);
        let mut start = Some(start);
        for tab in tabs.filter(|t| t.partial && t.doc.path() == Some(path)) {
            if !tab.doc.buffer().is_empty() {
                continue;
            }
            let Some(doc) = start.take() else { break };
            tab.doc = doc;
        }
    }

    /// The viewer showing `path` (an image, a file shown otherwise than as text) in the
    /// place a session's tab held for it, with what that tab had.
    fn view_in_place(&mut self, path: &Path, (provider, kind): ViewerChoice) {
        let mut viewer = match provider.open(path) {
            Ok(viewer) => viewer,
            Err(e) => {
                self.drop_places(path);
                tracing::warn!(path = %path.display(), error = %e, "can't reopen");
                return;
            }
        };
        self.give_sizes(viewer.as_mut());
        viewer.set_data(&self.restored());
        let mut viewer = Some(crate::workbench::TabViewer::new(
            viewer,
            (provider.id(), kind),
            crate::workbench::ViewMode::Preview,
        ));
        let disk = std::sync::Arc::clone(&self.ports.disk);
        let lock = self.lock_for(path);
        let tabs = crate::workbench::tab::all_tabs_mut(&mut self.tabs, &mut self.editors.groups);
        for tab in tabs.filter(|t| t.partial && t.doc.path() == Some(path)) {
            let Some(viewer) = viewer.take() else { break };
            tab.doc.set_read_only(false);
            tab.partial = false;
            tab.viewer = Some(viewer);
            tab.seen_on_disk(&*disk);
            if let Some(restoring) = tab.restoring.take() {
                apply_restoring(tab, restoring);
            }
            lock_opened(tab, lock);
        }
        tracing::info!(path = %path.display(), viewer = provider.id(), "file opened in a viewer");
    }

    /// Whether `path`'s tab, once its file is in it, opens locked (as `lock_on_open` says for
    /// a tab made whole): `Some(read-only on disk)`, or `None`.
    fn lock_for(&self, path: &Path) -> Option<bool> {
        let on_disk = DocumentStorage::read_only(&*self.ports.disk, path);
        let shared = crate::workbench::tab::all_tabs(&self.tabs, &self.editors.groups)
            .any(|t| !t.partial && t.doc.path() == Some(path) && t.locked());
        (on_disk || shared).then_some(on_disk)
    }

    /// The tabs holding `path`'s start or its place, in every group, closed (its file can't
    /// be shown); a group left empty goes, as when its last tab is closed. `true`: some
    /// held a session's place.
    fn drop_places(&mut self, path: &Path) -> bool {
        let held = |t: &crate::workbench::Tab| t.partial && t.doc.path() == Some(path);
        let restoring = crate::workbench::tab::all_tabs(&self.tabs, &self.editors.groups)
            .any(|t| held(t) && t.restoring.is_some());
        while let Some(i) = self.tabs.iter().position(held) {
            self.close_tab(i);
        }
        // The other groups' (the current one's tabs are `self.tabs`).
        let current = self.editors.current;
        let mut emptied = Vec::new();
        for (g, group) in self.editors.groups.iter_mut().enumerate() {
            let before = group.tabs.len();
            if g == current || before == 0 {
                continue;
            }
            group.tabs.retain(|t| !held(t));
            group.active = group.active.min(group.tabs.len().saturating_sub(1));
            if group.tabs.is_empty() {
                emptied.push(g);
            }
        }
        let mut home = current;
        for g in emptied.into_iter().rev() {
            if self.focus_group(g) {
                self.drop_empty_group();
                if g < home {
                    home -= 1;
                }
            }
        }
        self.focus_group(home);
        restoring
    }

    /// The user told `path` didn't open, and why.
    fn open_failed(&mut self, path: &Path, error: &io::Error) {
        tracing::error!(path = %path.display(), error = %error, "opening failed");
        let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
        let message = i18n::tr!("files.open_failed", name = name, reason = error.to_string());
        workbench_model::WorkbenchHost::notify(self, workbench_model::Notification::error(message));
    }
}

/// A tab whose file is now in it, locked as `lock` says ([`Workbench::lock_for`]).
fn lock_opened(tab: &mut crate::workbench::Tab, lock: Option<bool>) {
    if let Some(on_disk) = lock.filter(|_| tab.lockable()) {
        tab.disk_read_only = on_disk;
        tab.set_locked(true);
    }
}

/// What a session's tab had, given to it once its file is here.
fn apply_restoring(tab: &mut crate::workbench::Tab, restoring: crate::workbench::Restoring) {
    if restoring.locked && tab.lockable() {
        tab.set_locked(true);
    }
    if let Some(ratio) = restoring.split
        && let Some(v) = tab.viewer.as_mut()
    {
        v.split = crate::workbench::preview_split::PreviewSplit::new(ratio);
    }
}

/// The viewers to choose from and the disk a file is read from.
type ReadWith<'a> = (&'a [Arc<dyn ui_workbench::ViewerProvider>], &'a dyn DocumentStorage);

/// `path` read (on the worker): the viewer showing it chosen, a large file's start sent
/// first. `Some`: a large file, its whole still to read with that viewer ([`read_whole`], on
/// a worker of its own); `None`: it's sent.
fn read_file(
    path: &Path,
    (viewers, disk): ReadWith<'_>,
    (started, send): (bool, &dyn Fn(Opened)),
) -> Option<Option<ViewerChoice>> {
    let provider = viewer_for(viewers, path);
    let replaced = matches!(&provider, Some((_, ui_workbench::ViewerKind::Replace)));
    let large = !replaced && matches!(probe_text(path, disk), Ok(TextCheck::Large));
    if !large {
        read_whole(path, (disk, provider), send);
        return None;
    }
    if !started && let Some(start) = start_of(path, disk) {
        send(Opened::Start(start));
    }
    Some(provider)
}

/// `path`'s whole read (on the worker) and sent, with the viewer showing it.
fn read_whole(
    path: &Path,
    (disk, provider): (&dyn DocumentStorage, Option<ViewerChoice>),
    send: &dyn Fn(Opened),
) {
    if let Some((_, ui_workbench::ViewerKind::Replace)) = &provider {
        send(Opened::Whole(Ok((None, provider))));
        return;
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

#[cfg(test)]
#[path = "../../../tests/unit/workbench/files/opening.rs"]
mod tests;
