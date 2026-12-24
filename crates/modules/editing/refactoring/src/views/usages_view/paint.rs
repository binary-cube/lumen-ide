//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::page::{FOOTER_H, HEAD_H, HEAD_MID, NOTE_H, PAGE_MARGINS, PAGE_TOP, WIDE_W};

/// The room the summary takes (logical pixels).
const SUMMARY_ROOM: f32 = 32.0;

impl UsagesView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.finding.set_waker(&ctx.waker);
        }
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        // Rounded like the editor's card it fills (its bottom corners show).
        layer.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));
        let width = px(WIDE_W).min(b.size.width - px(PAGE_MARGINS));
        let x0 = (b.min_x() + (b.size.width - width) / 2.0).round();
        let footer_h = px(FOOTER_H);
        // The page above the keys, scrolled when the group is short.
        let (page_area, mut y) = self.page.begin(b, footer_h, px(PAGE_TOP));
        let layer = ctx.scene.push_layer(Some(page_area));
        let title_font = ds.ui_font(type_scale::DISPLAY_SM).with_weight(Font::SEMIBOLD);
        let small = ds.ui_font(type_scale::SECONDARY);

        // Header: the title, the symbol, `esc`.
        let title = ctx.text.shape_line(&t("refactor.usages_title"), &title_font);
        draw_text(layer, (&title, (x0, y + title_font.size), p.text));
        let name = self.context.as_ref().map_or(String::new(), |c| c.target.name.clone());
        let bx = x0 + title.width + px(space::MD);
        ds::Badge::new(&name).tone(Tone::Accent).paint(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            bx,
            y + px(HEAD_MID),
        );
        let close = x0 + width;
        self.close = ds::keycap(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            ("esc", self.close_hovered),
            (close, y + px(HEAD_MID)),
        );
        y += px(HEAD_H);
        let summary = ctx.text.shape_line(&self.summary(), &small);
        draw_text(
            layer,
            (&summary, (x0, ds::optical_baseline(y, px(NOTE_H), &small)), p.text_muted),
        );
        y += px(SUMMARY_ROOM);

        // The keys, at the bottom; the places above them.
        let foot = Rect::new((b.min_x(), b.max_y() - footer_h), (b.size.width, footer_h));
        let close = t("keys.close");
        let hints: &[ui_kit::KeyHint<'_>] = &[(&["esc"], &close)];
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
