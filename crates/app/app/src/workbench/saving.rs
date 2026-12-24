//! Automatic saving off the UI thread. A tab's text is made ready to write here (cleaned up,
//! encoded: what the document is now), then written on the `file-save` worker — the version
//! before kept first (`FileWillSave`, the local history), the file replaced through a
//! temporary one and synced to the disk, which can take tens of milliseconds, hundreds on
//! Windows while an antivirus holds the file — and told back by a poll: the version written
//! marked saved (typed on meanwhile: still unsaved against it), the others told
//! (`FileSaved`). A file has one save at a time: a save asked while one runs (the user's own)
//! waits for it first; the watcher's report of our own write isn't a change while it runs.
//! A window closing waits for its saves. A large text (written a piece at a time, seconds
//! long) goes to a worker of its own, `file-save-large`, so a small file's save never waits
//! behind it.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use document::{Encoding, LineEnding, PreparedSave};
use kernel::DocumentId;
use workspace::NodeKind;

use super::Workbench;
use super::tab::text_fingerprint;

/// The worker a file's save is written on.
const SAVE_POOL: &str = "file-save";

/// The worker a large text's save is written on (streamed, seconds long): apart, so the
/// small files' saves never wait behind it.
const LARGE_SAVE_POOL: &str = "file-save-large";

/// The worker `contents` are written on: a large text's apart, so a small file's save never
/// waits behind its seconds.
fn save_pool(contents: &document::SaveContents) -> &'static str {
    match contents {
        document::SaveContents::Streamed(_) => LARGE_SAVE_POOL,
        document::SaveContents::Bytes(_) => SAVE_POOL,
    }
}

/// The longest a save asked by the user (or a closing window) waits for one under way.
const WAIT: Duration = Duration::from_secs(10);

/// A save written on the worker.
#[derive(Debug)]
pub(super) struct Written {
    doc: DocumentId,
    path: PathBuf,
    version: u64,
    format: (Encoding, LineEnding),
    /// The encoding it had, when the save made it UTF-8 (the user is told).
    reencoded_from: Option<Encoding>,
    /// What its text was (the other copies of the file compare theirs with it).
    text: u64,
    /// The file as written (its stamp, its length), or why it wasn't.
    result: io::Result<Option<workspace::Stamp>>,
    /// Written elsewhere (Save As): the document takes that path.
    moved: bool,
    /// A large text's, over the file written now (its bytes are its text): the document is
    /// put over it, the file it was over let go.
    reseat: Option<document::TextBuffer>,
}

/// A large text written as its bytes (UTF-8 with `\n` lines) over the file now on disk,
/// mapped and its lines counted here, on the worker.
fn remapped(
    prepared: &PreparedSave,
    disk: &dyn document::DocumentStorage,
) -> Option<document::TextBuffer> {
    let streamed = matches!(prepared.contents, document::SaveContents::Streamed(_));
    if !streamed || prepared.format != (Encoding::Utf8, LineEnding::Lf) {
        return None;
    }
    let source = disk.map(&prepared.path).ok().flatten()?;
    document::TextBuffer::over(source).ok()
}

/// The saves under way.
#[derive(Debug)]
pub(super) struct Saving {
    running: HashSet<PathBuf>,
    done: (Sender<Written>, Receiver<Written>),
    /// The large texts being written (seconds for gigabytes): their document locked meanwhile
    /// (whether it was before kept), their file not to be deleted or moved.
    held: Vec<Held>,
}

/// A large text locked while it's written.
#[derive(Debug)]
struct Held {
    doc: DocumentId,
    path: PathBuf,
    was_locked: bool,
}

impl Default for Saving {
    fn default() -> Self {
        Self { running: HashSet::new(), done: channel(), held: Vec::new() }
    }
}

impl Saving {
    /// A save of `path` under way (its file being written now).
    pub(super) fn is_running(&self, path: &Path) -> bool {
        self.running.contains(path)
    }

    /// A large text written to `path`, or into the folder `path`, now.
    pub(super) fn holds(&self, path: &Path) -> bool {
        self.held.iter().any(|h| h.path.starts_with(path))
    }

    /// A large text of document `doc` being written now.
    pub(super) fn holds_doc(&self, doc: DocumentId) -> bool {
        self.held.iter().any(|h| h.doc == doc)
    }
}

/// A window closing: its saves finished first (never a file left with an older version).
impl Drop for Saving {
    fn drop(&mut self) {
        while !self.running.is_empty() {
            match self.done.1.recv_timeout(WAIT) {
                Ok(written) => {
                    self.running.remove(&written.path);
                }
                Err(_) => break,
            }
        }
    }
}

impl Workbench {
    /// Tab `i`'s text saved on the worker (an automatic save); without a waker (tests:
    /// nothing would take the result), here and now. `false`: not started (a save of its
    /// file under way: the next pause saves what's left).
    pub(super) fn save_in_background(&mut self, i: usize) -> bool {
        self.save_in_background_to(i, None)
    }

    /// [`Self::save_in_background`] to `target` (Save As) or, if absent, its own path. A large
    /// text (over its file) is locked while it's written, its file held (see [`Saving::holds`]).
    pub(super) fn save_in_background_to(&mut self, i: usize, target: Option<PathBuf>) -> bool {
        let Some(waker) = self.from_app.waker.as_ref().map(|w| Arc::clone(&w.0)) else {
            if let Err(e) = self.save_tab(i, target) {
                tracing::warn!(path = ?self.tabs[i].doc.path(), error = %e, "autosave failed");
            }
            return true;
        };
        let tab = &mut self.tabs[i];
        // A large file's start (its rest being read) is never written.
        if tab.partial {
            return false;
        }
        let destination = target.as_deref().or(tab.doc.path());
        if destination.is_some_and(|p| self.saving.running.contains(p)) {
            return false;
        }
        // As the user's own save: the final newline the file's or the setting's.
        let cleanup = tab.doc.save_cleanup();
        tab.doc.set_save_cleanup(cleanup.or_final_newline(crate::final_newline::enabled()));
        let encoding = tab.doc.encoding();
        let moved = target.is_some();
        let prepared = document::prepare_save(&mut tab.doc, target);
        tab.doc.set_save_cleanup(cleanup);
        let prepared = match prepared {
            Ok(prepared) => prepared,
            Err(e) => {
                tracing::warn!(path = ?tab.doc.path(), error = %e, "autosave failed");
                return false;
            }
        };
        let (path, version, format) = (prepared.path.clone(), prepared.version, prepared.format);
        // Its fingerprint taken on the worker (a large text's is gigabytes read).
        let snapshot = tab.doc.buffer().clone();
        let doc = tab.doc.id();
        let large = matches!(prepared.contents, document::SaveContents::Streamed(_));
        if large {
            // Under another save already (a Save As beside its own): the lock it had before both.
            let before = self.saving.held.iter().find(|h| h.doc == doc).map(|h| h.was_locked);
            let was_locked = before.unwrap_or_else(|| tab.doc.is_read_only());
            self.saving.held.push(Held { doc, path: path.clone(), was_locked });
            self.lock_doc(doc, true);
        }
        let reencoded_from = (format.0 != encoding).then_some(encoding);
        self.saving.running.insert(path.clone());
        let (disk, events, tx) =
            (Arc::clone(&self.ports.disk), self.data.events.clone(), self.saving.done.0.clone());
        kernel::work::run(save_pool(&prepared.contents), move || {
            // What's on disk is still the previous version (the local history keeps it).
            if disk.kind(&path) == Some(NodeKind::File) {
                events.publish(&document::events::FileWillSave { path: path.clone() });
            }
            let result = prepared.write_to(&*disk).map(|()| disk.stamp(&path));
            let text = text_fingerprint(snapshot.chunks());
            let reseat = result.is_ok().then(|| remapped(&prepared, &*disk)).flatten();
            let written =
                Written { doc, path, version, format, reencoded_from, text, result, moved, reseat };
            if tx.send(written).is_ok() {
                waker();
            }
        });
        true
    }

    /// The saves written since, told: their versions marked saved, the others told.
    /// `true` if any came.
    pub fn poll_saves(&mut self) -> bool {
        let done: Vec<Written> = self.saving.done.1.try_iter().collect();
        let any = !done.is_empty();
        for written in done {
            self.saved(written);
        }
        any
    }

    /// The saves of `path` under way finished and told (a save of it asked meanwhile: one
    /// at a time, in order).
    pub(super) fn finish_saves_of(&mut self, path: &Path) {
        while self.saving.running.contains(path) {
            match self.saving.done.1.recv_timeout(WAIT) {
                Ok(written) => self.saved(written),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    tracing::warn!(?path, "a save under way didn't finish in time");
                    self.saving.running.remove(path);
                }
            }
        }
    }

    fn saved(&mut self, written: Written) {
        let Written { doc, path, version, format, reencoded_from, text, result, moved, reseat } =
            written;
        self.saving.running.remove(&path);
        // A large text written: unlocked (as it was before), its file let go.
        if let Some(at) = self.saving.held.iter().position(|h| h.doc == doc && h.path == path) {
            let held = self.saving.held.swap_remove(at);
            // The last of its saves to end gives it its lock back.
            if !self.saving.holds_doc(doc) {
                self.lock_doc(doc, held.was_locked);
            }
        }
        let stamp = match result {
            Ok(stamp) => stamp,
            Err(e) => {
                tracing::warn!(?path, error = %e, "autosave failed");
                return;
            }
        };
        tracing::info!(?path, "file saved");
        if let Some((len, _)) = stamp {
            self.data.disk.written(len);
        }
        // Its tab (wherever it is now), still on that file: the version written saved.
        let mut title = None;
        for tab in super::tab::all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
            if tab.doc.id() == doc && (moved || tab.doc.path() == Some(path.as_path())) {
                if moved {
                    tab.doc.set_path(path.clone());
                }
                tab.doc.mark_saved_version(version, format);
                // Typed on meanwhile: kept over the file it was (the next save puts it over).
                if let Some(buffer) = reseat.as_ref().filter(|_| tab.doc.version() == version) {
                    tab.doc.reseat(buffer.clone());
                }
                tab.disk_changed = false;
                tab.disk_stamp = stamp;
                tab.saved_text = Some(text);
                tab.untitled = None;
                title = Some(tab.title());
            }
        }
        self.saved_everywhere(&path, text, format);
        self.data.events.publish(&document::events::FileSaved { path: path.clone() });
        if let (Some(from), Some(name)) = (reencoded_from, title) {
            let message = i18n::tr!("files.saved_as_utf8", name = name, from = from.label());
            workbench_model::WorkbenchHost::notify(
                self,
                workbench_model::Notification::info(message),
            );
        }
    }

    /// Document `doc`'s tabs locked or unlocked (its lock is the document's: every tab of it).
    fn lock_doc(&mut self, doc: DocumentId, locked: bool) {
        for tab in super::tab::all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
            if tab.doc.id() == doc {
                tab.set_locked(locked);
            }
        }
    }

    /// What `path` (or something in it) is under now, as the user is told (an i18n key):
    /// a large file read or saved. `None`: nothing; it can be deleted, moved, renamed.
    pub(super) fn busy_with(&self, path: &Path) -> Option<&'static str> {
        if self.saving.holds(path) {
            return Some("files.busy_saving");
        }
        let reading = |p: &Path| p.starts_with(path);
        let opening = self.opening_paths().any(reading);
        opening.then_some("files.busy_reading")
    }

    /// What tab `i` is under now, shown over it (an i18n key): its large text being written,
    /// or its file's rest being read (its start shown).
    pub(super) fn tab_busy(&self, i: usize) -> Option<&'static str> {
        let tab = self.tabs.get(i)?;
        if self.saving.holds_doc(tab.doc.id()) {
            return Some("files.busy_saving");
        }
        tab.partial.then_some("files.busy_reading")
    }

    /// `path` written with text `text` in `format`: the other copies of the file (in other
    /// groups: they follow the one saved) don't take its report as a change on disk; those
    /// holding the text written are saved too (a save changes no version: their sync wouldn't
    /// run for it).
    pub(super) fn saved_everywhere(
        &mut self,
        path: &Path,
        text: u64,
        format: (Encoding, LineEnding),
    ) {
        for tab in super::tab::all_tabs_mut(&mut self.tabs, &mut self.editors.groups) {
            if tab.doc.path() != Some(path) {
                continue;
            }
            tab.saved_text = Some(text);
            if tab.doc.is_dirty() && text_fingerprint(tab.doc.buffer().chunks()) == text {
                tab.doc.set_encoding(format.0);
                tab.doc.set_line_ending(format.1);
                tab.doc.mark_saved(path.to_path_buf());
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/workbench/saving.rs"]
mod tests;
