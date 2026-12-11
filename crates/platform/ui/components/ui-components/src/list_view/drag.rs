//! A row dragged onto another (a file into a folder): a press on a row, then a move past a few
//! pixels, starts it; the list finds where it would go — the folder under the mouse, a leaf's
//! own folder, the top below the rows; with `ListLook::reorder`, before or after the row under
//! it (its top or bottom edge, a leaf's half) — asks its owner whether that's allowed, lights
//! it (a folder's fill, a line between rows at the row's depth), draws the row being dragged by
//! the mouse (`drag_card`) and scrolls by itself while the mouse is near its top or bottom
//! edge. A closed folder held under it opens by itself after a moment
//! (`ListLook::spring_open`: the tree opens it, the list says when). Released, it says where
//! it went ([`ListEvent::Dropped`]); a press released without moving is a click.

use std::hash::Hash;
use std::time::Instant;

use kernel::{Point, Rect};

use super::{ListEvent, ListSource, ListView, RowKind, Shape};
use crate::viewer::PressMods;

/// The share of a folder's row, at its top and its bottom, that drops before or after it
/// rather than into it (`ListLook::reorder`; a leaf's is half).
const EDGE_SHARE: f32 = 0.25;

/// How far the mouse moves before a press becomes a drag (logical pixels).
const DRAG_START: f32 = 4.0;
/// How near an edge the mouse scrolls the rows while dragging (logical pixels).
const EDGE: f32 = 28.0;
/// How fast the rows scroll there at most (logical pixels a second).
const EDGE_SPEED: f32 = 900.0;
/// The longest step one frame scrolls for (a late frame doesn't jump).
const LONGEST_STEP: f32 = 0.05;

/// Where a dragged row would go.
#[derive(Debug, Clone, PartialEq)]
pub enum DropInto<K> {
    /// Into this folder.
    Folder(K),
    /// The top level (below the rows, a top-level leaf).
    Top,
    /// Just before this row, beside it (`ListLook::reorder`).
    Before(K),
    /// Just after this row, beside it (`ListLook::reorder`; never after an open folder: that's
    /// into it, first).
    After(K),
}

/// A row being dragged: which (its key; its place in the source and the generation it was
/// found for, to draw it), where the mouse is, where it would go, the closed folder held under
/// it and since when, where the line between rows was drawn last.
#[derive(Debug, Clone)]
pub(crate) struct Dragging<K> {
    pub(crate) from: K,
    pub(crate) row: (usize, u64),
    pub(crate) at: Point,
    pub(crate) into: Option<DropInto<K>>,
    pub(crate) held_over: Option<(K, Instant)>,
    pub(crate) line: Option<Rect>,
}

/// What a release did.
#[derive(Debug, Clone, PartialEq)]
pub struct Released<K> {
    /// Something was held (a redraw).
    pub held: bool,
    /// What it did: a drop, or a click's (chosen, opened, folded).
    pub event: Option<ListEvent<K>>,
}

impl<K: Clone + Eq + Hash> ListView<K> {
    /// A press at `p` with `mods` held: on the scrollbar (its thumb taken) or a row (a click
    /// once released, a drag if it moves first). `false`: neither.
    pub(crate) fn press_in<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        (p, mods): (Point, PressMods),
        (source, shape): (&S, &dyn Shape),
    ) -> bool {
        // The mouse took over: a row rested on from the keys isn't told.
        self.resting.forget();
        if self.press_bar(p) {
            return true;
        }
        let Some(n) = self.shown_in(p, shape) else { return false };
        let i = shape.source(n);
        if source.row(i).kind != RowKind::Item {
            return false;
        }
        self.pressed = Some((source.key(i), p, mods));
        true
    }

    /// The mouse held and moved to `p`: the bar dragged, or the row pressed dragged (past a
    /// few pixels) to where `accepts` lets it go. `true`: a redraw.
    pub(crate) fn drag_in<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        p: Point,
        (source, shape): (&S, &dyn Shape),
        accepts: &dyn Fn(&K, &DropInto<K>) -> bool,
    ) -> bool {
        if let Some(moved) = self.drag_bar(p) {
            return moved;
        }
        let Some((from, pressed, _)) = self.pressed.clone() else { return false };
        let start = DRAG_START * self.scale.max(1.0);
        if self.dragging.is_none() && (p.x - pressed.x).abs().max((p.y - pressed.y).abs()) < start {
            return false;
        }
        // A drag leaves an edit (the name kept, as ↵ would).
        self.leave_edit();
        let (row, held_over) = match self.dragging.take() {
            Some(d) => (d.row, d.held_over),
            None => {
                let i = (0..source.len()).find(|&i| source.is_key(i, &from)).unwrap_or_default();
                ((i, source.generation()), None)
            }
        };
        let into = self.drop_into(p, (source, shape)).filter(|into| accepts(&from, into));
        self.drop_target = match &into {
            Some(DropInto::Folder(key)) => Some(key.clone()),
            _ => None,
        };
        // A closed folder under the mouse, held since it first came there.
        let closed = self
            .shown_in(p, shape)
            .filter(|&n| self.look.spring_open.is_some() && shape.folder(n) == Some(false))
            .map(|n| source.key(shape.source(n)))
            .filter(|key| self.drop_target.as_ref() == Some(key));
        let held_over = match (closed, held_over) {
            (Some(key), Some((was, since))) if key == was => Some((was, since)),
            (Some(key), _) => Some((key, kernel::time::now())),
            (None, _) => None,
        };
        self.edge_speed = self.edge_speed_at(p);
        self.dragging = Some(Dragging { from, row, at: p, into, held_over, line: None });
        true
    }

    /// The closed folder held under the drag long enough to open by itself
    /// (`ListLook::spring_open`), at `now`: given once.
    pub(crate) fn spring_due(&mut self, now: Instant) -> Option<K> {
        let wait = self.look.spring_open?;
        let drag = self.dragging.as_mut()?;
        let (_, since) = drag.held_over.as_ref()?;
        if now.saturating_duration_since(*since) < wait {
            return None;
        }
        drag.held_over.take().map(|(key, _)| key)
    }

    /// Where a row dropped at `p` goes: the folder under it, a leaf's own folder, the top
    /// level below the rows or on a top-level leaf; `None`: outside.
    fn drop_into<S: ListSource<Key = K> + ?Sized>(
        &self,
        p: Point,
        (source, shape): (&S, &dyn Shape),
    ) -> Option<DropInto<K>> {
        let Some(n) = self.shown_in(p, shape) else {
            return self.bounds.contains(p).then_some(DropInto::Top);
        };
        if let Some(beside) = self.beside(p, n, (source, shape)) {
            return Some(beside);
        }
        let header = |j: usize| source.row(shape.source(j)).kind == RowKind::Header;
        if shape.folder(n).is_some() || header(n) {
            return Some(DropInto::Folder(source.key(shape.source(n))));
        }
        // Its folder: the nearest row above it, less deep; at the top level, the title above
        // it.
        let depth = shape.depth(n);
        let folder =
            (0..n).rev().find(|&j| if depth > 0 { shape.depth(j) < depth } else { header(j) });
        Some(folder.map_or(DropInto::Top, |j| DropInto::Folder(source.key(shape.source(j)))))
    }

    /// Before or after the row shown `n`th, with the mouse at `p` on its edge
    /// (`ListLook::reorder`): a folder's top or bottom quarter, a leaf's half. `None`: into it.
    fn beside<S: ListSource<Key = K> + ?Sized>(
        &self,
        p: Point,
        n: usize,
        (source, shape): (&S, &dyn Shape),
    ) -> Option<DropInto<K>> {
        if !self.look.reorder {
            return None;
        }
        let row_h = self.height_of(n);
        let (seen, _) = self.drawn.iter().find(|(_, m)| *m == n)?;
        // The row's top, also when its part shows only its bottom.
        let top = if seen.size.height < row_h && seen.min_y() <= self.scrolled.min_y() {
            seen.max_y() - row_h
        } else {
            seen.min_y()
        };
        let share = if row_h > 0.0 { (p.y - top) / row_h } else { 0.5 };
        let folder = shape.folder(n);
        let edge = if folder.is_some() { EDGE_SHARE } else { 0.5 };
        let key = source.key(shape.source(n));
        if share < edge {
            Some(DropInto::Before(key))
        } else if share >= 1.0 - edge && folder != Some(true) {
            Some(DropInto::After(key))
        } else {
            None
        }
    }

    /// How fast the rows scroll with the mouse at `p` (physical pixels a second: up below
    /// zero), nearer an edge faster.
    fn edge_speed_at(&self, p: Point) -> f32 {
        let edge = EDGE * self.scale;
        let area = self.scrolled;
        let most = EDGE_SPEED * self.scale;
        // Beside the list (a row dragged out over something else): it stays still.
        if p.x < area.min_x() || p.x > area.max_x() {
            return 0.0;
        }
        if p.y < area.min_y() + edge {
            -most * ((area.min_y() + edge - p.y) / edge).min(1.0)
        } else if p.y > area.max_y() - edge {
            most * ((p.y - (area.max_y() - edge)) / edge).min(1.0)
        } else {
            0.0
        }
    }

    /// The rows scrolled by the drag near an edge since the last frame (at `now`).
    pub(crate) fn edge_step(&mut self, now: Instant) {
        let last = self.last_step.replace(now);
        if self.dragging.is_none() || self.edge_speed == 0.0 {
            return;
        }
        let Some(last) = last else { return };
        let step = now.saturating_duration_since(last).as_secs_f32().min(LONGEST_STEP);
        self.scroll = (self.scroll + self.edge_speed * step).clamp(0.0, self.most());
    }

    /// The mouse released (see [`Released`]).
    pub(crate) fn release_in<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        (source, shape): (&S, &dyn Shape),
    ) -> Released<K> {
        if self.release_bar() {
            return Released { held: true, event: None };
        }
        let pressed = self.pressed.take();
        self.edge_speed = 0.0;
        if let Some(drag) = self.dragging.take() {
            self.drop_target = None;
            let event = drag.into.map(|into| ListEvent::Dropped { from: drag.from, into });
            return Released { held: true, event };
        }
        let Some((_, at, mods)) = pressed else { return Released { held: false, event: None } };
        Released { held: true, event: self.click_in((at, mods), (source, shape)) }
    }

    /// A row is being dragged.
    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    /// The row being dragged (its key).
    pub fn dragged(&self) -> Option<&K> {
        self.dragging.as_ref().map(|d| &d.from)
    }

    /// The drag given up (its row dropped outside the list, where its owner took it): the
    /// release that follows does nothing.
    pub fn cancel_drag(&mut self) -> Option<K> {
        let drag = self.dragging.take()?;
        self.pressed = None;
        self.drop_target = None;
        self.edge_speed = 0.0;
        Some(drag.from)
    }

    /// It moves by itself now: a folder sliding open or shut, the rows scrolling under a drag
    /// held near an edge (frames wanted).
    pub fn moving(&self) -> bool {
        let now = kernel::time::now();
        let unfolding = self.unfold.is_some_and(|u| u.animating(now));
        let edge = self.dragging.is_some()
            && match self.edge_speed {
                s if s < 0.0 => self.scroll > 0.0,
                s if s > 0.0 => self.scroll < self.most(),
                _ => false,
            };
        unfolding || edge
    }

    /// When it next wants a frame: its scrollbar fading out, a folder held under a drag
    /// opening by itself.
    pub fn next_frame(&self) -> Option<Instant> {
        let spring = self
            .dragging
            .as_ref()
            .and_then(|d| d.held_over.as_ref())
            .zip(self.look.spring_open)
            .map(|((_, since), wait)| *since + wait);
        [self.bar.next_frame(), spring, self.resting.due()].into_iter().flatten().min()
    }

    /// Its own next frame, its scrollbar's apart (the bar asks for those itself): now while it
    /// moves, a folder held under a drag opening, the keys' choice resting.
    pub(super) fn own_frame(&self) -> Option<Instant> {
        if self.moving() {
            return Some(kernel::time::now());
        }
        let spring = self
            .dragging
            .as_ref()
            .and_then(|d| d.held_over.as_ref())
            .zip(self.look.spring_open)
            .map(|((_, since), wait)| *since + wait);
        [spring, self.resting.due()].into_iter().flatten().min()
    }
}
