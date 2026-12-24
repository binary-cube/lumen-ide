//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;

/// The wrap's mark (of the muted color).
const WRAP_MARK_INK: f32 = 0.6;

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
        ds::Divider::across((b.min_x(), b.max_x()), status.max_y()).paint((layer, &ds));
        let body = Rect::new(
            (b.min_x(), status.max_y() + ds.line()),
            (b.size.width, (b.max_y() - status.max_y()).max(0.0)),
        );
        self.body = body;
        if self.part == Part::Preview {
            self.paint_preview_wait(&mut Pen { layer, text, icons: ctx.icons, ds: &ds }, body);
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
        let (left, right) = (body.min_x() + px(space::MD), body.max_x() - px(space::SM));
        let advance = text.metrics(&font).advance.max(1.0);
        let columns = if self.wrap {
            (((right - left) / advance).floor() as usize).saturating_sub(1)
        } else {
            0
        };
        let streaming = matches!(self.response.model().shown.get(), Shown::Streaming(_));
        self.scroll = rewrap(
            (lines, columns),
            &mut self.wrapped,
            (self.scroll, self.row_h, body.size.height, streaming),
        );
        let wrapped = (columns > 0).then_some(&self.wrapped.1);
        let first_of = |i: usize| wrapped.map_or(i, |w| w.first(i) as usize);
        let content = first_of(lines.len()) as f32 * self.row_h + px(space::LG);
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
            let top = body.min_y() + px(space::SM) + first_of(i) as f32 * self.row_h - self.scroll;
            if top - body.min_y() > bottom - self.scroll + self.row_h {
                break;
            }
            let line = lines.shown(i);
            let draw = LineDraw {
                line,
                extension,
                font: &font,
                across: (left, right),
                palette,
                row_h: self.row_h,
                body,
                scale,
            };
            paint_line((layer, text), &draw, (top, columns, &mut parts));
        }
    }
}

impl ResponseView {
    /// What the preview's place shows while the page isn't over it (being made, hidden, no
    /// engine): what it is, or that it's being read.
    fn paint_preview_wait(&self, pen: &mut Pen<'_, '_>, body: Rect) {
        let (title, detail) = match (self.shown(), self.response.model().page.get()) {
            (Shown::Done { .. }, Some(_)) => (t("http.preview_title"), t("http.preview_detail")),
            (Shown::Done { .. }, None) => (t("http.preview_loading"), String::new()),
            _ => (t("http.running"), String::new()),
        };
        let detail = (!detail.is_empty()).then_some(detail);
        ds::empty_state(pen, body, (&title, detail.as_deref()));
    }
}

/// The lines' rows at `columns` (estimated again when the text or the width changes), those
/// shown wrapped for real, the line at the top kept in place (coming: its end followed).
/// Where the view scrolls to now.
fn rewrap(
    (lines, columns): (&Lines, usize),
    wrapped: &mut Wrapped,
    (scroll, row_h, height, streaming): (f32, f32, f32, bool),
) -> f32 {
    if columns == 0 {
        return scroll;
    }
    let key = (lines.text.as_ptr() as usize, lines.text.len(), columns);
    if wrapped.0 != Some(key) {
        wrapped.0 = Some(key);
        estimated_rows(lines, columns, &mut wrapped.1);
    }
    let row_h = row_h.max(1.0);
    let top = (scroll.min(1e9) / row_h).floor().max(0.0) as u32;
    let screen = (height / row_h).ceil() as u32 + 1;
    let moved = settle_shown(lines, (top, screen, columns), &mut wrapped.1);
    if moved != 0 && !streaming { (scroll + moved as f32 * row_h).round() } else { scroll }
}

/// How a body's line is drawn: its text and kind, the code font, its left and right, the
/// palette, a row's height, the body's room (rows outside it are not drawn).
#[derive(Clone, Copy)]
struct LineDraw<'a> {
    line: &'a str,
    extension: &'static str,
    font: &'a text_layout::Font,
    across: (f32, f32),
    palette: &'a ui_components::Palette,
    row_h: f32,
    body: Rect,
    /// Points to pixels.
    scale: f32,
}

/// A body's line from `top`: whole, or wrapped at `columns` (its colors worked out once for
/// all its rows, the wrap's mark after each row but the last); `parts`: a buffer for its rows.
fn paint_line(
    (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
    draw: &LineDraw<'_>,
    (top, columns, parts): (f32, usize, &mut Vec<std::ops::Range<usize>>),
) {
    let LineDraw { line, extension, font, across: (left, right), palette, row_h, body, scale } =
        *draw;
    let px = |v: f32| (v * scale).round();
    let spec = |baseline| CodeLine {
        source: line,
        extension,
        font,
        x: left,
        baseline,
        palette,
        max_x: right,
    };
    if columns == 0 {
        draw_code(layer, text, spec(ds::optical_baseline(top, row_h, font)));
        return;
    }
    ui_components::text_options::wrap_rows(line, (columns, 4), parts);
    let runs = ui_components::code_tokens::run_ranges(line, extension, palette);
    for (k, part) in parts.iter().enumerate() {
        let row_top = top + k as f32 * row_h;
        // A long line's rows above or below the body (scrolled away): not drawn.
        if row_top + row_h < body.min_y() {
            continue;
        }
        if row_top > body.max_y() {
            break;
        }
        let baseline = ds::optical_baseline(row_top, row_h, font);
        if parts.len() == 1 {
            draw_code(layer, text, spec(baseline));
            continue;
        }
        ui_components::draw_runs_part((layer, text), spec(baseline), (&runs, part.clone()));
        // The line goes on below: the wrap's mark after this row's text.
        if k + 1 < parts.len() {
            let width = text.shape_line(&line[part.clone()], font).width;
            let mark = text.shape_line(WRAP_END, font);
            let color = palette.text_muted.with_alpha(WRAP_MARK_INK);
            ui_kit::draw_text(layer, (&mark, (left + width + px(space::XS), baseline), color));
        }
    }
}
