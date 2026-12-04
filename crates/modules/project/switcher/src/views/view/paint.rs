//! Drawing the view: what it shows, laid out from its state.

use super::*;

impl SwitcherView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let b = ctx.bounds;
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let px = |v: f32| ds.px(v);
        self.cards.clear();
        let ViewerPaint { text, scene, icons, .. } = ctx;
        let layer = scene.push_layer(Some(b));
        let field = Rect::new(
            (b.min_x() + px(PAD), b.min_y() + px(PAD)),
            (b.size.width - 2.0 * px(PAD), px(FIELD_H)),
        );
        let placeholder = i18n::t("projects.filter");
        let focused = self.controls.focused() == Some(FILTER);
        self.filter.paint(&mut Pen { layer, text, icons, ds: &ds }, (field, focused), &placeholder);
        let top = field.max_y() + px(GAP);
        if self.shown.is_empty() {
            let area = Rect::new((b.min_x(), top), (b.size.width, b.max_y() - top));
            let none = if self.projects.len() < 2 { "projects.only_this" } else { "projects.none" };
            ds::empty_state(&mut Pen { layer, text, icons, ds: &ds }, area, (&i18n::t(none), None));
            return;
        }
        let card_w =
            ((field.size.width - px(GAP) * (COLUMNS as f32 - 1.0)) / COLUMNS as f32).floor();
        let card_h = Self::card_height(card_w / ds.scale) * ds.scale;
        let first = self.first_row * COLUMNS;
        let visible: Vec<(usize, usize)> =
            self.shown.iter().copied().enumerate().skip(first).take(ROWS * COLUMNS).collect();
        for (at, i) in visible {
            let slot = at - first;
            let (row, column) = (slot / COLUMNS, slot % COLUMNS);
            let r = Rect::new(
                (
                    (field.min_x() + column as f32 * (card_w + px(GAP))).round(),
                    (top + row as f32 * (card_h + px(GAP))).round(),
                ),
                (card_w, card_h),
            );
            let lit = (at == self.selected, self.hover == Some(at));
            let project = self.projects[i].clone();
            self.paint_card(&mut Pen { layer, text, icons, ds: &ds }, r, (&project, lit));
            self.cards.push((r, at));
        }
    }
}
