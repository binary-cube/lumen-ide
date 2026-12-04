//! The recordings kept, as the list shows them: listed on a worker when asked (at first, and
//! again when one is written or deleted), a summary read for the clipboard on a worker.

use std::path::PathBuf;

use kernel::work::Work;
use profiling::files::{Listed, RecordingFiles};
use reactive::{Effects, Model, Tracked, Write};
use std::sync::Arc;

use profiling::READ_THREAD as THREAD;

/// What the list knows of the recordings.
#[derive(Debug)]
pub struct Recordings {
    /// Where they're kept (none: nothing to list), and how they're read (the domain's port).
    folder: Option<PathBuf>,
    files: Arc<dyn RecordingFiles>,
    /// The recordings, once listed (`None`: not yet).
    pub rows: Tracked<Option<Vec<Listed>>>,
    /// The latest summary read for the clipboard (the view copies it once seen).
    pub copied: Tracked<Option<String>>,
    /// The listing wanted: its version (each ask a new one; the store runs each once).
    wanted: Tracked<u64>,
    /// The summary wanted: its version and its file.
    copy: Tracked<Option<(u64, PathBuf)>>,
}

/// What reaches the list's model.
#[derive(Debug)]
pub enum RecordingsMessage {
    /// List them (again).
    List,
    /// Listed.
    Listed(Vec<Listed>),
    /// Read this recording's summary for the clipboard.
    Copy(PathBuf),
    /// A summary read (`None`: unreadable).
    Copied(Option<String>),
}

impl Default for Recordings {
    fn default() -> Self {
        Self::new(None, Arc::new(profiling::files::Unwired))
    }
}

impl Recordings {
    pub fn new(folder: Option<PathBuf>, files: Arc<dyn RecordingFiles>) -> Self {
        Self {
            folder,
            files,
            rows: Tracked::default(),
            copied: Tracked::default(),
            wanted: Tracked::default(),
            copy: Tracked::default(),
        }
    }

    /// The list was asked for (its listing started, or done).
    pub fn asked(&self) -> bool {
        *self.wanted.get() > 0 || self.rows.get().is_some()
    }
}

impl Model for Recordings {
    type Message = RecordingsMessage;
    const NAME: &'static str = "profiler-recordings";

    fn apply(&mut self, message: RecordingsMessage, write: &mut Write) {
        match message {
            RecordingsMessage::List => {
                if self.folder.is_none() {
                    self.rows.set(write, Some(Vec::new()));
                    return;
                }
                let next = self.wanted.get() + 1;
                self.wanted.set(write, next);
            }
            RecordingsMessage::Listed(rows) => self.rows.set(write, Some(rows)),
            RecordingsMessage::Copy(path) => {
                let next = self.copy.get().as_ref().map_or(1, |(v, _)| v + 1);
                self.copy.set(write, Some((next, path)));
            }
            RecordingsMessage::Copied(text) => {
                if text.is_some() {
                    self.copied.set(write, text);
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, RecordingsMessage>) {
        // Each version once: the store doesn't start one whose result came back already.
        let wanted = *self.wanted.get();
        if let Some(folder) = self.folder.clone().filter(|_| wanted > 0) {
            let files = Arc::clone(&self.files);
            let job = move || RecordingsMessage::Listed(files.list(&folder));
            let gave = RecordingsMessage::Listed(Vec::new());
            run.start_or(Work::on(THREAD), ("list", wanted), (job, gave));
        }
        if let Some((version, path)) = self.copy.get().clone() {
            let files = Arc::clone(&self.files);
            let job = move || {
                let text = files
                    .read(&path)
                    .ok()
                    .and_then(|t| profiling::Recording::from_json(&t).ok())
                    .map(|r| crate::application::words::as_text(&r, &profiling::summary(&r)));
                RecordingsMessage::Copied(text)
            };
            run.start_or(
                Work::on(THREAD),
                ("copy", version),
                (job, RecordingsMessage::Copied(None)),
            );
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/recordings.rs"]
mod tests;
