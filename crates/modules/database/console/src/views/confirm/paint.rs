//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::source_line::{
    self, BUTTON_GAP, CODE_PAD_X, CODE_PAD_Y, CODE_ROW, FOOTER_H, SOURCE_MID, SOURCE_TOP, Source,
    TEXT_H, WINDOW_PAD,
};

/// The confirmation (logical pixels): the room the source's line takes, a note's, the tick's
/// (and its row), the statements' least height; the tick's label's room kept and its gap
/// after the box; a reason's line, its icon, its text's start.
const SOURCE_ROOM: f32 = 36.0;
const NOTE_H: f32 = 28.0;
const TICK_H: f32 = 44.0;
const TICK_ROW_H: f32 = 36.0;
const CARD_LEAST: f32 = 40.0;
const TICK_TEXT_ROOM: f32 = 20.0;
const CHECK_GAP: f32 = 10.0;
const REASON_LINE_H: f32 = 24.0;
const REASON_ICON: f32 = 14.0;
const REASON_TEXT_X: f32 = 22.0;

impl ConfirmView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        let Some(request) = self.request.clone() else { return };
        let pad = px(WINDOW_PAD);
        let footer_h = px(FOOTER_H);
        let layer = scene.push_layer(Some(b));
        let mut y = b.min_y() + px(SOURCE_TOP);
        // The source: its color, its name, its production label.
        let source =
            Source { name: &request.source, color: request.color, production: request.production };
        source_line::paint(
            &mut Pen { layer, text, icons, ds: &ds },
            (b.min_x() + pad, y + px(SOURCE_MID)),
            &source,
        );
        y += px(SOURCE_ROOM);
        // What's at stake.
        y = paint_reasons(&mut Pen { layer, text, icons, ds: &ds }, (b, pad, y), &request.reasons);
        if !request.reasons.is_empty() {
            y += px(space::SM);
        }
        // Below the statements: the note, then "I understand".
        let note_h = if request.note.is_some() { px(NOTE_H) } else { 0.0 };
        let tick_h = if request.needs_tick() { px(TICK_H) } else { 0.0 };
        // As tall as its statements (2 to 12 lines, then they scroll), within the window.
        let room = (b.max_y() - footer_h - note_h - tick_h - px(space::SM) - y).max(px(CARD_LEAST));
        let card = Rect::new(
            (b.min_x() + pad, y),
            (b.size.width - 2.0 * pad, px(code_box_height(&request)).min(room)),
        );
        layer.quad(
            Quad::filled(card, p.editor_background)
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.border),
        );
        let content = self.paint_code((scene, text, &ds), card, &request);
        self.bar.paint(scene, (p, scale), (card, content + px(CODE_PAD_Y * 2.0), self.scroll));
        let layer = scene.push_layer(Some(b));
        let mut y = card.max_y() + px(space::SM);
        if let Some(note) = &request.note {
            let small = ds.ui_font(type_scale::SECONDARY);
            let shown = ds::ellipsize(text, (note, &small), card.size.width);
            let shaped = text.shape_line(&shown, &small);
            draw_text(
                layer,
                (
                    &shaped,
                    (card.min_x(), ds::optical_baseline(y, px(TEXT_H), &small)),
                    p.text_muted,
                ),
            );
            y += note_h;
        }
        if request.needs_tick() {
            let r = Rect::new((card.min_x(), y), (card.size.width, px(TICK_ROW_H)));
            self.paint_tick(&mut Pen { layer, text, icons, ds: &ds }, r);
        }
        // The buttons, right to left: the main one, Roll Back (a transaction's end), Cancel.
        self.paint_buttons(&mut Pen { layer, text, icons, ds: &ds }, (b, pad, footer_h), &request);
    }

    /// The statements in `card` (its inside scrolled), colored as SQL, only the lines in
    /// view drawn. How tall they are.
    fn paint_code(
        &mut self,
        (scene, text, ds): (&mut render_api::Scene, &mut text_layout::TextSystem, &Ctx<'_>),
        card: Rect,
        request: &ConfirmRequest,
    ) -> f32 {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let code_font = ds.code_font(-1.0);
        let row_h = px(CODE_ROW);
        let inner = Rect::new(
            (card.min_x() + px(CODE_PAD_X), card.min_y() + px(CODE_PAD_Y)),
            (card.size.width - px(CODE_PAD_X * 2.0), card.size.height - px(CODE_PAD_Y * 2.0)),
        );
        let lines = code_lines(request);
        let content = lines.len() as f32 * row_h;
        self.scroll = self.scroll.clamp(0.0, (content - inner.size.height).max(0.0));
        let code = scene.push_layer(Some(inner));
        let metrics = text.metrics(&code_font);
        for (i, line) in lines.iter().enumerate() {
            let top = inner.min_y() + i as f32 * row_h - self.scroll;
            if top + row_h < inner.min_y() || top > inner.max_y() {
                continue;
            }
            code_tokens::draw_code(
                code,
                text,
                CodeLine {
                    source: line,
                    extension: "sql",
                    font: &code_font,
                    x: inner.min_x(),
                    baseline: ui_kit::centered_baseline(top, row_h, &metrics),
                    palette: p,
                    max_x: inner.max_x(),
                },
            );
        }
        content
    }

    /// "I understand", in a danger band `r`: ticked before what's lost can run.
    fn paint_tick(&mut self, pen: &mut Pen<'_, '_>, r: Rect) {
        let p = pen.ds.palette;
        let px = |v: f32| pen.ds.px(v);
        let small = pen.ds.ui_font(type_scale::FIELD);
        ds::danger_band((pen.layer, pen.ds), r, radius::MD);
        let mid = r.min_y() + r.size.height / 2.0;
        let state = if self.understood { ds::Check::On } else { ds::Check::Off };
        let check = ds::checkbox(pen, (r.min_x() + px(space::MD), mid), (state, true));
        let label = t("console.confirm_understood");
        let shown = ds::ellipsize(
            pen.text,
            (&label, &small),
            r.max_x() - check.max_x() - px(TICK_TEXT_ROOM),
        );
        let shaped = pen.text.shape_line(&shown, &small);
        draw_text(
            pen.layer,
            (
                &shaped,
                (
                    check.max_x() + px(CHECK_GAP),
                    ds::optical_baseline(r.min_y(), r.size.height, &small),
                ),
                p.danger,
            ),
        );
        self.hits.push((r, Hit::Understood));
    }

    /// The buttons, right to left: the main one, Roll Back (a transaction's end), Cancel.
    fn paint_buttons(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (b, pad, footer_h): (Rect, f32, f32),
        request: &ConfirmRequest,
    ) {
        let px = |v: f32| pen.ds.px(v);
        let bh = px(ds::BUTTON_H);
        let by = b.max_y() - footer_h + (footer_h - bh) / 2.0;
        let go = request.go_label();
        let w = ds::primary_width(pen.text, pen.ds, &[&go]);
        let g = Rect::new((b.max_x() - pad - w, by), (w, bh));
        let hovered = self.hover == Some(Hit::Go);
        if request.kind == ConfirmKind::CloseTransaction {
            ds::primary_button(pen, (g, &go), (true, hovered));
        } else {
            ds::danger_button(pen, (g, &go), (self.can_go(), hovered));
        }
        self.hits.push((g, Hit::Go));
        let mut left = g.min_x();
        if request.kind == ConfirmKind::CloseTransaction {
            let label = t("console.close_tx_rollback");
            let rw = ds::primary_width(pen.text, pen.ds, &[&label]);
            let r = Rect::new((left - px(BUTTON_GAP) - rw, by), (rw, bh));
            ds::danger_button(pen, (r, &label), (true, self.hover == Some(Hit::Rollback)));
            self.hits.push((r, Hit::Rollback));
            left = r.min_x();
        }
        let cancel = t(if request.kind == ConfirmKind::CloseTransaction {
            "console.close_tx_keep"
        } else {
            "console.confirm_cancel"
        });
        let cw = ds::primary_width(pen.text, pen.ds, &[&cancel]);
        let c = Rect::new((left - px(BUTTON_GAP) - cw, by), (cw, bh));
        ds::secondary_button(pen, (c, &cancel), (true, self.hover == Some(Hit::Cancel)));
        self.hits.push((c, Hit::Cancel));
    }
}

/// What's at stake from `y`: each reason on its line, an alert before it. Where they end.
fn paint_reasons(
    pen: &mut Pen<'_, '_>,
    (b, pad, mut y): (Rect, f32, f32),
    reasons: &[String],
) -> f32 {
    let p = pen.ds.palette;
    let px = |v: f32| pen.ds.px(v);
    let small = pen.ds.ui_font(type_scale::FIELD);
    let line_h = px(REASON_LINE_H);
    for reason in reasons {
        let mid = y + line_h / 2.0;
        if let Some(icon) = pen.icons.id("circle-alert") {
            let s = px(REASON_ICON);
            let r = Rect::new(((b.min_x() + pad).round(), (mid - s / 2.0).round()), (s, s));
            draw_icon((pen.layer, pen.icons), (icon, r, p.danger));
        }
        let room = b.size.width - 2.0 * pad - px(REASON_TEXT_X);
        let shown = ds::ellipsize(pen.text, (reason, &small), room);
        let shaped = pen.text.shape_line(&shown, &small);
        draw_text(
            pen.layer,
            (
                &shaped,
                (
                    (b.min_x() + pad + px(REASON_TEXT_X)).round(),
                    ds::optical_baseline(y, line_h, &small),
                ),
                p.text,
            ),
        );
        y += line_h;
    }
    y
}
