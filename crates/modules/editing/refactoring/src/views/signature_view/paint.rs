//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::page::{FOOTER_H, HEAD_H, NOTE_H, PAGE_MARGINS, PAGE_TOP, WIDE_W};

/// The signature's row, and the room after the notes (logical pixels).
const SIGNATURE_ROW_H: f32 = 50.0;
const NOTES_END: f32 = 28.0;

impl SignatureView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.finding.set_waker(&ctx.waker);
        }
        self.hits.clear();
        self.field_areas.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        // Rounded like the editor's card it fills (its bottom corners show).
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let footer_h = px(FOOTER_H);
        // The page above the keys, scrolled when the group is short.
        let (page_area, y0) = self.page.begin(b, footer_h, px(PAGE_TOP));
        let layer = ctx.scene.push_layer(Some(page_area));
        let width = px(WIDE_W).min(b.size.width - px(PAGE_MARGINS));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let mut y = y0;
        let page = Page {
            x0,
            width,
            small: ds.ui_font(type_scale::SECONDARY),
            code: ds.code_font(0.0),
            icons: ctx.icons,
        };
        self.paint_header(Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, &page, y);
        y += px(HEAD_H);
        self.paint_signature(Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, &page, y);
        y += px(SIGNATURE_ROW_H);
        y = self.paint_params(Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds }, &page, y);

        // The note: invalid names, or how many calls.
        let small = &page.small;
        let note = if self.valid() {
            (PlanList::summary(self.shown.model().plan.get().as_ref()), p.text_muted)
        } else {
            (t("refactor.invalid_params"), p.danger)
        };
        let shaped = ctx.text.shape_line(&note.0, small);
        draw_text(layer, (&shaped, (x0, ds::optical_baseline(y, px(NOTE_H), small)), note.1));
        y += px(NOTES_END);

        // The keys, at the bottom; the calls above them.
        let foot = Rect::new((b.min_x(), b.max_y() - footer_h), (b.size.width, footer_h));
        let (apply, next, cancel) =
            (t("refactor.apply_key"), t("refactor.next_field"), t("refactor.cancel_key"));
        let hints: &[ui_kit::KeyHint<'_>] =
            &[(&["↵"], &apply), (&["⇥"], &next), (&["esc"], &cancel)];
        ds::footer_in_card(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            (foot, radius::CARD),
            hints,
        );
        let bottom = foot.min_y() - px(space::SM);
        let area = self.page.list_area((x0, width), (y, bottom), px(MIN_LIST));
        self.page.paint_bar(ctx.scene, p, ctx.scale);
        let Some(plan) = self.shown.model().plan.get() else { return };
        let root = self.context.as_ref().and_then(|c| c.sources.root());
        self.list.paint(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            (plan, root),
            area,
        );
    }
}
