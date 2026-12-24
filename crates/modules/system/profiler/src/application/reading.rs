//! A recording opened: its file read, summed up and made into its page on a worker, once
//! the view asks (its first paint). The flame graph's nodes are handed to the view once and
//! let go here (never kept twice).

use std::path::PathBuf;

use kernel::work::Work;
use reactive::{Effects, Model, Tracked, Write};
use ui_components::IcicleNode;

use crate::application::prepared::{self, Prepared};
use profiling::READ_THREAD as THREAD;

/// A recording's page, as read.
pub struct Reading {
    path: PathBuf,
    /// How it's read (the domain's port).
    files: std::sync::Arc<dyn profiling::files::RecordingFiles>,
    /// The page made from it (`None`: not yet), or why it couldn't be read.
    pub read: Tracked<Option<Result<Box<Prepared>, String>>>,
    /// The flame graph's nodes, until the view took them.
    pub flame: Tracked<Option<Vec<IcicleNode>>>,
    asked: Tracked<bool>,
}

impl std::fmt::Debug for Reading {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reading").field("path", &self.path).finish_non_exhaustive()
    }
}

/// What reaches a recording's model.
pub enum ReadingMessage {
    /// Read it (once).
    Ask,
    /// Read (or why not).
    Read(Result<Box<Prepared>, String>),
    /// The view took the flame graph's nodes.
    FlameTaken,
}

impl Reading {
    pub fn new(path: PathBuf, files: std::sync::Arc<dyn profiling::files::RecordingFiles>) -> Self {
        Self {
            path,
            files,
            read: Tracked::default(),
            flame: Tracked::default(),
            asked: Tracked::default(),
        }
    }

    /// The view asked it to be read.
    pub fn asked(&self) -> bool {
        *self.asked.get()
    }

    /// Its file is being read.
    pub fn busy(&self) -> bool {
        *self.asked.get() && self.read.get().is_none()
    }
}

impl Model for Reading {
    type Message = ReadingMessage;
    const NAME: &'static str = "profiler-reading";

    fn apply(&mut self, message: ReadingMessage, write: &mut Write) {
        match message {
            ReadingMessage::Ask => self.asked.set_if_changed(write, true),
            ReadingMessage::Read(Ok(mut page)) => {
                self.flame.set(write, Some(std::mem::take(&mut page.flame_nodes)));
                self.read.set(write, Some(Ok(page)));
            }
            ReadingMessage::Read(Err(why)) => self.read.set(write, Some(Err(why))),
            ReadingMessage::FlameTaken => {
                if self.flame.get().is_some() {
                    self.flame.set(write, None);
                }
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ReadingMessage>) {
        if !self.busy() {
            return;
        }
        let (path, files) = (self.path.clone(), std::sync::Arc::clone(&self.files));
        let gave = ReadingMessage::Read(Err(i18n::t("profiler.read_stopped")));
        let job = move || {
            let read = files.read(&path).map_err(|why| why.to_string()).and_then(|text| {
                let recording = profiling::Recording::from_json(&text)?;
                let summary = profiling::summary(&recording);
                Ok(Box::new(prepared::prepare(&recording, &summary)))
            });
            ReadingMessage::Read(read)
        };
        run.start_or(Work::on(THREAD), ("read", 1), (job, gave));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/reading.rs"]
mod tests;
