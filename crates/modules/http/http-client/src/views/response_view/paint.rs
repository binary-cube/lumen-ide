//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

impl ResponseView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette, waker, .. } = ctx;
        self.response.set_waker(&waker);
        self.acting.set_waker(&waker);
        self.refresh();
        self.take_prepared();
        let ds = Ctx::new(palette, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, palette.editor_background));
        let status = Rect::new((b.min_x(), b.min_y()), (b.size.width, px(STATUS)));
        self.paint_status(&mut Pen { layer, text, icons: ctx.icons, ds: &ds }, status);
        ds::divider((layer, &ds), (b.min_x(), b.max_x()), status.max_y());
        let body = Rect::new(
            (b.min_x(), status.max_y() + ds.line()),
            (b.size.width, (b.max_y() - status.max_y()).max(0.0)),
        );
        self.body = body;
        if self.part == Part::Preview {
            // Seen only while the page isn't over it (being made, hidden, no engine).
            let (title, detail) = match (self.shown(), self.response.model().page.get()) {
                (Shown::Done { .. }, Some(_)) => {
                    (t("http.preview_title"), t("http.preview_detail"))
                }
                (Shown::Done { .. }, None) => (t("http.preview_loading"), String::new()),
                _ => (t("http.running"), String::new()),
            };
            let detail = (!detail.is_empty()).then_some(detail);
            ds::empty_state(
                &mut Pen { layer, text, icons: ctx.icons, ds: &ds },
                body,
                (&title, detail.as_deref()),
            );
            return;
        }
        let (Shown::Done { body: Some(Body { lines, extension, .. }), .. }
        | Shown::Streaming(Body { lines, extension, .. })) = self.response.model().shown.get()
        else {
            return;
        };
        let font = ds.code_font(-1.0);
        self.row_h = (font.size * 1.55).round();
        // Wrapping: each line's rows at the body's width (made again when either changes).
        let (left, right) = (body.min_x() + px(12.0), body.max_x() - px(8.0));
        let advance = text.metrics(&font).advance.max(1.0);
        let columns = if self.wrap {
            (((right - left) / advance).floor() as usize).saturating_sub(1)
        } else {
            0
        };
        let key = (lines.text.as_ptr() as usize, lines.text.len(), columns);
        if columns > 0 && self.wrapped.0 != Some(key) {
            self.wrapped.0 = Some(key);
            estimated_rows(lines, columns, &mut self.wrapped.1);
        }
        let streaming = matches!(self.response.model().shown.get(), Shown::Streaming(_));
        if columns > 0 {
            // The lines shown wrapped for real, the one at the top kept (coming: its end).
            let row_h = self.row_h.max(1.0);
            let top = (self.scroll.min(1e9) / row_h).floor().max(0.0) as u32;
            let screen = (body.size.height / row_h).ceil() as u32 + 1;
            let moved = settle_shown(lines, (top, screen, columns), &mut self.wrapped.1);
            if moved != 0 && !streaming {
                self.scroll = (self.scroll + moved as f32 * row_h).round();
            }
        }
        let wrapped = (columns > 0).then_some(&self.wrapped.1);
        let first_of = |i: usize| wrapped.map_or(i, |w| w.first(i) as usize);
        let content = first_of(lines.len()) as f32 * self.row_h + px(16.0);
        // Coming: its end followed.
        if streaming {
            self.scroll = f32::MAX;
        }
        self.scroll = self.scroll.clamp(0.0, (content - body.size.height).max(0.0));
        let layer = scene.push_layer(Some(body));
        let row = (self.scroll / self.row_h) as usize;
        let first = wrapped.map_or(row, |w| w.at(row as u32).0 as usize);
        let bottom = self.scroll + body.size.height;
        let mut parts = Vec::new();
        for i in first..lines.len() {
            let top = body.min_y() + px(8.0) + first_of(i) as f32 * self.row_h - self.scroll;
            if top - body.min_y() > bottom - self.scroll + self.row_h {
                break;
            }
            let line = lines.shown(i);
            let spec = |baseline| CodeLine {
                source: line,
                extension,
                font: &font,
                x: left,
                baseline,
                palette,
                max_x: right,
            };
            if columns == 0 {
                draw_code(layer, text, spec(ds::optical_baseline(top, self.row_h, &font)));
                continue;
            }
            ui_components::text_options::wrap_rows(line, (columns, 4), &mut parts);
            // A wrapped line's colors worked out once for all its rows.
            let runs = ui_components::code_tokens::run_ranges(line, extension, palette);
            for (k, part) in parts.iter().enumerate() {
                let row_top = top + k as f32 * self.row_h;
                // A long line's rows above or below the body (scrolled away): not drawn.
                if row_top + self.row_h < body.min_y() {
                    continue;
                }
                if row_top > body.max_y() {
                    break;
                }
                let baseline = ds::optical_baseline(row_top, self.row_h, &font);
                if parts.len() == 1 {
                    draw_code(layer, text, spec(baseline));
                    continue;
                }
                ui_components::draw_runs_part((layer, text), spec(baseline), (&runs, part.clone()));
                // The line goes on below: the wrap's mark after this row's text.
                if k + 1 < parts.len() {
                    let width = text.shape_line(&line[part.clone()], &font).width;
                    let mark = text.shape_line(WRAP_END, &font);
                    let color = palette.text_muted.with_alpha(0.6);
                    ui_kit::draw_text(layer, (&mark, (left + width + px(4.0), baseline), color));
                }
            }
        }
    }
}
