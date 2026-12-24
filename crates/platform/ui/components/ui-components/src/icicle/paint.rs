//! `Icicle` drawn: its parts painted on the scene.

use super::*;
use crate::ds::Pen;
use crate::ds::type_scale;

impl Icicle {
    /// The crumbs: All, then the zoom's ancestors from the top (in a buffer filled anew),
    /// from `x` to `end`; the last one in bold, the others buttons, `›` between them.
    fn paint_crumbs(&mut self, pen: &mut Pen<'_, '_>, band: Rect, (mut x, crumbs_end): (f32, f32)) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::SECONDARY);
        let strong = font.clone().with_weight(Font::SEMIBOLD);
        let mid = band.min_y() + band.size.height / 2.0;
        let mut path = std::mem::take(&mut self.crumb_path);
        path.clear();
        path.push(None);
        let mut at = self.focus;
        while let Some(i) = at {
            path.push(Some(i));
            at = self.nodes.get(i).and_then(|n| n.parent);
        }
        path[1..].reverse();
        let sep = pen.text.shape_line("›", &font);
        for (k, node) in path.iter().enumerate() {
            let last = k + 1 == path.len();
            let label: &str = match node {
                None => &self.labels.all,
                Some(n) => &self.nodes[*n].label,
            };
            let f = if last { &strong } else { &font };
            let room = crumbs_end - x;
            if room < px(30.0) {
                break;
            }
            let shown = ds::ellipsize(pen.text, (label, f), room.min(px(220.0)));
            let shaped = pen.text.shape_line(&shown, f);
            let r = Rect::new(
                (x, mid - px(BAND_BUTTON_H / 2.0)),
                (shaped.width + px(12.0), px(BAND_BUTTON_H)),
            );
            if last {
                draw_text(
                    pen.layer,
                    (
                        &shaped,
                        (
                            (r.min_x() + px(6.0)).round(),
                            ds::optical_baseline(band.min_y(), band.size.height, f),
                        ),
                        p.text,
                    ),
                );
            } else {
                let crumb = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                    .label(&shown)
                    .rest_tone(ds::Tone::Neutral)
                    .hovered(self.hover == Some(Hit::Crumb(*node)));
                ds::button(pen, r, crumb);
            }
            if !last {
                self.crumbs.push((r, Hit::Crumb(*node)));
                draw_text(
                    pen.layer,
                    (
                        &sep,
                        (
                            (r.max_x() + px(2.0)).round(),
                            ds::optical_baseline(band.min_y(), band.size.height, &font),
                        ),
                        p.text_muted.with_alpha(0.7),
                    ),
                );
                x = r.max_x() + sep.width + px(4.0);
            }
        }
        self.crumb_path = path;
    }

    /// A bar: its fill in its node's tone (ringed when chosen, or in its mark's color), lit
    /// under the mouse; the rest's `…`; its words readable on its fill, after its sign (on a
    /// disc of the editor's background), its detail when there's room.
    fn paint_cell(
        &self,
        pen: &mut Pen<'_, '_>,
        (i, c): (usize, &IcicleCell),
        (selected, hovered): (Option<usize>, Option<usize>),
    ) {
        let (layer, text, icons, ds) = (&mut *pen.layer, &mut *pen.text, pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let label_font = ds.ui_font(type_scale::LABEL);
        let detail_font = ds.ui_font(type_scale::SMALL);
        let gap = px(1.0).max(1.0);
        let full = self.cell_rect(c);
        if full.max_y() < self.chart.min_y() || full.min_y() > self.chart.max_y() {
            return;
        }
        let r = Rect::new(
            (full.min_x() + gap / 2.0, full.min_y() + gap / 2.0),
            ((full.size.width - gap).max(1.0), full.size.height - gap),
        );
        let rad = px(3.0).min(r.size.width / 2.0);
        let (fill, mark) = match c.node {
            Some(n) => (self.nodes[n].tone.color(p), self.nodes[n].mark),
            None => (p.text.with_alpha(0.14), None),
        };
        let mut quad = Quad::filled(r, fill).rounded(rad);
        if c.node.is_some() && c.node == selected {
            quad = quad.bordered(px(2.0).round(), p.accent);
        } else if let Some(m) = mark {
            quad = quad.bordered(px(1.5).round().max(1.0), m.color(p));
        }
        layer.quad(quad);
        if hovered == Some(i) {
            layer.quad(Quad::filled(r, p.text.with_alpha(0.12)).rounded(rad));
        }
        let Some(n) = c.node else {
            paint_rest((layer, text, ds), r);
            return;
        };
        let node = &self.nodes[n];
        // Its words, readable on its fill.
        let (dark, light) = INKS;
        let ink = if contrast(dark, fill) >= contrast(light, fill) { dark } else { light };
        let mut lx = r.min_x() + px(6.0);
        let room_end = r.max_x() - px(6.0);
        if let (Some(sign), Some(m)) = (node.sign, node.mark)
            && room_end - lx > px(40.0)
            && let Some(id) = icons.id(sign)
        {
            let s = px(12.0);
            let ir =
                Rect::new((lx.round(), (r.min_y() + (r.size.height - s) / 2.0).round()), (s, s));
            // On a disc of the editor's background: the severity's color stays readable.
            layer.quad(
                Quad::filled(diagram_inflate(ir, px(2.0)), p.editor_background.with_alpha(0.85))
                    .rounded(s),
            );
            draw_icon((layer, icons), (id, ir, m.color(p)));
            lx += s + px(6.0);
        }
        let room = room_end - lx;
        if room < px(14.0) {
            return;
        }
        let base_y = ds::optical_baseline(r.min_y(), r.size.height, &label_font);
        let at = (lx.round(), base_y);
        let (label_w, cut) =
            ds::draw_ellipsized((layer, text), (&node.label, &label_font, ink), (at, room));
        if !cut && !node.detail.is_empty() {
            let detail = text.shape_line(&node.detail, &detail_font);
            if label_w + px(8.0) + detail.width <= room {
                draw_text(
                    layer,
                    (&detail, ((lx + label_w + px(8.0)).round(), base_y), ink.with_alpha(0.75)),
                );
            }
        }
    }

    /// Draws it in `bounds`: the band (back, the crumbs, the legend), the axis, the bars.
    pub fn paint(&mut self, ctx: IciclePaint<'_>) {
        let IciclePaint { bounds: b, scale, text, scene, palette: p, icons, clip } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.scale = scale;
        self.bounds = b;
        self.row_h = px(ROW_H).round();
        let pad = px(10.0);
        let band = Rect::new((b.min_x(), b.min_y()), (b.size.width, px(BAND_H).round()));
        let axis = Rect::new(
            (b.min_x() + pad, band.max_y()),
            ((b.size.width - 2.0 * pad).max(0.0), px(AXIS_H)),
        );
        self.chart = Rect::new(
            (axis.min_x(), axis.max_y() + px(2.0)),
            (axis.size.width, (b.max_y() - axis.max_y() - px(2.0)).max(0.0)),
        );
        self.crumbs.clear();
        let base = scene.push_layer(Some(cut(b, clip)));
        base.quad(Quad::filled(b, p.editor_background));
        // The band: back, the crumbs, the legend on the right.
        base.quad(Quad::filled(band, p.text.with_alpha(0.025)));
        ds::Divider::across((band.min_x(), band.max_x()), band.max_y() - ds.line())
            .paint((base, &ds));
        let mid = band.min_y() + band.size.height / 2.0;
        let mut x = band.min_x() + px(6.0);
        if self.focus.is_some() {
            let r = Rect::new((x, mid - px(BAND_BUTTON_H / 2.0)), (px(BACK_W), px(BAND_BUTTON_H)));
            let back = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                .icon("arrow-left")
                .hovered(self.hover == Some(Hit::Back));
            ds::button(&mut Pen { layer: base, text, icons, ds: &ds }, r, back);
            self.crumbs.push((r, Hit::Back));
            x = r.max_x() + px(4.0);
        }
        // The legend first (it keeps its room), then the crumbs in what's left.
        let crumbs_end = paint_legend((base, text, &ds), &self.labels.legend, band);
        let mut pen = Pen { layer: &mut *base, text: &mut *text, icons, ds: &ds };
        self.paint_crumbs(&mut pen, band, (x, crumbs_end));
        let width = self.chart.size.width;
        // Laid out again only for another width, zoom or data; read borrowed, never copied.
        self.cells(width);
        let cells = self.cells_cached();
        if cells.is_empty() {
            ds::empty_state(
                &mut Pen { layer: base, text, icons, ds: &ds },
                self.chart,
                (&self.labels.empty, None),
            );
            return;
        }
        // The axis: nice ticks over the zoomed value.
        let total: f64 = match self.focus {
            Some(f) => self.nodes[f].value,
            None => self.roots.iter().map(|&r| self.nodes[r].value.max(0.0)).sum(),
        };
        if let Some(format) = self.format
            && total > 0.0
        {
            paint_axis((base, text, &ds), axis, (total, format));
        }
        // The bars in view.
        let layer = scene.push_layer(Some(cut(self.chart, clip)));
        let selected = self.selected;
        let hovered = match self.hover {
            Some(Hit::Cell(i)) => Some(i),
            _ => None,
        };
        for (i, c) in cells.iter().enumerate() {
            let mut pen = Pen { layer: &mut *layer, text: &mut *text, icons, ds: &ds };
            self.paint_cell(&mut pen, (i, c), (selected, hovered));
        }
    }
}

/// The legend on the band's right (its text and the heat ramp: faint to intense), when the
/// band has room for it. Gives where the crumbs must end.
fn paint_legend(
    (base, text, ds): (&mut render_api::Layer, &mut TextSystem, &Ctx<'_>),
    legend_text: &str,
    band: Rect,
) -> f32 {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let small = ds.ui_font(type_scale::SMALL);
    let mid = band.min_y() + band.size.height / 2.0;
    let legend = text.shape_line(legend_text, &small);
    let ramp_w = px(60.0);
    let legend_w = legend.width + ramp_w + px(16.0);
    let show_legend = band.size.width - legend_w > px(220.0);
    let crumbs_end =
        if show_legend { band.max_x() - legend_w - px(12.0) } else { band.max_x() - px(8.0) };
    if show_legend {
        let lx = band.max_x() - px(10.0) - legend.width;
        draw_text(
            base,
            (
                &legend,
                (lx.round(), ds::optical_baseline(band.min_y(), band.size.height, &small)),
                p.text_muted,
            ),
        );
        // The heat ramp: faint to intense.
        let steps = 12;
        let rx = lx - px(8.0) - ramp_w;
        let h = px(8.0).round();
        for i in 0..steps {
            let t = i as f32 / (steps - 1) as f32;
            let w = ramp_w / steps as f32;
            base.quad(Quad::filled(
                Rect::new(((rx + w * i as f32).round(), (mid - h / 2.0).round()), (w.ceil(), h)),
                p.heat(t),
            ));
        }
    }
    crumbs_end
}

/// The axis: nice ticks over the zoomed value (`total`), their labels where they don't touch
/// the one before.
fn paint_axis(
    (base, text, ds): (&mut render_api::Layer, &mut TextSystem, &Ctx<'_>),
    axis: Rect,
    (total, format): (f64, fn(f64) -> String),
) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let width = axis.size.width;
    let step = nice_step(total / 5.0);
    let tick_font = ds.ui_font(type_scale::COUNT);
    let mut v = 0.0;
    let mut last_end = f32::MIN;
    while v <= total * 1.0001 {
        let tx = axis.min_x() + (v / total) as f32 * width;
        base.quad(Quad::filled(
            Rect::new((tx.round(), axis.max_y() - px(5.0)), (ds.line(), px(5.0))),
            p.border,
        ));
        let label = text.shape_line(&if v == 0.0 { "0".to_owned() } else { format(v) }, &tick_font);
        let lx = (tx - label.width / 2.0).clamp(axis.min_x(), axis.max_x() - label.width);
        if lx > last_end + px(8.0) {
            draw_text(
                base,
                (
                    &label,
                    (lx.round(), (axis.min_y() + axis.size.height * 0.62).round()),
                    p.text_muted,
                ),
            );
            last_end = lx + label.width;
        }
        v += step;
    }
    ds::Divider::across((axis.min_x(), axis.max_x()), axis.max_y() - ds.line()).paint((base, ds));
}

/// What's too small to show on its own, together: a `…` in its bar when it's wide enough.
fn paint_rest((layer, text, ds): (&mut render_api::Layer, &mut TextSystem, &Ctx<'_>), r: Rect) {
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let label_font = ds.ui_font(type_scale::LABEL);
    if r.size.width <= px(16.0) {
        return;
    }
    let dots = text.shape_line("…", &label_font);
    draw_text(
        layer,
        (
            &dots,
            (
                (r.min_x() + (r.size.width - dots.width) / 2.0).round(),
                ds::optical_baseline(r.min_y(), r.size.height, &label_font),
            ),
            p.text_muted,
        ),
    );
}
