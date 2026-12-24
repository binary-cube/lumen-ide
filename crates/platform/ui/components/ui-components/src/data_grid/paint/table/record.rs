//! A row shown as a record: its fields one under another.

use super::*;
use crate::ds::type_scale;

impl<S: GridSource> DataGrid<S> {
    /// One row transposed: each column's name and value on a line of its own.
    pub(in crate::data_grid::paint) fn paint_record(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        area: Rect,
    ) {
        let (icons, ds) = (pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let row_h = self.geometry.row_h;
        let header = Rect::new((area.min_x(), area.min_y()), (area.size.width, px(HEADER_H)));
        let body = Rect::new(
            (area.min_x(), header.max_y()),
            (area.size.width, (area.max_y() - header.max_y()).max(0.0)),
        );
        let rows = self.shown_rows();
        self.geometry.header = Rect::default();
        self.geometry.body = body;
        self.geometry.gutter = 0.0;
        self.geometry.rows = rows;
        self.request_visible(body.size.height);
        let layer = pen.scene.push_layer(Some(area));
        layer.quad(Quad::filled(header, p.text.with_alpha(0.03)));
        ds::Divider::across((area.min_x(), area.max_x()), header.max_y() - ds.line())
            .paint((layer, ds));
        let Some(place) = self.record_row() else {
            ds::empty_state(
                &mut Pen { layer, text: pen.text, icons, ds },
                body,
                (&i18n::t("grid.empty"), None),
            );
            return;
        };
        let row = self.row_at(place);
        let mid = header.min_y() + header.size.height / 2.0;
        let mut x = header.min_x() + px(10.0);
        let back = place > 0;
        let r = grid_button(
            &mut Pen { layer, text: pen.text, icons, ds },
            (x, mid),
            ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                .icon("chevron-left")
                .enabled(back)
                .hovered(self.hover == Some(Hit::RecordPrev)),
        );
        if back {
            self.hits.push((r, Hit::RecordPrev));
        }
        x = r.max_x() + px(4.0);
        let font = ds.ui_font(type_scale::FIELD).with_weight(Font::SEMIBOLD);
        let label = if place < self.page_rows() {
            i18n::tr!("grid.record", row = grouped(row + 1))
        } else {
            i18n::t("grid.record_new")
        };
        let shaped = pen.text.shape_line(&label, &font);
        draw_text(
            layer,
            (
                &shaped,
                (x + px(4.0), ds::optical_baseline(header.min_y(), header.size.height, &font)),
                p.text,
            ),
        );
        x += shaped.width + px(12.0);
        let forward = place + 1 < rows;
        let r = grid_button(
            &mut Pen { layer, text: pen.text, icons, ds },
            (x, mid),
            ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                .icon("chevron-right")
                .enabled(forward)
                .hovered(self.hover == Some(Hit::RecordNext)),
        );
        if forward {
            self.hits.push((r, Hit::RecordNext));
        }

        let visible = self.layout.visible();
        let content_h = visible.len() as f32 * row_h;
        self.scroll_y =
            self.scroll_y.clamp(0.0, (content_h - body.size.height + px(10.0)).max(0.0));
        let name_w = (body.size.width * 0.3).clamp(px(140.0), px(300.0));
        let layer = pen.scene.push_layer(Some(body));
        let name_font = ds.ui_font(type_scale::FIELD).with_weight(Font::SEMIBOLD);
        let cell_font = ds.ui_font(type_scale::FIELD);
        let null_font = ds.ui_font(type_scale::SMALL).with_italic(true);
        let metrics = pen.text.metrics(&cell_font);
        let state = self.source.row_state(row);
        let cursor = self.selection.cursor();
        let mut buffer = String::new();
        for (pos, &col) in visible.iter().enumerate() {
            let top = body.min_y() + pos as f32 * row_h - self.scroll_y;
            if top + row_h < body.min_y() || top > body.max_y() {
                continue;
            }
            let line = Rect::new((body.min_x(), top), (body.size.width, row_h));
            if cursor == Some(CellPos::new(place, pos)) {
                layer.quad(Quad::filled(line, p.accent.with_alpha(0.14)));
            } else if pos % 2 == 1 {
                layer.quad(Quad::filled(line, p.text.with_alpha(0.018)));
            }
            let c = &self.source.columns()[col];
            let baseline = ui_kit::centered_baseline(top, row_h, &metrics);
            let mut nx = body.min_x() + px(16.0);
            if c.key
                && let Some(id) = icons.id("key")
            {
                let s = px(12.0);
                ui_kit::draw_icon(
                    (layer, icons),
                    (id, Rect::new((nx, (top + (row_h - s) / 2.0).round()), (s, s)), p.warning),
                );
                nx += s + px(6.0);
            }
            draw_fitted(
                (layer, pen.text),
                (&c.name, &name_font, (nx, name_w - (nx - body.min_x()) - px(8.0), baseline)),
                (p.text, Align::Left),
            );
            let vx = body.min_x() + name_w + px(CELL_PAD);
            let room = body.size.width - name_w - px(2.0 * CELL_PAD + 12.0);
            if state == RowState::Ready {
                let value = self.source.cell(row, col);
                if value.is_null() {
                    let nb = ui_kit::centered_baseline(top, row_h, &pen.text.metrics(&null_font));
                    draw_fitted(
                        (layer, pen.text),
                        ("NULL", &null_font, (vx, room, nb)),
                        (p.text_muted.with_alpha(0.6), Align::Left),
                    );
                } else {
                    cell_line(&mut buffer, &value);
                    draw_fitted(
                        (layer, pen.text),
                        (&buffer, &cell_font, (vx, room, baseline)),
                        (p.text, Align::Left),
                    );
                }
            }
        }
        layer.quad(Quad::filled(
            Rect::new(
                (body.min_x() + name_w, body.min_y()),
                (ds.line(), content_h.min(body.size.height)),
            ),
            p.border.with_alpha(0.55),
        ));
        self.vbar.paint(pen.scene, (p, ds.scale), (body, content_h + px(10.0), self.scroll_y));
    }
}
