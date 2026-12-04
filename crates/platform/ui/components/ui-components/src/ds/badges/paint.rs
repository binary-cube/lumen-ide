//! A badge measured and drawn: its font and width, its lead and extras, its colors, painted at its place or from the right.

use super::*;

impl<'a> Badge<'a> {
    /// A logical size at the context's scale and the zoom (physical pixels).
    pub(super) fn px(&self, ctx: &Ctx<'_>, v: f32) -> f32 {
        ctx.px(v * self.zoom)
    }

    /// The label's font.
    pub(super) fn label_font(&self, ctx: &Ctx<'_>) -> Font {
        if let Some(font) = self.font {
            return font.clone();
        }
        let font = ctx.ui_font(self.font_delta);
        let font = if self.zoom == 1.0 {
            font
        } else {
            let size = ctx.px((ctx.palette.ui_font_size + self.font_delta) * self.zoom);
            Font::new(font.family, size)
        };
        if self.bold { font.with_weight(Font::BOLD) } else { font }
    }

    /// Its width (physical pixels, whole).
    pub fn width(&self, text: &mut TextSystem, ctx: &Ctx<'_>) -> f32 {
        let font = self.label_font(ctx);
        let label = text.shape_line(self.label, &font).width;
        let lead = self.lead_shaped(text, &font).map_or(0.0, |l| l.width);
        self.width_of(label + lead + self.extras(ctx), ctx).round()
    }

    /// Its whole width around content `inner` wide (physical pixels).
    pub(super) fn width_of(&self, inner: f32, ctx: &Ctx<'_>) -> f32 {
        (inner + self.px(ctx, 2.0 * self.pad)).max(self.px(ctx, self.min_width))
    }

    /// The room its icon and its muted run take beside their text (physical pixels).
    pub(super) fn extras(&self, ctx: &Ctx<'_>) -> f32 {
        let icon = self.icon.map_or(0.0, |i| self.px(ctx, i.size + BADGE_PART_GAP));
        let lead = if self.lead.is_some() { self.px(ctx, BADGE_PART_GAP) } else { 0.0 };
        icon + lead
    }

    /// The muted run shaped (in its font, else the label's).
    pub(super) fn lead_shaped(
        &self,
        text: &mut TextSystem,
        font: &Font,
    ) -> Option<std::sync::Arc<text_layout::ShapedLine>> {
        let lead = self.lead?;
        Some(text.shape_line(lead, self.lead_font.unwrap_or(font)))
    }

    /// Its fill and its text's color.
    pub(super) fn colors(&self, p: &Palette) -> (Rgba, Rgba) {
        let (fill, color) = match (self.color, self.tone) {
            (Some(c), _) => (c.with_alpha(self.fill_alpha.unwrap_or(BADGE_FILL)), c),
            (None, Tone::Neutral) => {
                (p.text.with_alpha(self.fill_alpha.unwrap_or(BADGE_NEUTRAL_FILL)), p.text_muted)
            }
            (None, t) => (t.color(p).with_alpha(self.fill_alpha.unwrap_or(BADGE_FILL)), t.color(p)),
        };
        (self.fill.unwrap_or(fill), color)
    }

    /// Drawn from `left`, centered on `mid`. Returns its rectangle.
    pub fn paint(&self, pen: &mut Pen<'_, '_>, left: f32, mid: f32) -> Rect {
        let Pen { layer, text, icons, ds: ctx } = pen.lend();
        self.paint_at(&mut Pen { layer, text, icons, ds: ctx }, (left, false), mid)
    }

    /// Drawn ending at `right`, centered on `mid`. Returns its rectangle.
    pub fn paint_right(&self, pen: &mut Pen<'_, '_>, right: f32, mid: f32) -> Rect {
        let Pen { layer, text, icons, ds: ctx } = pen.lend();
        self.paint_at(&mut Pen { layer, text, icons, ds: ctx }, (right, true), mid)
    }

    pub(super) fn paint_at(
        &self,
        pen: &mut Pen<'_, '_>,
        (x, align_right): (f32, bool),
        mid: f32,
    ) -> Rect {
        let Pen { layer, text, ds: ctx, .. } = pen.lend();
        let font = self.label_font(ctx);
        let shaped = text.shape_line(self.label, &font);
        let lead = self.lead_shaped(text, &font);
        let inner = shaped.width + lead.as_ref().map_or(0.0, |l| l.width) + self.extras(ctx);
        let w = self.width_of(inner, ctx);
        let h = self.px(ctx, self.size.height());
        let left = if align_right { x - w } else { x };
        let rect = Rect::new((left.round(), (mid - h / 2.0).round()), (w.round(), h));
        let (fill, color) = self.colors(ctx.palette);
        let r = self.radius.map_or(h / 2.0, |v| self.px(ctx, v));
        let quad = Quad::filled(rect, ctx.fade(fill)).rounded(r);
        layer.quad(match self.border {
            Some(border) => quad.bordered(ctx.line(), ctx.fade(border)),
            None => quad,
        });
        let mut tx = if self.centered {
            (rect.min_x() + (rect.size.width - inner) / 2.0).round()
        } else {
            rect.min_x() + self.px(ctx, self.pad)
        };
        if let Some(icon) = self.icon {
            let side = self.px(ctx, icon.size);
            let mid = rect.min_y() + h / 2.0;
            if let Some(id) = icon.icons.id(icon.name) {
                let at = Rect::new((tx.round(), (mid - side / 2.0).round()), (side, side));
                ui_kit::draw_icon(
                    (layer, icon.icons),
                    (id, at, ctx.fade(icon.color.unwrap_or(color))),
                );
            }
            tx += side + self.px(ctx, BADGE_PART_GAP);
        }
        let base = match self.baseline {
            BadgeBaseline::Optical => optical_baseline(rect.min_y(), h, &font),
            BadgeBaseline::Metrics => {
                ui_kit::centered_baseline(rect.min_y(), h, &text.metrics(&font))
            }
            BadgeBaseline::At(base) => base,
        };
        if let Some(lead) = &lead {
            draw_text(layer, (lead, (tx.round(), base), ctx.fade(ctx.palette.text_muted)));
            tx += lead.width + self.px(ctx, BADGE_PART_GAP);
        }
        // Rounded only after parts before it (the label alone stays where it always was).
        let tx = if self.icon.is_some() || lead.is_some() { tx.round() } else { tx };
        draw_text(layer, (&shaped, (tx, base), ctx.fade(color)));
        rect
    }
}
