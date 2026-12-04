//! How the history is drawn.

use super::*;
use ui_components::ds::Pen;

impl HistoryView {
    /// How the history is drawn.
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, waker, .. } = ctx;
        self.scale = scale;
        if !self.woken
            && let (Some(histories), Some(wake)) = (&self.histories, waker)
        {
            let wake: kernel::Wake = wake;
            histories.add_wake("history-view", wake);
            self.woken = true;
        }
        self.refresh();
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        self.hits.clear();
        let pad = px(20.0);
        let left = b.min_x() + pad;
        let right = b.max_x() - pad;
        let layer = scene.push_layer(Some(b));
        // The search, how many it found at its right.
        let field = Rect::new((left, b.min_y() + px(4.0)), (right - left, px(FIELD_H)));
        let placeholder = t("console.history_search");
        self.query.paint(&mut Pen { layer, text, icons, ds: &ds }, (field, true), &placeholder);
        let total = self.entries.as_ref().map_or(0, Vec::len);
        if total > 0 {
            let count = if self.query.text().trim().is_empty() {
                i18n::tr!("console.history_count", count = total)
            } else {
                i18n::tr!("console.history_found", found = self.shown.len(), count = total)
            };
            let small = ds.ui_font(-1.0);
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
        // The list, the statement chosen under it, the buttons.
        let preview_h = px(PREVIEW_LINES as f32 * PREVIEW_ROW + 20.0);
        let list_top = field.max_y() + px(12.0);
        let list_bottom = b.max_y() - px(FOOTER_H) - preview_h - px(12.0);
        let list = Rect::new(
            (b.min_x() + px(12.0), list_top),
            (b.size.width - px(24.0), (list_bottom - list_top).max(px(ROW_H))),
        );
        self.list = list;
        let row_h = px(ROW_H);
        let shown = self.shown.len();
        let content = shown as f32 * row_h;
        self.max_scroll = (content - list.size.height).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);
        let search = Search::new(self.query.text());
        match &self.entries {
            None => ds::empty_state(
                &mut Pen { layer, text, icons, ds: &ds },
                list,
                (&t("console.history_loading"), None),
            ),
            Some(entries) if entries.is_empty() => ds::empty_state(
                &mut Pen { layer, text, icons, ds: &ds },
                list,
                (
                    &i18n::tr!(
                        "console.history_empty",
                        source = self.request.as_ref().map_or("", |r| r.source_name.as_str())
                    ),
                    Some(&t("console.history_empty_detail")),
                ),
            ),
            Some(_) if shown == 0 => ds::empty_state(
                &mut Pen { layer, text, icons, ds: &ds },
                list,
                (&i18n::tr!("console.history_none_found", query = self.query.text().trim()), None),
            ),
            Some(entries) => {
                let rows = scene.push_layer(Some(list));
                let first = (self.scroll / row_h).floor() as usize;
                let visible = (list.size.height / row_h).ceil() as usize + 1;
                let code_font = ds.code_font(-0.5);
                let small = ds.ui_font(-1.5);
                for (k, &i) in self.shown.iter().enumerate().skip(first).take(visible) {
                    let Some(entry) = entries.get(i) else { continue };
                    let top = list.min_y() + k as f32 * row_h - self.scroll;
                    let rect = Rect::new((list.min_x(), top), (list.size.width, row_h));
                    let chosen = k == self.selected;
                    let hovered = self.hover == Some(Hit::Row(k));
                    let lit = Rect::new(
                        (rect.min_x(), rect.min_y() + px(2.0)),
                        (rect.size.width, row_h - px(4.0)),
                    );
                    ds::RowHighlight::new(chosen, hovered)
                        .selected_alpha(ROW_CHOSEN)
                        .hover(ds::HoverFill::Faint(ROW_HOVER))
                        .paint(rows, &ds, lit);
                    let (icon, color) = outcome_icon(entry.outcome, p);
                    if let Some(id) = icons.id(icon) {
                        let s = px(14.0);
                        let r = Rect::new(
                            (
                                (rect.min_x() + px(12.0)).round(),
                                (top + px(10.0) + (px(18.0) - s) / 2.0).round(),
                            ),
                            (s, s),
                        );
                        draw_icon((rows, icons), (id, r, color));
                    }
                    let x = rect.min_x() + px(36.0);
                    let max_x = rect.max_x() - px(12.0);
                    // Its first line (the text as one line: what matched lit).
                    let line = kernel::text::one_line(&entry.text).into_owned();
                    let lit = search.places(&line);
                    crate::views::listing::lit_code(
                        &mut Pen { layer: rows, text, icons, ds: &ds },
                        ((&line, &code_font), &lit),
                        ((x, max_x), (top + px(5.0), px(20.0))),
                    );
                    let detail = ds::ellipsize(text, (&self.detail(entry), &small), max_x - x);
                    let shaped = text.shape_line(&detail, &small);
                    draw_text(
                        rows,
                        (
                            &shaped,
                            (x.round(), ds::optical_baseline(top + px(26.0), px(18.0), &small)),
                            if chosen { p.text } else { p.text_muted },
                        ),
                    );
                    self.hits.push((rect.intersect(&list).unwrap_or(rect), Hit::Row(k)));
                }
            }
        }
        self.bar.paint(scene, (p, scale), (list, content, self.scroll));
        let layer = scene.push_layer(Some(b));
        // The statement chosen, whole.
        let card = Rect::new((left, list.max_y() + px(12.0)), (right - left, preview_h));
        layer.quad(
            Quad::filled(card, p.editor_background)
                .rounded(px(radius::MD))
                .bordered(ds.line(), p.border),
        );
        if let Some(entry) = self.chosen().cloned() {
            let inner = Rect::new(
                (card.min_x() + px(14.0), card.min_y() + px(10.0)),
                (card.size.width - px(28.0), card.size.height - px(20.0)),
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
                    &mut Pen { layer: code, text, icons, ds: &ds },
                    ((line, &font), &line_lit),
                    (
                        (inner.min_x(), inner.max_x()),
                        (inner.min_y() + k as f32 * px(PREVIEW_ROW), px(PREVIEW_ROW)),
                    ),
                );
            }
        }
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
        // The buttons: Delete and Clear History on the left; Run Again, Insert on the right.
        let enabled = self.chosen().is_some();
        let insert = t("console.history_insert");
        let w = ds::primary_width(text, &ds, &[&insert]);
        let g = Rect::new((right - w, by), (w, bh));
        ds::primary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (g, &insert),
            (enabled, self.hover == Some(Hit::Insert)),
        );
        self.hits.push((g, Hit::Insert));
        let run = t("console.history_run");
        let rw = ds::primary_width(text, &ds, &[&run]);
        let r = Rect::new((g.min_x() - px(10.0) - rw, by), (rw, bh));
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (r, &run),
            (enabled, self.hover == Some(Hit::Run)),
        );
        self.hits.push((r, Hit::Run));
        let delete = t("console.history_delete");
        let dw = ds::primary_width(text, &ds, &[&delete]);
        let d = Rect::new((left, by), (dw, bh));
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (d, &delete),
            (enabled, self.hover == Some(Hit::Delete)),
        );
        self.hits.push((d, Hit::Delete));
        let clear = t("console.history_clear");
        let cw = ds::primary_width(text, &ds, &[&clear]);
        let c = Rect::new((d.max_x() + px(10.0), by), (cw, bh));
        let any = total > 0;
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (c, &clear),
            (any, self.hover == Some(Hit::Clear)),
        );
        self.hits.push((c, Hit::Clear));
    }
}
