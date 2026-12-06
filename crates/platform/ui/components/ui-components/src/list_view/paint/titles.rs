//! A list's titles drawn (`RowKind::Header`, a note too): the text as `HeaderLook` says, the
//! highlight of one chosen by the keys (`HeaderLook::chosen`), a drop's target, the chevron
//! of one that folds (folded only, or always), and its decorations before the chevron (a
//! section's "New group").

use std::hash::Hash;

use kernel::Rect;
use text_layout::Font;

use super::super::{HeaderLook, ListView, Row, RowIcon, RowKind};
use super::parts::decorate;
use super::{Frame, GAP, HEADER_CHEVRON, HEADER_ICON, HEADER_ICON_GAP, RIGHT_PAD, target};
use crate::ds::{self, Pen};
use crate::tree;

/// Where a title is and how it shows: its place among the rows shown, its rect, depth and
/// fold; its highlight when chosen; whether a drop would go into it.
pub(super) struct TitleAt {
    pub(super) n: usize,
    pub(super) rect: Rect,
    pub(super) depth: usize,
    pub(super) folder: Option<bool>,
    pub(super) chosen: Option<ds::RowHighlight>,
    pub(super) target: bool,
}

impl<K: Clone + Eq + Hash> ListView<K> {
    /// Title `at` (showing `row`) drawn as the list's titles look.
    pub(super) fn paint_title(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (row, at): (&Row<'_>, TitleAt),
        frame: &Frame,
    ) {
        let ctx = pen.ds;
        let look = self.look.headers;
        let TitleAt { n, rect, depth, folder, chosen, target: is_target } = at;
        // Its highlight starts halfway into the room above its text.
        let mut band = frame.layout.pill(self.bounds, rect.min_y());
        let from = rect.min_y() + ctx.px(look.text_top / 2.0).max(frame.layout.line);
        band.size.height = rect.max_y() - frame.layout.line - from;
        band.origin.y = from;
        let radius = frame.layout.pill_radius() / ctx.scale;
        if let Some(lit) = chosen {
            lit.radius(radius).paint(pen.layer, ctx, band);
        }
        if is_target {
            target(ctx).radius(radius).paint(pen.layer, ctx, band);
        }
        header(pen, (row, &look), (rect, depth));
        let hovered = self.hovered == Some(n);
        let mut right = rect.max_x() - ctx.px(RIGHT_PAD);
        if let Some(open) = folder.filter(|open| !open || look.chevron_always) {
            let size = ctx.px(HEADER_CHEVRON);
            let at = Rect::new(
                ((right - size).round(), (band.center().y - size / 2.0).round()),
                (size, size),
            );
            let p = ctx.palette;
            let color = if hovered { p.text } else { p.text_muted };
            tree::chevron((pen.layer, pen.icons), at, (open, color));
            right = at.min_x() - ctx.px(GAP);
        }
        // Its actions before the chevron, right to left.
        for (k, d) in row.decorations.iter().enumerate() {
            let drawn = decorate(pen, d, (right, band.center().y));
            if drawn.size.width > 0.0 {
                let span =
                    Rect::new((drawn.min_x(), band.min_y()), (drawn.size.width, band.size.height));
                self.decorations_drawn.push((span, n, k));
                right = drawn.min_x() - ctx.px(GAP);
            }
        }
    }
}

/// A title's text (and its icon) in `rect`, as `look` says: below the room it keeps above.
pub(super) fn header(
    pen: &mut Pen<'_, '_>,
    (row, look): (&Row<'_>, &HeaderLook),
    (rect, depth): (Rect, usize),
) {
    let ctx = pen.ds;
    let _told = tree::item(tree::Item {
        name: row.label,
        bounds: rect,
        level: depth,
        expanded: None,
        selected: false,
    });
    let font = ctx.ui_font(look.font);
    let font = if row.kind == RowKind::Header { font.with_weight(Font::SEMIBOLD) } else { font };
    let top = rect.min_y() + ctx.px(look.text_top);
    let height = (rect.max_y() - top).max(0.0);
    let mut x = rect.min_x() + ctx.px(look.pad);
    if let RowIcon::Icon { id, color } = row.icon {
        let size = ctx.px(HEADER_ICON);
        let at = Rect::new((x, (top + (height - size) / 2.0).round()), (size, size));
        ui_kit::draw_icon((pen.layer, pen.icons), (id, at, color));
        x += size + ctx.px(HEADER_ICON_GAP);
    }
    let room = (rect.max_x() - ctx.px(RIGHT_PAD) - x).max(0.0);
    let at = (x, ds::optical_baseline(top, height, &font));
    let muted = ctx.palette.text_muted;
    ds::draw_ellipsized((pen.layer, pen.text), (row.label, &font, muted), (at, room));
}
