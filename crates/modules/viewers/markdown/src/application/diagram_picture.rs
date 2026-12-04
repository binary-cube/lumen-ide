//! A diagram's picture as a model (the component rule): one being made for the clipboard
//! or a file, the picture made last, the files being written and what each says once done.
//!
//! Making the picture (2× the diagram) and writing a file are its effects, on the module's
//! render pool. A newer picture asked replaces one not begun. Writes run to their end, the
//! preview closed or not, one at a time in the order asked. One that falls ends its wait: a
//! picture with nothing made, a write said as failed.

use std::cell::Cell;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};
use workbench_model::Notification;

use crate::jobs::RENDER_THREAD;
use crate::mermaid::scene::Scene;
use crate::mermaid::{self as mm, Look};

/// What a picture is for: the clipboard, or a file.
#[derive(Debug, Clone)]
pub enum Export {
    CopyPng,
    SavePng(PathBuf),
}

/// The picture of a diagram: its size, its pixels, its PNG (`None`: none made).
pub type Picture = Option<(u32, u32, Vec<u8>, Vec<u8>)>;

/// The model's state.
#[derive(Default)]
pub struct DiagramPicture {
    asked: Option<(Export, Arc<Scene>, Look)>,
    /// A picture is being made.
    pub making: bool,
    pictures: u64,
    /// The picture made last, and what for (taken once).
    pub made: Tracked<Option<Handoff<(Export, Picture)>>>,
    /// The files asked to be written (one at a time), one going.
    writes: VecDeque<(PathBuf, Vec<u8>)>,
    writing: bool,
    written: u64,
    /// What the writes said, taken at the view's poll.
    notes: Cell<Vec<Notification>>,
    asks: Tracked<u64>,
}

impl std::fmt::Debug for DiagramPicture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiagramPicture").field("making", &self.making).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum PictureMessage {
    /// The picture of `scene` (in `look`) made, for `export`.
    Make(Box<(Export, Arc<Scene>, Look)>),
    Made(u64, Export, Picture),
    /// `bytes` written as `path`.
    Write(PathBuf, Vec<u8>),
    Written(Notification),
}

impl DiagramPicture {
    /// Something is still being made or written.
    pub fn waiting(&self) -> bool {
        self.making || self.writing || !self.writes.is_empty()
    }

    /// What the writes said, taken.
    pub fn take_notes(&self) -> Vec<Notification> {
        self.notes.take()
    }
}

impl Model for DiagramPicture {
    type Message = PictureMessage;
    const NAME: &'static str = "markdown-picture";

    fn apply(&mut self, message: PictureMessage, write: &mut Write) {
        match message {
            PictureMessage::Make(asked) => {
                self.asked = Some(*asked);
                self.making = true;
                self.pictures += 1;
            }
            PictureMessage::Made(n, export, picture) => {
                if n == self.pictures {
                    self.making = false;
                    self.made.set(write, Some(Handoff::new((export, picture))));
                }
            }
            PictureMessage::Write(path, bytes) => self.writes.push_back((path, bytes)),
            PictureMessage::Written(note) => {
                self.writing = false;
                self.notes.get_mut().push(note);
            }
        }
        self.asks.update(write, |n| *n += 1);
    }

    fn effects(&mut self, run: &mut Effects<'_, PictureMessage>) {
        if let Some((export, scene, look)) = self.asked.take() {
            let n = self.pictures;
            let gave = PictureMessage::Made(n, export.clone(), None);
            let job = move || PictureMessage::Made(n, export, mm::picture(&scene, &look, 2.0));
            run.start_or(Work::on(RENDER_THREAD), ("picture", n), (job, gave));
        }
        if self.writing {
            return;
        }
        let Some((path, bytes)) = self.writes.pop_front() else { return };
        self.writing = true;
        self.written += 1;
        let not_saved = || Notification::error(i18n::t("markdown.diagram_not_saved"));
        let gave = PictureMessage::Written(not_saved());
        let job = move || {
            PictureMessage::Written(match web_fetch::local::write(&path, &bytes) {
                Ok(()) => Notification::success(i18n::tr!(
                    "markdown.diagram_saved",
                    path = path.display().to_string()
                )),
                Err(e) => not_saved().with_detail(e.to_string()),
            })
        };
        // A write: it runs even if the preview closes before it begins.
        run.start_kept_or(Work::on(RENDER_THREAD), ("write", self.written), (job, gave));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/diagram_picture.rs"]
mod tests;
