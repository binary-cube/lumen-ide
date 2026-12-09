//! `Chart` drawn: its parts painted on the scene.

use super::*;
use crate::ds::Pen;

impl Chart {
    /// It's drawn (its area as last painted, not forgotten since).
    pub(super) fn drawn(&self) -> bool {
        self.area.size.width > 0.0 && self.area.size.height > 0.0
    }

    /// Draws it in `rect` with `look` (its masks asked of the worker when its layout changed).
    pub fn paint(&mut self, pen: &mut Pen<'_, '_>, look: &ChartLook, rect: Rect) {
        let Pen { layer, text, icons, ds: ctx } = pen.lend();
        self.area = rect;
        self.scale = ctx.scale;
        self.parts = look.parts;
        self.motion.asked = look.motion.effective();
        self.motion.settle();
        // A transition moving, an element lighting up: it asks for its own frames while
        // it's drawn.
        if self.drawn() && self.motion.moving() {
            layer.want_frame(kernel::time::now(), "chart");
        }
        let Some(data) = self.data.clone() else {
            self.geometry = Geometry::default();
            return;
        };
        self.lay_out(&data, (text, ctx), look);
        let key = self.laid.unwrap_or(0) ^ look.stamp();
        self.raster.ask(key, (&self.geometry, look, data.kind.stacked()));
        ui_kit::access::node(|| {
            use ui_kit::access::{Described, Role};
            Described::new(Role::Image, self.title.as_str(), rect).value(summary(&data))
        });
        let g = &self.geometry;
        if look.parts.grid {
            for t in &g.y_ticks {
                let line =
                    Rect::new((g.plot.min_x(), t.at.round()), (g.plot.size.width, ctx.line()));
                layer.quad(Quad::filled(line, ctx.fade(look.grid)));
            }
        }
        if let Some(zero) = g.zero.filter(|_| look.parts.y_axis) {
            let line = Rect::new((g.plot.min_x(), zero.round()), (g.plot.size.width, ctx.line()));
            layer.quad(Quad::filled(line, ctx.fade(look.zero)));
        }
        self.paint_lanes(&mut Pen { layer, text, icons, ds: ctx }, look, &data);
        self.paint_masks(layer, ctx);
        self.paint_marks(layer, ctx, look);
        self.paint_axes(&mut Pen { layer, text, icons, ds: ctx }, look);
        self.paint_legend(&mut Pen { layer, text, icons, ds: ctx }, look);
        if look.parts.hover {
            self.paint_hover(layer, ctx, look);
        }
    }

    /// In lanes: each band's faint ground and its series' name on its left.
    pub(super) fn paint_lanes(&self, pen: &mut Pen<'_, '_>, look: &ChartLook, data: &Prepared) {
        let Pen { layer, text, ds: ctx, .. } = pen.lend();
        let font = &look.label_font;
        let m = text.metrics(font);
        for &(s, band) in &self.geometry.bands {
            layer.quad(
                Quad::filled(band, ctx.fade(look.grid.with_alpha(look.grid.a * LANE_GROUND)))
                    .rounded(ctx.px(look.bar_radius)),
            );
            let shaped = text.shape_line(data.series_name(s), font);
            let x = self.area.min_x();
            let base =
                ui_kit::centered_baseline(band.min_y(), line_height(&m).min(band.size.height), &m);
            draw_text(layer, (&shaped, (x, base), ctx.fade(look.muted)));
        }
    }

    /// The rasterized lines, areas and slices (the hovered slice moved out).
    pub(super) fn paint_masks(&self, layer: &mut Layer, ctx: &Ctx<'_>) {
        let Some(pieces) = self.raster.pieces() else { return };
        let o = self.area.origin;
        let (fade_in, fade_out) = self.motion.masks();
        // The old picture fading out under the new one (new data).
        if let Some(old) = self.motion.old_pieces.as_ref().filter(|_| fade_out > 0.0) {
            for piece in old.iter() {
                let at = Rect::new(
                    (o.x + piece.at.min_x(), o.y + piece.at.min_y()),
                    (piece.at.size.width, piece.at.size.height),
                );
                layer.image_faded(&piece.image, at, fade_out);
            }
        }
        let lit_amount = self.motion.lit_amount();
        let pie = self.data.as_ref().is_some_and(|d| d.kind == charts_model::ChartKind::Pie);
        let lit = match self.hit {
            Some(Hit::Mark { index, .. }) if pie => Some(index),
            _ if pie => self.lit_by_owner,
            _ => None,
        };
        let out = |slice: usize| -> Point {
            let found = self.geometry.marks.iter().find(|m| m.index == slice);
            match found.map(|m| m.shape) {
                // The whole pie (a single slice) stays where it is: moved, it would only
                // look off its place.
                Some(MarkShape::Slice { start, end, .. }) if !whole_turn(start, end) => {
                    let mid = (start + end) / 2.0;
                    let d = ctx.px(SLICE_OUT) * lit_amount;
                    Point::new(mid.sin() * d, -mid.cos() * d)
                }
                _ => Point::default(),
            }
        };
        for piece in pieces.iter() {
            let shift = match (piece.slice, lit) {
                (Some(s), Some(l)) if s == l => out(s),
                _ => Point::default(),
            };
            let at = Rect::new(
                (o.x + piece.at.min_x() + shift.x, o.y + piece.at.min_y() + shift.y),
                (piece.at.size.width, piece.at.size.height),
            );
            layer.image_faded(&piece.image, at, fade_in);
        }
    }

    /// Bars and points, from quads (the one under the mouse lit, lighting up smoothly),
    /// grown or moved while a transition runs.
    pub(super) fn paint_marks(&self, layer: &mut Layer, ctx: &Ctx<'_>, look: &ChartLook) {
        let lit = match self.hit {
            Some(Hit::Mark { series, index }) => Some((series, index)),
            _ => None,
        };
        let slot = match self.hit {
            Some(Hit::Slot(i)) => Some(i),
            _ => None,
        };
        let pie = self.data.as_ref().is_some_and(|d| d.kind == charts_model::ChartKind::Pie);
        let amount = self.motion.lit_amount();
        let base = self.geometry.zero.unwrap_or(self.geometry.plot.max_y());
        let paint = |layer: &mut Layer,
                     m: &charts_model::geometry::Mark,
                     shape: MarkShape,
                     alpha: f32,
                     on: bool| {
            let color = if pie { look.series(m.index) } else { look.series(m.series) };
            let color = if on { color.mix(look.text, 0.18 * amount) } else { color };
            let color = color.with_alpha(color.a * alpha);
            match shape {
                MarkShape::Bar(r) => {
                    let radius = ctx.px(look.bar_radius).min(r.size.width / 2.0);
                    layer.quad(Quad::filled(r, ctx.fade(color)).rounded(radius));
                }
                MarkShape::Point { center, radius } => {
                    let r = if on { radius * (1.0 + 0.5 * amount) } else { radius };
                    let dot = Rect::new((center.x - r, center.y - r), (2.0 * r, 2.0 * r));
                    let alpha = if on { 1.0 } else { 0.8 };
                    layer.quad(
                        Quad::filled(dot, ctx.fade(color.with_alpha(color.a * alpha)))
                            .rounded(r)
                            .bordered(
                                ctx.line(),
                                ctx.fade(look.background.with_alpha(look.background.a * color.a)),
                            ),
                    );
                }
                MarkShape::Slice { .. } => {}
            }
        };
        for (m, alpha) in self.motion.leaving() {
            paint(layer, m, m.shape, alpha, false);
        }
        for m in &self.geometry.marks {
            let on = lit == Some((m.series, m.index)) || slot == Some(m.index);
            let (shape, alpha) = self.motion.mark(m, base);
            paint(layer, m, shape, alpha, on);
        }
    }

    /// The ticks' labels: the values' on the left, the categories' (or X's) under the plot.
    pub(super) fn paint_axes(&self, pen: &mut Pen<'_, '_>, look: &ChartLook) {
        let Pen { layer, text, ds: ctx, .. } = pen.lend();
        let g = &self.geometry;
        let font = &look.label_font;
        let m = text.metrics(font);
        let lh = line_height(&m);
        let pad = ctx.px(4.0);
        if look.parts.y_axis {
            for (t, label) in g.y_ticks.iter().zip(&self.y_labels) {
                let shaped = text.shape_line(label, font);
                let x = g.plot.min_x() - pad * 2.0 - shaped.width;
                let base = ui_kit::centered_baseline(t.at - lh / 2.0, lh, &m);
                draw_text(layer, (&shaped, (x, base), ctx.fade(look.muted)));
            }
        }
        if look.parts.x_axis {
            let room =
                g.x_ticks.windows(2).map(|w| w[1].at - w[0].at).fold(f32::INFINITY, f32::min);
            let room = if room.is_finite() { room - pad } else { g.plot.size.width };
            let top = g.plot.max_y() + pad;
            for t in &g.x_ticks {
                let label = crate::ds::ellipsize(text, (&t.label, font), room.max(ctx.px(24.0)));
                let shaped = text.shape_line(&label, font);
                let x = (t.at - shaped.width / 2.0).clamp(
                    self.area.min_x(),
                    (self.area.max_x() - shaped.width).max(self.area.min_x()),
                );
                let base = ui_kit::centered_baseline(top, lh, &m);
                draw_text(layer, (&shaped, (x, base), ctx.fade(look.muted)));
            }
        }
    }

    /// The legend: a swatch and a name per series (a hidden one hollow and muted).
    pub(super) fn paint_legend(&self, pen: &mut Pen<'_, '_>, look: &ChartLook) {
        let Pen { layer, text, ds: ctx, .. } = pen.lend();
        let font = &look.label_font;
        let m = text.metrics(font);
        for item in &self.geometry.legend {
            let color = look.series(item.index);
            let swatch = Quad::filled(
                item.swatch,
                ctx.fade(if item.hidden { color.with_alpha(0.0) } else { color }),
            )
            .rounded(ctx.px(2.0))
            .bordered(ctx.line(), ctx.fade(color));
            layer.quad(swatch);
            let shaped = text.shape_line(&item.name, font);
            let base = ui_kit::centered_baseline(item.area.min_y(), item.area.size.height, &m);
            let ink =
                if item.hidden { look.muted.with_alpha(look.muted.a * 0.6) } else { look.text };
            draw_text(layer, (&shaped, (item.label.x, base), ctx.fade(ink)));
        }
    }

    /// Over a category's column: a guide down the plot and a dot on each line there.
    pub(super) fn paint_hover(&self, layer: &mut Layer, ctx: &Ctx<'_>, look: &ChartLook) {
        let Some(Hit::Slot(i)) = self.hit else { return };
        let g = &self.geometry;
        let Some(&x) = g.slots.get(i) else { return };
        if g.levels.is_empty() {
            return;
        }
        let amount = self.motion.lit_amount();
        let guide = Rect::new((x.round(), g.plot.min_y()), (ctx.line(), g.plot.size.height));
        layer.quad(Quad::filled(guide, ctx.fade(look.zero.with_alpha(look.zero.a * amount))));
        let r = ctx.px(3.5) * (0.6 + 0.4 * amount);
        for level in &g.levels {
            let Some(Some(y)) = level.ys.get(i) else { continue };
            let dot = Rect::new((x - r, y - r), (2.0 * r, 2.0 * r));
            layer.quad(
                Quad::filled(dot, ctx.fade(look.series(level.series)))
                    .rounded(r)
                    .bordered(ctx.px(1.5), ctx.fade(look.background)),
            );
        }
    }
}
