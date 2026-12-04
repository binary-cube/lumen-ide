//! A scrollbar that hides when left alone: it fades in when the content moves or the mouse comes, holds, and fades out.

use super::*;

/// How an auto-hiding bar comes and goes: shown by a scroll, gone soon after the last.
pub(super) const FADE_IN: Duration = Duration::from_millis(120);

pub(super) const HOLD: Duration = Duration::from_millis(600);

pub(super) const FADE_OUT: Duration = Duration::from_millis(200);

/// A fading bar's frames: about 60 a second.
pub(super) const FRAME: Duration = Duration::from_millis(16);

/// When a scrollbar hidden at rest shows (one rule for every one: a list's, a page's, the
/// code editor's): a scroll brings it (fading in), it stays a moment after the last one,
/// then fades out; shown, the pointer on it (or a drag) keeps it; hidden, the pointer
/// doesn't bring it. As the view chose (`by_view`), unless the user's look says otherwise.
/// Its owner paints it at [`Self::opacity_at`] and asks for frames at
/// [`Self::next_frame_at`] (none at rest).
#[derive(Debug, Clone, Copy)]
pub struct AutoHide {
    pub(super) by_view: bool,
    /// How it comes and goes (`kernel::anim::Fade`: touched when scrolled, hovered or let go).
    pub(super) fade: kernel::anim::Fade,
    /// The offset it was last painted with (a change: it was scrolled).
    pub(super) seen: Option<f32>,
    /// The pointer came to it while it showed: kept while it stays.
    pub(super) kept: bool,
}

impl Default for AutoHide {
    fn default() -> Self {
        Self {
            by_view: false,
            fade: kernel::anim::Fade::new(FADE_IN, HOLD, FADE_OUT),
            seen: None,
            kept: false,
        }
    }
}

impl AutoHide {
    /// Hidden at rest when `by_view` (the user's look may say always / never).
    pub fn new(by_view: bool) -> Self {
        Self { by_view, ..Self::default() }
    }

    pub fn set_by_view(&mut self, on: bool) {
        self.by_view = on;
    }

    /// Hidden at rest: as the view chose, unless the user's look says otherwise.
    pub fn hides(&self) -> bool {
        match look().visibility {
            ScrollbarVisibility::ByView => self.by_view,
            ScrollbarVisibility::Always => false,
            ScrollbarVisibility::WhileScrolling => true,
        }
    }

    /// Painted at `offset` at `now`: a scroll (the offset moved) makes it show.
    pub fn observe(&mut self, offset: f32, now: Instant) {
        if self.seen.is_some_and(|o| (o - offset).abs() > 0.5) {
            self.touch(now);
        }
        self.seen = Some(offset);
    }

    /// Something happened to it at `now` (scrolled, let go): it shows (again).
    pub fn touch(&mut self, now: Instant) {
        if self.hides() {
            self.fade.touch(now);
        }
    }

    /// The pointer on it (`hovered`) or not, at `now`; `visible`: it showed before (held
    /// counted); `scrollable`: there's something to scroll. Come to it while it shows: kept;
    /// left: it stays a moment, then goes. Returns whether it was seen (a hidden one
    /// changes nothing seen).
    pub fn pointer(
        &mut self,
        (hovered, visible, scrollable): (bool, bool, bool),
        now: Instant,
    ) -> bool {
        if hovered {
            self.kept |= visible && scrollable;
        } else if std::mem::take(&mut self.kept) {
            self.touch(now);
        }
        visible || !self.hides()
    }

    /// Kept shown: the pointer on it since it showed (`hovered` now), or dragged.
    pub fn held(&self, hovered: bool, dragging: bool) -> bool {
        (self.kept && hovered) || dragging
    }

    /// Seen at `now`: shown, fading in (even at its first instant) or fading out.
    pub fn showing(&self, now: Instant, held: bool) -> bool {
        self.fade.fading_in(now) || self.opacity_at(now, held) > 0.0
    }

    /// How visible it is at `now` (always 1 unless it hides at rest).
    pub fn opacity_at(&self, now: Instant, held: bool) -> f32 {
        if !self.hides() {
            return 1.0;
        }
        self.fade.value(now, held)
    }

    /// When it next needs a frame (fading, or its hold ending); `None`: at rest, shown or
    /// hidden — no frames.
    pub fn next_frame_at(&self, now: Instant, held: bool) -> Option<Instant> {
        if !self.hides() {
            return None;
        }
        if self.fade.fading_in(now) {
            return Some(now + FRAME);
        }
        if held {
            return None;
        }
        // Holding: at its end; fading out: the next frame.
        self.fade.next_frame(now, false).map(|at| if at > now { at } else { now + FRAME })
    }
}
