//! The field drawn: its box, its text wrapped and scrolled, the selection and the marks, the
//! caret, the placeholder, the subject's length, the scrollbar.

use super::*;

impl MultilineField {
    /// The field's box (its border in focus), the text's area (leaving the scrollbar a lane on
    /// the right), its lines laid out, scrolled to keep the caret in view when it moved. Gives
    /// the area and the lines' height.
    fn place_text(&mut self, pen: &mut ScenePen<'_, '_>, rect: Rect, focused: bool) -> (Rect, f32) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = self.font(ds);
        let (pad, line_h) = (px(PAD), self.line_h);
        let border = if focused { p.search_field_border_focused } else { p.search_field_border };
        let layer = pen.scene.push_layer(None);
        layer.quad(
            Quad::filled(rect, p.search_field_background)
                .rounded(px(radius::MD))
                .bordered(ds.line(), border),
        );
        let area = Rect::new(
            (rect.min_x() + pad, rect.min_y() + pad),
            (
                (rect.size.width - pad * 2.0 - px(LANE)).max(1.0),
                (rect.size.height - pad * 2.0).max(line_h),
            ),
        );
        self.area = area;
        self.layout(pen.text, &font, area.size.width);
        let content = self.lines.len() as f32 * line_h;
        if std::mem::take(&mut self.reveal) {
            let line = self.line_of(self.cursor) as f32;
            let top = line * line_h;
            if top < self.scroll {
                self.scroll = top;
            } else if top + line_h > self.scroll + area.size.height {
                self.scroll = top + line_h - area.size.height;
            }
        }
        self.scroll = self.scroll.clamp(0.0, (content - area.size.height).max(0.0)).round();
        (area, content)
    }

    /// A line's text: in its code's colors when the field holds code, else plain.
    fn paint_line_text(
        &self,
        (layer, text, ds): (&mut render_api::Layer, &mut TextSystem, &Ctx<'_>),
        line: &str,
        (x, baseline, font): (f32, f32, &Font),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let area = self.area;
        match self.code.as_deref() {
            Some(extension) => {
                let source = untabbed(line);
                let spec = crate::code_tokens::CodeLine {
                    source: &source,
                    extension,
                    font,
                    x,
                    baseline,
                    palette: p,
                    max_x: area.max_x() + px(2.0),
                };
                crate::code_tokens::draw_code(layer, text, spec);
            }
            None => {
                let shaped = text.shape_line(line, font);
                draw_text(layer, (&shaped, (x, baseline), p.text));
            }
        }
    }

    /// The selection on a line (a selected line break: a little past the text) and the
    /// marks on it, under its text.
    fn paint_line_marks(
        &self,
        (layer, ds): (&mut render_api::Layer, &Ctx<'_>),
        (i, range, top): (usize, &Range<usize>, f32),
        (sel, focused, marks): (&Range<usize>, bool, &[Range<usize>]),
    ) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let (area, line_h) = (self.area, self.line_h);
        let (a, b) = (sel.start.max(range.start), sel.end.min(range.end));
        if focused && !sel.is_empty() && (a < b || (sel.start <= range.end && sel.end > range.end))
        {
            let xa = self.x_of(i, a);
            let mut xb = self.x_of(i, b);
            // A selected line break: a little past the text.
            if sel.end > range.end {
                xb += px(6.0);
            }
            layer.quad(Quad::filled(
                Rect::new(
                    (area.min_x() + xa, top + px(1.0)),
                    ((xb - xa).max(0.0), line_h - px(2.0)),
                ),
                p.selection,
            ));
        }
        // The marks, under its text.
        for mark in marks {
            if mark.start > range.end || mark.end < range.start {
                continue;
            }
            let xa = self.x_of(i, mark.start.max(range.start));
            let xb = self.x_of(i, mark.end.min(range.end)).max(xa + px(2.0));
            layer.quad(
                Quad::filled(
                    Rect::new(
                        ((area.min_x() + xa).round(), top + px(1.0)),
                        ((xb - xa).round(), line_h - px(2.0)),
                    ),
                    p.accent.with_alpha(MARK_FILL),
                )
                .rounded(px(2.0))
                .bordered(ds.line(), p.accent.with_alpha(MARK_EDGE)),
            );
        }
    }

    /// The caret on line `i`, a bar.
    fn paint_caret(&self, (layer, ds): (&mut render_api::Layer, &Ctx<'_>), (i, top): (usize, f32)) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let line_h = self.line_h;
        let area = self.area;
        let x = area.min_x() + self.x_of(i, self.cursor);
        ui_kit::caret::paint(
            layer,
            ui_kit::caret::CaretPaint {
                id: std::ptr::from_ref(self) as u64,
                cell: Rect::new((x.round(), top + px(2.0)), (px(1.5).max(1.0), line_h - px(4.0))),
                color: p.caret,
                scale: 1.0,
                shape: Some(theming::caret::CaretShape::Bar),
                thickness: Some(px(1.5).max(1.0)),
                steady: false,
            },
        );
    }

    /// The subject's length over its limit's two thirds: muted, a warning past it.
    fn paint_subject_count(&self, pen: &mut ScenePen<'_, '_>, rect: Rect, limit: usize) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let pad = px(PAD);
        let subject = self.text.split('\n').next().unwrap_or_default().chars().count();
        if subject > limit * 2 / 3 {
            let small = ds.ui_font(type_scale::SMALL);
            let label = format!("{subject}/{limit}");
            let shaped = pen.text.shape_line(&label, &small);
            let color = if subject > limit { p.warning } else { p.text_muted.with_alpha(0.7) };
            let layer = pen.scene.push_layer(Some(rect));
            draw_text(
                layer,
                (
                    &shaped,
                    (
                        rect.max_x() - pad - px(LANE) - shaped.width,
                        rect.min_y() + pad * 0.5 + small.size,
                    ),
                    color,
                ),
            );
        }
    }

    /// The field in `rect`: its box, its text wrapped and scrolled (the caret kept in view),
    /// the selection, the caret, the placeholder while it's empty, the subject's hint.
    pub fn paint(&mut self, pen: &mut ScenePen<'_, '_>, rect: Rect, spec: MultilineSpec<'_>) {
        let ds = pen.ds;
        // To a screen reader: a text area named by its placeholder, its text as its value,
        // its caret and selection in it (its lines' texts drawn are its own).
        let _told = ui_kit::access::open(|| {
            use ui_kit::access::{Described, Role, TextLines};
            let lines = self.text.split('\n').count();
            let caret = TextLines {
                lines: vec![rect; lines],
                anchor: self.anchor,
                focus: self.cursor,
                caret: None,
            };
            Described::new(Role::TextArea, spec.placeholder, rect)
                .value(self.text.as_str())
                .lines(caret)
                .focused(spec.focused)
        });
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = self.font(ds);
        let line_h = px(LINE_H);
        self.line_h = line_h;
        let (area, content) = self.place_text(pen, rect, spec.focused);
        let layer = pen.scene.push_layer(Some(Rect::new(
            (area.min_x() - px(2.0), area.min_y()),
            (area.size.width + px(4.0), area.size.height),
        )));
        if self.text.is_empty() {
            let shaped = pen.text.shape_line(spec.placeholder, &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (area.min_x(), ds::optical_baseline(area.min_y(), line_h, &font)),
                    p.text_muted,
                ),
            );
        }
        let sel = self.selection();
        let caret_line = self.line_of(self.cursor);
        for (i, range) in self.lines.iter().enumerate() {
            let top = area.min_y() + i as f32 * line_h - self.scroll;
            if top + line_h < area.min_y() || top > area.max_y() {
                continue;
            }
            self.paint_line_marks((layer, ds), (i, range, top), (&sel, spec.focused, spec.marks));
            let line = &self.text[range.clone()];
            let baseline = ds::optical_baseline(top, line_h, &font);
            self.paint_line_text((layer, pen.text, ds), line, (area.min_x(), baseline, &font));
            if spec.focused && i == caret_line {
                self.paint_caret((layer, ds), (i, top));
            }
        }
        // The subject's length, once it nears its limit.
        if let Some(limit) = spec.subject_limit {
            self.paint_subject_count(pen, rect, limit);
        }
        self.bar.set_auto_hiding(true);
        let lane =
            Rect::new((rect.min_x(), area.min_y()), (rect.size.width - px(2.0), area.size.height));
        self.bar.paint(pen.scene, (p, ds.scale), (lane, content, self.scroll));
    }
}
