//! How the history is drawn.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

use crate::views::source_line::{BUTTON_GAP, CODE_PAD_X, CODE_PAD_Y, WINDOW_PAD};

/// A history row (logical pixels): its inset, its icon (below the row's top, in a line this
/// high), its text's start, its code's line (its top, its height), its meta's top.
const ROW_INSET: f32 = 2.0;
const ROW_ICON: f32 = 14.0;
const ROW_ICON_TOP: f32 = 10.0;
const ROW_LINE_H: f32 = 18.0;
const ROW_TEXT_X: f32 = 36.0;
const ROW_CODE_TOP: f32 = 5.0;
const ROW_CODE_H: f32 = 20.0;
const ROW_META_TOP: f32 = 26.0;

impl HistoryView {
    /// How the history is drawn.
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, waker, .. } = ctx;
        self.scale = scale;
        self.follow_wake(waker);
        self.refresh();
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        let pad = px(WINDOW_PAD);
        let left = b.min_x() + pad;
        let right = b.max_x() - pad;
        let layer = scene.push_layer(Some(b));
        // The search, how many it found at its right.
        let field = Rect::new((left, b.min_y() + px(space::XS)), (right - left, px(FIELD_H)));
        let placeholder = t("console.history_search");
        self.query.paint(&mut Pen { layer, text, icons, ds: &ds }, (field, true), &placeholder);
        let total = self.entries.as_ref().map_or(0, Vec::len);
        self.paint_count((layer, text), &ds, (field, total));
        // The list, the statement chosen under it, the buttons.
        let preview_h = px(PREVIEW_LINES as f32 * PREVIEW_ROW + 20.0);
        let list_top = field.max_y() + px(space::MD);
        let list_bottom = b.max_y() - px(FOOTER_H) - preview_h - px(space::MD);
        let list = Rect::new(
            (b.min_x() + px(space::MD), list_top),
            (b.size.width - px(space::XL), (list_bottom - list_top).max(px(ROW_H))),
        );
        self.list = list;
        let row_h = px(ROW_H);
        let shown = self.shown.len();
        let content = shown as f32 * row_h;
        self.max_scroll = (content - list.size.height).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);
        let search = Search::new(self.query.text());
        if !self.paint_empty(&mut Pen { layer, text, icons, ds: &ds }, list) {
            self.paint_rows((scene, text, icons), &ds, (list, &search));
        }
        self.bar.paint(scene, (p, scale), (list, content, self.scroll));
        let layer = scene.push_layer(Some(b));
        // The statement chosen, whole.
        let card = Rect::new((left, list.max_y() + px(space::MD)), (right - left, preview_h));
        layer.quad(
            Quad::filled(card, p.editor_background)
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.border),
        );
        self.paint_chosen((scene, text, icons), &ds, (card, &search));
        let layer = scene.push_layer(Some(b));
        let bh = px(ds::BUTTON_H);
        let by = b.max_y() - px(FOOTER_H) + (px(FOOTER_H) - bh) / 2.0;
        if let Some(on_yes) = self.clearing {
            self.paint_clear_question(
                &mut Pen { layer, text, icons, ds: &ds },
                Rect::new((left, by), (right - left, bh)),
                on_yes,
            );
            return;
        }
        self.paint_buttons(&mut Pen { layer, text, icons, ds: &ds }, (left, right, by), total > 0);
    }

    /// Woken when the history changes (asked once, with the view's waker).
    fn follow_wake(&mut self, waker: Option<kernel::Wake>) {
        if !self.woken
            && let (Some(histories), Some(wake)) = (&self.histories, waker)
        {
            histories.add_wake("history-view", wake);
            self.woken = true;
        }
    }

    /// What the list says when it shows no statements: still read, none run on the source
    /// yet, none found. `false`: it has some to show.
    fn paint_empty(&self, pen: &mut Pen<'_, '_>, list: Rect) -> bool {
        match &self.entries {
            None => ds::empty_state(pen, list, (&t("console.history_loading"), None)),
            Some(entries) if entries.is_empty() => ds::empty_state(
                pen,
                list,
                (
                    &i18n::tr!(
                        "console.history_empty",
                        source = self.request.as_ref().map_or("", |r| r.source_name.as_str())
                    ),
                    Some(&t("console.history_empty_detail")),
                ),
            ),
            Some(_) if self.shown.is_empty() => ds::empty_state(
                pen,
                list,
                (&i18n::tr!("console.history_none_found", query = self.query.text().trim()), None),
            ),
            Some(_) => return false,
        }
        true
    }

    /// How many it holds (how many it found of them, searching), at the search's right.
    fn paint_count(
        &self,
        (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
        ds: &Ctx<'_>,
        (field, total): (Rect, usize),
    ) {
        if total == 0 {
            return;
        }
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let count = if self.query.text().trim().is_empty() {
            i18n::tr!("console.history_count", count = total)
        } else {
            i18n::tr!("console.history_found", found = self.shown.len(), count = total)
        };
        let small = ds.ui_font(type_scale::SECONDARY);
        let shaped = text.shape_line(&count, &small);
        let inset = if self.query.text().is_empty() { COUNT_INSET } else { COUNT_INSET_CLEAR };
        draw_text(
            layer,
            (
                &shaped,
                (
                    (field.max_x() - px(inset) - shaped.width).round(),
                    ds::optical_baseline(field.min_y(), field.size.height, &small),
                ),
                p.text_muted,
            ),
        );
    }

    /// The statements found, only those in view: each its outcome's icon, its first line
    /// (what matched lit) and its detail.
    fn paint_rows(
        &mut self,
        (scene, text, icons): (&mut render_api::Scene, &mut text_layout::TextSystem, &icons::Icons),
        ds: &Ctx<'_>,
        (list, search): (Rect, &Search),
    ) {
        // Taken out while its rows are drawn (never copied), put back after.
        let Some(entries) = self.entries.take() else { return };
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let row_h = px(ROW_H);
        let rows = scene.push_layer(Some(list));
        let first = (self.scroll / row_h).floor() as usize;
        let visible = (list.size.height / row_h).ceil() as usize + 1;
        let code_font = ds.code_font(-0.5);
        let small = ds.ui_font(type_scale::LABEL);
        for (k, &i) in self.shown.iter().enumerate().skip(first).take(visible) {
            let Some(entry) = entries.get(i) else { continue };
            let top = list.min_y() + k as f32 * row_h - self.scroll;
            let rect = Rect::new((list.min_x(), top), (list.size.width, row_h));
            let chosen = k == self.selected;
            let hovered = self.hover == Some(Hit::Row(k));
            let lit = Rect::new(
                (rect.min_x(), rect.min_y() + px(ROW_INSET)),
                (rect.size.width, row_h - px(space::XS)),
            );
            ds::RowHighlight::new(chosen, hovered)
                .selected_alpha(ROW_CHOSEN)
                .hover(ds::HoverFill::Faint(ROW_HOVER))
                .paint(rows, ds, lit);
            let (icon, color) = outcome_icon(entry.outcome, p);
            if let Some(id) = icons.id(icon) {
                let s = px(ROW_ICON);
                let r = Rect::new(
                    (
                        (rect.min_x() + px(space::MD)).round(),
                        (top + px(ROW_ICON_TOP) + (px(ROW_LINE_H) - s) / 2.0).round(),
                    ),
                    (s, s),
                );
                draw_icon((rows, icons), (id, r, color));
            }
            let x = rect.min_x() + px(ROW_TEXT_X);
            let max_x = rect.max_x() - px(space::MD);
            // Its first line (the text as one line: what matched lit).
            let line = kernel::text::one_line(&entry.text).into_owned();
            let lit = search.places(&line);
            crate::views::listing::lit_code(
                &mut Pen { layer: rows, text, icons, ds },
                ((&line, &code_font), &lit),
                ((x, max_x), (top + px(ROW_CODE_TOP), px(ROW_CODE_H))),
            );
            let detail = ds::ellipsize(text, (&self.detail(entry), &small), max_x - x);
            let shaped = text.shape_line(&detail, &small);
            draw_text(
                rows,
                (
                    &shaped,
                    (
                        x.round(),
                        ds::optical_baseline(top + px(ROW_META_TOP), px(ROW_LINE_H), &small),
                    ),
                    if chosen { p.text } else { p.text_muted },
                ),
            );
            self.hits.push((rect.intersect(&list).unwrap_or(rect), Hit::Row(k)));
        }
        self.entries = Some(entries);
    }

    /// The statement chosen, whole (its first lines), what matched lit, in `card`.
    fn paint_chosen(
        &self,
        (scene, text, icons): (&mut render_api::Scene, &mut text_layout::TextSystem, &icons::Icons),
        ds: &Ctx<'_>,
        (card, search): (Rect, &Search),
    ) {
        let Some(entry) = self.chosen().cloned() else { return };
        let px = |v: f32| ds.px(v);
        let inner = Rect::new(
            (card.min_x() + px(CODE_PAD_X), card.min_y() + px(CODE_PAD_Y)),
            (card.size.width - px(CODE_PAD_X * 2.0), card.size.height - px(CODE_PAD_Y * 2.0)),
        );
        let code = scene.push_layer(Some(inner));
        let font = ds.code_font(-1.0);
        let lit = search.places(&entry.text);
        let mut at = 0;
        for (k, line) in entry.text.split('\n').enumerate() {
            if k >= PREVIEW_LINES {
                break;
            }
            let line_lit = crate::views::listing::in_line(&lit, at, line);
            at += line.len() + 1;
            let line = line.trim_end_matches('\r');
            crate::views::listing::lit_code(
                &mut Pen { layer: code, text, icons, ds },
                ((line, &font), &line_lit),
                (
                    (inner.min_x(), inner.max_x()),
                    (inner.min_y() + k as f32 * px(PREVIEW_ROW), px(PREVIEW_ROW)),
                ),
            );
        }
    }

    /// The buttons at `by`: Delete and Clear History on the left; Run Again, Insert on the
    /// right.
    fn paint_buttons(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (left, right, by): (f32, f32, f32),
        any: bool,
    ) {
        let px = |v: f32| pen.ds.px(v);
        let bh = px(ds::BUTTON_H);
        // The buttons: Delete and Clear History on the left; Run Again, Insert on the right.
        let enabled = self.chosen().is_some();
        let insert = t("console.history_insert");
        let w = ds::primary_width(pen.text, pen.ds, &[&insert]);
        let g = Rect::new((right - w, by), (w, bh));
        ds::primary_button(pen, (g, &insert), (enabled, self.hover == Some(Hit::Insert)));
        self.hits.push((g, Hit::Insert));
        let run = t("console.history_run");
        let rw = ds::primary_width(pen.text, pen.ds, &[&run]);
        let r = Rect::new((g.min_x() - px(BUTTON_GAP) - rw, by), (rw, bh));
        ds::secondary_button(pen, (r, &run), (enabled, self.hover == Some(Hit::Run)));
        self.hits.push((r, Hit::Run));
        let delete = t("console.history_delete");
        let dw = ds::primary_width(pen.text, pen.ds, &[&delete]);
        let d = Rect::new((left, by), (dw, bh));
        ds::secondary_button(pen, (d, &delete), (enabled, self.hover == Some(Hit::Delete)));
        self.hits.push((d, Hit::Delete));
        let clear = t("console.history_clear");
        let cw = ds::primary_width(pen.text, pen.ds, &[&clear]);
        let c = Rect::new((d.max_x() + px(BUTTON_GAP), by), (cw, bh));
        ds::secondary_button(pen, (c, &clear), (any, self.hover == Some(Hit::Clear)));
        self.hits.push((c, Hit::Clear));
    }
}
