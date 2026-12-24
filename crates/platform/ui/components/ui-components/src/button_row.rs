//! A row of small icon buttons in groups (a bar's tools: a text's formats — bold, italic, a
//! list —, its inserts): each a ghost button lit while it's on, its tooltip its own, a thin
//! line between groups. Drawn from a list its owner keeps (what each is, by an id of the
//! owner's), so the row holds only where it drew them and which is under the mouse. What
//! doesn't fit the room given isn't drawn (its owner offers it elsewhere, or a wider bar).

use kernel::{Point, Rect};

use crate::ds::{self, ButtonKind, ButtonSpec, Pen};
use crate::tooltip::Tip;

/// A button's size (logical pixels).
const SIZE: f32 = ds::button_size::MEDIUM;
/// The room between two buttons, and around a group's line (logical pixels).
const GAP: f32 = 2.0;
const GROUP_GAP: f32 = 6.0;
/// The group line's height (logical pixels).
const LINE_H: f32 = 14.0;

/// A button: its id (the owner's), its icon, its tooltip, its group.
#[derive(Debug, Clone, PartialEq)]
pub struct Item<T> {
    pub id: T,
    pub icon: &'static str,
    pub tip: String,
    pub group: u8,
}

/// The row's state: where each button was drawn, the one under the mouse.
#[derive(Debug, Clone)]
pub struct ButtonRow<T> {
    drawn: Vec<(Rect, T)>,
    hovered: Option<Point>,
}

impl<T> Default for ButtonRow<T> {
    fn default() -> Self {
        Self { drawn: Vec::new(), hovered: None }
    }
}

impl<T: Copy + PartialEq> ButtonRow<T> {
    /// The width `items` take (physical pixels).
    pub fn width(items: &[Item<T>], ctx: &ds::Ctx<'_>) -> f32 {
        let mut w = 0.0;
        let mut group = None;
        for item in items {
            if group.is_some_and(|g| g != item.group) {
                w += ctx.px(GROUP_GAP * 2.0);
            }
            group = Some(item.group);
            w += ctx.px(SIZE + GAP);
        }
        w
    }

    /// The buttons drawn from `x` to at most `end`, centered on `mid` (`on`: lit): where it
    /// ended.
    pub fn paint(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x, mid, end): (f32, f32, f32),
        (items, on): (&[Item<T>], &dyn Fn(T) -> bool),
    ) -> f32 {
        self.drawn.clear();
        let ctx = pen.ds;
        let mut x = x;
        let mut group = None;
        for item in items {
            if group.is_some_and(|g| g != item.group) {
                let at = (x + ctx.px(GROUP_GAP)).round();
                let half = ctx.px(LINE_H) / 2.0;
                if at + ctx.px(SIZE) > end {
                    break;
                }
                ds::Divider::down(at, (mid - half, mid + half)).paint((pen.layer, ctx));
                x += ctx.px(GROUP_GAP * 2.0);
            }
            group = Some(item.group);
            let r = ds::square_button(ctx, (x, mid), SIZE);
            if r.max_x() > end {
                break;
            }
            let hovered = self.hovered.is_some_and(|p| r.contains(p));
            let spec =
                ButtonSpec::new(ButtonKind::Ghost).icon(item.icon).on(on(item.id)).hovered(hovered);
            ds::button(pen, r, spec);
            self.drawn.push((r, item.id));
            x = r.max_x() + ctx.px(GAP);
        }
        x
    }

    /// The button at `p`, as drawn last.
    pub fn at(&self, p: Point) -> Option<T> {
        self.drawn.iter().find(|(r, _)| r.contains(p)).map(|(_, id)| *id)
    }

    /// Where button `id` was drawn last (a menu's anchor).
    pub fn rect_of(&self, id: T) -> Option<Rect> {
        self.drawn.iter().find(|(_, i)| *i == id).map(|(r, _)| *r)
    }

    /// The mouse at `p` (`None`: gone). `true`: another button is lit.
    pub fn hover(&mut self, p: Option<Point>) -> bool {
        let before = self.hovered.and_then(|p| self.at(p));
        self.hovered = p;
        before != p.and_then(|p| self.at(p))
    }

    /// The tooltip of the button at `p`.
    pub fn tooltip_at(&self, p: Point, items: &[Item<T>]) -> Option<Tip> {
        let (r, id) = self.drawn.iter().find(|(r, _)| r.contains(p))?;
        let item = items.iter().find(|i| i.id == *id)?;
        Some(Tip::new(*r, item.tip.clone()))
    }
}

#[cfg(test)]
#[path = "../tests/unit/button_row.rs"]
mod tests;
