//! A row wider than its room (a path's folders, a strip of chips), scrolled sideways
//! without a bar: the wheel over it moves it (a vertical wheel too, as sideways), never
//! past an end, and each edge hiding something fades with a chip pointing there
//! (curtains with a chevron: [`ds::scroll_hints`]). It starts at its end (a path's last folder, where one is) and
//! keeps to it while it's there: a row made longer stays at its end; scrolled back, it
//! stays where it was put until [`SideScroll::to_end`] (a new row).

use kernel::{Point, Rect, Rgba};
use render_api::Scene;

use crate::ScrollState;
use crate::ds::{self, Axis, Ctx, ScrollHintsSpec};

/// How close to an end counts as there (physical pixels): a fraction of a pixel left by
/// the rounding.
const AT_END: f32 = 0.5;

/// A sideways scroll (physical pixels; see the module's doc).
#[derive(Debug, Clone, Copy)]
pub struct SideScroll {
    state: ScrollState,
    /// Its room, as laid out last.
    room: Rect,
    /// It keeps to its end (laid out there each time).
    at_end: bool,
}

impl Default for SideScroll {
    fn default() -> Self {
        Self { state: ScrollState::default(), room: Rect::default(), at_end: true }
    }
}

impl SideScroll {
    /// Laid out in `room` for a row `content` wide: where the row's start is drawn (whole
    /// pixels). What's drawn is to be clipped to `room` (a layer of its own).
    pub fn lay(&mut self, room: Rect, content: f32) -> f32 {
        self.room = room;
        self.state.set_viewport(room.size.width);
        self.state.measure(0.0, content);
        if self.at_end {
            self.state.scroll_to(self.state.max());
        }
        self.state.origin(room.min_x())
    }

    /// Back at its end, kept there (a new row: a folder gone into).
    pub fn to_end(&mut self) {
        self.at_end = true;
        self.state.scroll_to(self.state.max());
    }

    /// How far it's scrolled from its start.
    pub fn offset(&self) -> f32 {
        self.state.offset()
    }

    /// The row is wider than its room.
    pub fn overflows(&self) -> bool {
        self.state.overflows()
    }

    /// The wheel at `p` (`dx`, `dy`): `None` when it isn't this row's (not over it, or
    /// nothing hidden), else whether it moved. The larger of the two moves it.
    pub fn wheel(&mut self, p: Point, (dx, dy): (f32, f32)) -> Option<bool> {
        if !self.room.contains(p) || !self.overflows() {
            return None;
        }
        let by = if dx.abs() > dy.abs() { dx } else { dy };
        let moved = self.state.scroll_by(by);
        self.at_end = self.state.offset() >= self.state.max() - AT_END;
        Some(moved)
    }

    /// The part of `r` (a piece of the row, as drawn) inside its room: what a click finds.
    pub fn shown(&self, r: Rect) -> Option<Rect> {
        r.intersect(&self.room).filter(|r| r.size.width > 0.0)
    }

    /// The curtains saying it has more beyond an edge (the row slides under them, a chevron
    /// on each), faded into `background`: in a layer of their own over the row's text.
    pub fn hints(
        &self,
        scene: &mut Scene,
        (icons, ctx): (&icons::Icons, &Ctx<'_>),
        background: Rgba,
    ) {
        if !self.overflows() {
            return;
        }
        let offset = self.state.offset();
        let spec = ScrollHintsSpec {
            area: self.room,
            axis: Axis::Horizontal,
            before: offset > AT_END,
            after: offset < self.state.max() - AT_END,
            background,
            chip: false,
        };
        let layer = scene.push_layer(Some(self.room));
        ds::scroll_hints((layer, icons, ctx), spec);
    }
}

#[cfg(test)]
#[path = "../tests/unit/side_scroll.rs"]
mod tests;
