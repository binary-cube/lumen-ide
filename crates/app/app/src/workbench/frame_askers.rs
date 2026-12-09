//! What on screen asked for frames, read once by name: each part drawn says it while it's
//! drawn (`Scene::want_frame`, `ui_components::Frames`), and is told here as an [`Asker`] —
//! whether it moves now, and a time of its own it wants a frame at. The one list behind "is
//! something moving?" ([`Workbench::animating`]), a profile's frame causes and the warning
//! for a part that says it moves while nothing on screen changes: none of them names a part.
//! A part not drawn asked nothing: it moves for nobody.

use std::time::Instant;

use super::*;

/// A part asking for frames: its name (our code's, static), whether it moves now, when it
/// wants its next frame on its own (a caret's blink, a fade's end).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Asker {
    pub name: &'static str,
    pub moving: bool,
    pub due: Option<Instant>,
}

impl Workbench {
    /// Each part that asked for frames while the last frame was drawn (a list appearing, a
    /// view at its pace, a window over the editor coming), by its name and its own frame:
    /// moving if it's due. Told to `visit` (the walk stops when it says
    /// [`std::ops::ControlFlow::Break`]). A part not drawn (hidden, covered, closed) asked
    /// nothing.
    pub fn each_frame_asker(
        &self,
        mut visit: impl FnMut(Asker) -> std::ops::ControlFlow<()>,
    ) -> std::ops::ControlFlow<()> {
        let now = kernel::time::now();
        for wished in self.painted_wish.told() {
            // A redraw only (a blink, a clock) never moves, even overdue.
            let moving = !wished.redraw && wished.at <= now;
            visit(Asker { name: wished.by, moving, due: Some(wished.at) })?;
        }
        std::ops::ControlFlow::Continue(())
    }

    /// The names of the parts moving now (a warning's, a test's).
    pub fn moving_parts(&self) -> Vec<&'static str> {
        let mut names = Vec::new();
        let _ = self.each_frame_asker(|a| {
            if a.moving && !names.contains(&a.name) {
                names.push(a.name);
            }
            std::ops::ControlFlow::Continue(())
        });
        names
    }
}

#[cfg(test)]
#[path = "../../tests/unit/workbench/frame_askers.rs"]
mod tests;
