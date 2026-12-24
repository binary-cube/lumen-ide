//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::type_scale;

/// Between the question's buttons (logical pixels).
const BUTTON_GAP: f32 = 10.0;

impl ConfirmView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, .. } = ctx;
        let Some(question) = &self.question else { return };
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        let layer = scene.push_layer(Some(b));
        let left = b.min_x() + px(PAD);
        let right = b.max_x() - px(PAD);
        let font = ds.ui_font(type_scale::BODY);
        let width = (right - left).max(0.0);
        let key = width as u32;
        if self.lines.as_ref().is_none_or(|(at, _)| *at != key) {
            self.lines = Some((key, ds::wrap(text, (&question.body, &font), (width, LINES))));
        }
        let mut y = b.min_y() + px(TOP);
        for line in self.lines.as_ref().map_or(&[][..], |(_, l)| l.as_slice()) {
            let base = ds::optical_baseline(y, px(LINE_H), &font);
            draw_text(layer, (&text.shape_line(line, &font), (left.round(), base), p.text_muted));
            y += px(LINE_H);
        }
        let cancel = t("tasks.cancel");
        let bw = ds::primary_width(text, &ds, &[&cancel, &question.button]);
        let bh = px(ds::BUTTON_H);
        let by = b.max_y() - px(FOOTER_H) + (px(FOOTER_H) - bh) / 2.0;
        let yes = Rect::new((right - bw, by), (bw, bh));
        let no = Rect::new((yes.min_x() - px(BUTTON_GAP) - bw, by), (bw, bh));
        ds::secondary_button(
            &mut Pen { layer, text, icons: ctx.icons, ds: &ds },
            (no, &cancel),
            (true, self.hover == Some(Hit::No)),
        );
        ds::danger_button(
            &mut Pen { layer, text, icons: ctx.icons, ds: &ds },
            (yes, &question.button),
            (true, self.hover == Some(Hit::Yes)),
        );
        ds::focus_ring((layer, &ds), if self.on_yes { yes } else { no }, px(radius::MD));
        self.hits.push((no, Hit::No));
        self.hits.push((yes, Hit::Yes));
    }
}
