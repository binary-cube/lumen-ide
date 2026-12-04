//! An image file as a model (the component rule): the decode asked (the long side it needs)
//! and the one running, what was decoded last, the save running (the turn it writes) and how
//! the last one ended.
//!
//! Decoding and saving are its effects, on the module's pool, through the disk's port. A
//! newer decode replaces one not begun (an older one's answer is let go); one that falls is
//! said as unreadable. A save runs to its end, the view closed or not, and a view closing
//! while it runs waits for it (at most a while: never a quit cutting it short).

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use image_decode::{Decoded, Transform};
use kernel::sync::Locked;
use kernel::work::Work;
use reactive::{Effects, Handoff, Model, Tracked, Write};
use viewer_image_infra::ImageDisk;

/// A decode's answer: the image at a long side, or why not.
pub type Decode = (u32, Result<Decoded, String>);

/// Why a save didn't go: the format can't hold one image turned (an animation, an icon of
/// several sizes), or the error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveFailure {
    pub unsupported: bool,
    pub error: String,
}

/// A save's end, waited for by a view closing while it runs.
#[derive(Debug, Default)]
pub struct SaveDone {
    done: Mutex<bool>,
    ended: Condvar,
}

impl SaveDone {
    fn end(&self) {
        *self.done.locked() = true;
        self.ended.notify_all();
    }

    /// Waits until the save ended, at most `longest`.
    pub fn wait(&self, longest: Duration) {
        let done = self.done.locked();
        let _ = self.ended.wait_timeout_while(done, longest, |done| !*done);
    }
}

/// The model's state.
pub struct ImageFile {
    disk: Arc<dyn ImageDisk>,
    path: PathBuf,
    svg: bool,
    /// The long side to decode, asked and not started yet; the one running.
    asked: Option<u32>,
    pub decoding: Option<u32>,
    /// What was decoded last (taken once by the view).
    pub decoded: Tracked<Option<Handoff<Decode>>>,
    /// The turn being written, and its end.
    pub saving: Option<(Transform, Arc<SaveDone>)>,
    save_asked: bool,
    /// How the last save ended: the turn written and the file's new size, or why not.
    pub saved: Tracked<Option<(Transform, Result<u64, SaveFailure>)>>,
    /// Decodes counted (a newer one's answer is kept), saves counted.
    decodes: Tracked<u64>,
    saves: u64,
}

impl std::fmt::Debug for ImageFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageFile").field("decoding", &self.decoding).finish_non_exhaustive()
    }
}

/// What changes it.
pub enum ImageMessage {
    /// The image decoded to fit this long side.
    Decode(u32),
    /// Decode `n`'s answer.
    Decoded(u64, Decode),
    /// What was decoded let go (the view unseen a while): a decode still queued with it.
    Forget,
    /// This turn written to the file.
    Save(Transform),
    Saved(Transform, Result<u64, SaveFailure>),
}

impl ImageFile {
    /// The image at `path` (an SVG: drawn at any side), reached through `disk`.
    pub fn new(disk: Arc<dyn ImageDisk>, path: PathBuf, svg: bool) -> Self {
        Self {
            disk,
            path,
            svg,
            asked: None,
            decoding: None,
            decoded: Tracked::default(),
            saving: None,
            save_asked: false,
            saved: Tracked::default(),
            decodes: Tracked::default(),
            saves: 0,
        }
    }
}

impl Model for ImageFile {
    type Message = ImageMessage;
    const NAME: &'static str = "image-file";

    fn apply(&mut self, message: ImageMessage, write: &mut Write) {
        match message {
            ImageMessage::Decode(side) => {
                self.asked = Some(side);
                self.decoding = Some(side);
                self.decodes.update(write, |n| *n += 1);
            }
            ImageMessage::Decoded(n, decode) => {
                if n != *self.decodes.get() {
                    return;
                }
                self.decoding = None;
                self.decoded.set(write, Some(Handoff::new(decode)));
            }
            ImageMessage::Forget => {
                self.asked = None;
                self.decoding = None;
                self.decodes.update(write, |n| *n += 1);
            }
            ImageMessage::Save(transform) => {
                self.saving = Some((transform, Arc::default()));
                self.save_asked = true;
                self.saves += 1;
                self.decodes.update(write, |n| *n += 1);
            }
            ImageMessage::Saved(transform, result) => {
                if let Some((_, done)) = self.saving.take() {
                    done.end();
                }
                // The file is the new base: what was decoded of the old one goes.
                if result.is_ok() {
                    self.decoded.set(write, None);
                    self.decodes.update(write, |n| *n += 1);
                }
                self.saved.set(write, Some((transform, result)));
            }
        }
    }

    fn effects(&mut self, run: &mut Effects<'_, ImageMessage>) {
        if std::mem::take(&mut self.save_asked)
            && let Some((transform, _)) = self.saving
        {
            let (disk, path) = (Arc::clone(&self.disk), self.path.clone());
            let job = move || {
                let result = disk.save(&path, transform).map_err(|e| SaveFailure {
                    unsupported: e.kind() == std::io::ErrorKind::Unsupported,
                    error: e.to_string(),
                });
                ImageMessage::Saved(transform, result)
            };
            let stopped = SaveFailure { unsupported: false, error: "the save stopped".into() };
            let gave = ImageMessage::Saved(transform, Err(stopped));
            // A write: it runs to its end, the view closed or not.
            run.start_kept_or(Work::on(crate::DECODE_POOL), ("save", self.saves), (job, gave));
        }
        let Some(side) = self.asked.take() else { return };
        let (disk, path, svg, n) =
            (Arc::clone(&self.disk), self.path.clone(), self.svg, *self.decodes.get());
        let job = move || {
            // The file read: counted on the module's row (its disk).
            crate::DISK.read(disk.size(&path));
            ImageMessage::Decoded(
                n,
                (side, disk.decode(&path, (side, svg)).map_err(|e| e.to_string())),
            )
        };
        let gave = ImageMessage::Decoded(n, (side, Err("the decoder stopped".into())));
        run.start_or(Work::on(crate::DECODE_POOL), ("decode", n), (job, gave));
    }
}

#[cfg(test)]
#[path = "../../tests/unit/application/image_file.rs"]
mod tests;
