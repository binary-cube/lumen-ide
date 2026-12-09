//! What a part wants of the next frames, said while it's drawn (`render_api::FrameWish`): the
//! one way a view, a panel, a bar or a component gets frames — never asked of it afterwards.
//! A part computes it from its own state at the end of its paint (after what the paint itself
//! started: a fade, a job) and hands it to the scene under its name.

use std::time::Instant;

use render_api::Scene;

/// What a part wants of the next frames: now (it moves), at a time of its own (a pause
/// ending, a fade starting: the views are polled then), at a loader's pace (work going on).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Frames {
    /// It moves now: the next frame at the display's pace.
    pub moving: bool,
    /// A frame at a time of its own.
    pub at: Option<Instant>,
    /// Work goes on and a loader turns: frames at a loader's pace.
    pub loading: bool,
}

impl Frames {
    /// Told to `scene` under `by`, the part's name (our code's: a profile, a warning).
    pub fn ask(self, scene: &mut Scene, by: &'static str) {
        if self.moving {
            scene.want_frame(kernel::time::now(), by);
        }
        if let Some(at) = self.at {
            scene.want_frame(at, by);
        }
        if self.loading {
            scene.want_loader(by);
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/frames.rs"]
mod tests;
