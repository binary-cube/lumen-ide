//! The detail's stats: a card per stat (its label, its value, its pieces, its note).

use super::*;

impl TaskManager {
    /// A figure's "avg 1.2% · max 4.0%" from `(sx, sb)`, its labels muted.
    pub(super) fn paint_pieces(
        &self,
        pen: &mut Pen<'_, '_>,
        (stat, small): (&crate::views::view::texts::Stat, &Font),
        (mut sx, sb): (f32, f32),
    ) {
        let (p, px) = (pen.ds.palette, |v: f32| pen.ds.px(v));
        let pieces = [(&self.texts.labels.avg, &stat.avg), (&self.texts.labels.max, &stat.max)];
        for (label, value) in pieces {
            let lw = pen.text.shape_line(label, small).width;
            draw_text(pen.layer, (&pen.text.shape_line(label, small), (sx, sb), p.text_muted));
            let vw = pen.text.shape_line(value, small).width;
            draw_text(
                pen.layer,
                (&pen.text.shape_line(value, small), (sx + lw + px(space::XS), sb), p.text),
            );
            sx += lw + vw + px(PIECE_GAP);
        }
    }

    /// The figures: each metric's now, on average, at most.
    pub(super) fn paint_stats(
        &self,
        pen: &mut Pen<'_, '_>,
        (x0, inner, y): (f32, f32, f32),
        columns: usize,
    ) -> f32 {
        let ds = pen.ds;
        let ds = &ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let stats = &self.texts.detail.stats;
        if stats.is_empty() {
            return y;
        }
        let gap = px(STAT_GAP);
        let w = ((inner - gap * (columns - 1) as f32) / columns as f32).floor();
        let h = px(STAT_H);
        let label_font = ds.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
        let value_font = ds.ui_font(type_scale::HEADING_SM).with_weight(Font::SEMIBOLD);
        let small = ds.ui_font(type_scale::LABEL);
        let pieces_width = |text: &mut TextSystem, stat: &crate::views::view::texts::Stat| -> f32 {
            [(&self.texts.labels.avg, &stat.avg), (&self.texts.labels.max, &stat.max)]
                .iter()
                .map(|(l, v)| {
                    text.shape_line(l, &small).width
                        + text.shape_line(v, &small).width
                        + px(PIECE_GAP)
                })
                .sum()
        };
        // "avg · max" beside every value, or under every one: the same in each figure.
        let inline = stats.iter().all(|stat| {
            let value = pen.text.shape_line(&stat.now, &value_font).width;
            px(STAT_PAD) + value + px(STAT_PAD) + pieces_width(pen.text, stat) <= w - px(STAT_PAD)
        });
        for (i, stat) in stats.iter().enumerate() {
            let (row, col) = (i / columns, i % columns);
            let r = Rect::new((x0 + col as f32 * (w + gap), y + row as f32 * (h + gap)), (w, h));
            pen.layer.quad(
                Quad::filled(r, p.text.with_alpha(STAT_FILL))
                    .rounded(px(radius::SM))
                    .bordered(ds.line(), p.card_border),
            );
            let ix = r.min_x() + px(STAT_PAD);
            let room = r.size.width - px(STAT_PAD * 2.0);
            if let Some(metric) = stat.metric {
                let half = px(STAT_DOT) / 2.0;
                let center = kernel::Point::new(ix + half, r.min_y() + px(space::MD) + half);
                ds::dot((&mut *pen.layer, ds), (center, STAT_DOT), summary::color(p, metric));
            }
            ds::draw_ellipsized(
                (pen.layer, pen.text),
                (&stat.label, &label_font, p.text_muted),
                (
                    (
                        ix + px(space::MD),
                        ds::optical_baseline(
                            r.min_y() + px(STAT_LABEL_TOP),
                            px(STAT_LABEL_H),
                            &label_font,
                        ),
                    ),
                    room - px(space::MD),
                ),
            );
            let vb =
                ds::optical_baseline(r.min_y() + px(STAT_VALUE_TOP), px(STAT_VALUE_H), &value_font);
            let (vw, _) = ds::draw_ellipsized(
                (pen.layer, pen.text),
                (&stat.now, &value_font, p.text),
                ((ix, vb), room),
            );
            // "avg 1.2% · max 4.0%" beside the value when there's room, else under it.
            let at = if inline {
                (ix + vw + px(STAT_PAD), vb)
            } else {
                (ix, ds::optical_baseline(r.min_y() + px(STAT_NOTE_TOP), px(STAT_NOTE_H), &small))
            };
            self.paint_pieces(pen, (stat, &small), at);
        }
        let rows = stats.len().div_ceil(columns);
        y + rows as f32 * (h + gap) + px(STATS_BOTTOM)
    }
}
