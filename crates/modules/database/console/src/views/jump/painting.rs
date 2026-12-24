//! How the jump's list is drawn.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The jump list (logical pixels): its room on both sides together; its head (the title above
/// the middle and its line, the subject below it and its line); a row (its icon, its text's
/// start, its label's top and line, the matched line's top and height, its detail's top and
/// line).
const MARGINS: f32 = 32.0;
const TITLE_UP: f32 = 17.0;
const TITLE_H: f32 = 18.0;
const SUBJECT_DOWN: f32 = 1.0;
const SUBJECT_H: f32 = 16.0;
const ROW_ICON: f32 = 16.0;
const ROW_TEXT_X: f32 = 28.0;
const LABEL_TOP: f32 = 7.0;
const LABEL_H: f32 = 18.0;
const MATCH_TOP: f32 = 27.0;
const MATCH_H: f32 = 20.0;
const DETAIL_TOP: f32 = 28.0;
const DETAIL_H: f32 = 16.0;

impl JumpView {
    /// How the jump's list is drawn.
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: v, scale, text, scene, palette: p, icons, waker, .. } = ctx;
        self.read_texts(waker);
        self.refilter();
        let ds = Ctx::new(p, scale);
        let px = |x: f32| ds.px(x);
        self.hits.clear();
        let Some(data) = self.data.clone() else { return };
        let rows = self.rows();
        let shown = rows.min(VISIBLE);
        let pad = px(space::SM);
        let width = px(WIDTH).min(v.size.width - px(MARGINS));
        let field_h = px(FIELD_H) + px(space::SM) * 2.0;
        let height = px(HEADER_H) + field_h + pad + shown as f32 * px(ROW_H) + pad + px(FOOTER_H);
        let x = (v.min_x() + (v.size.width - width) / 2.0).max(v.min_x() + px(space::LG));
        let y = (v.min_y() + v.size.height * 0.18)
            .min(v.max_y() - height - px(ds::POPOVER_GAP))
            .max(v.min_y() + px(space::SM));
        let panel = Rect::new((x.round(), y.round()), (width.round(), height));
        self.panel = panel;
        let layer = scene.push_layer(None);
        ds::surface_with((layer, &ds), panel, ((Elevation::High, radius::LG), p.hover_background));
        let layer = scene.push_layer(Some(panel));
        // The header: the icon in its tile, the title and the source, `esc`.
        self.paint_header(&mut Pen { layer, text, icons, ds: &ds }, (panel, &data.source_name));
        // The filter, with the keyboard.
        let field = Rect::new(
            (panel.min_x() + px(space::LG), panel.min_y() + px(HEADER_H) + px(space::SM)),
            (panel.size.width - px(space::LG) * 2.0, px(FIELD_H)),
        );
        let placeholder = t("console.jump_filter");
        self.filter.paint(&mut Pen { layer, text, icons, ds: &ds }, (field, true), &placeholder);
        // The rows shown.
        let list_top = field.max_y() + px(space::SM) + pad;
        let list =
            Rect::new((panel.min_x(), list_top), (panel.size.width, shown as f32 * px(ROW_H)));
        self.first = self.first.min(rows.saturating_sub(VISIBLE));
        let rows_layer = scene.push_layer(Some(list));
        let row_h = px(ROW_H);
        for row in self.first..(self.first + shown).min(rows) {
            let top = list.min_y() + (row - self.first) as f32 * row_h;
            let rect = Rect::new((panel.min_x() + pad, top), (panel.size.width - pad * 2.0, row_h));
            let chosen = row == self.selected;
            ds::RowHighlight::new(chosen, self.hover == Some(Hit::Row(row)))
                .selected_alpha(ROW_CHOSEN)
                .hover(ds::HoverFill::Faint(ROW_HOVER))
                .paint(rows_layer, &ds, rect);
            self.paint_row(
                &mut Pen { layer: rows_layer, text, icons, ds: &ds },
                (row, rect, chosen),
                &data,
            );
            self.hits.push((rect, Hit::Row(row)));
        }
        // The app's scrollbar when there are more rows than shown (a row its unit).
        self.unit = px(ROW_H);
        if rows > VISIBLE {
            let content = self.unit * rows as f32;
            let offset = self.unit * self.first as f32;
            self.bar.paint(scene, (p, scale), (list, content, offset));
        } else {
            self.bar = ui_components::EdgeScrollbar::default();
        }
        let layer = scene.push_layer(Some(panel));
        self.paint_bottom(&mut Pen { layer, text, icons, ds: &ds }, (panel, list, shown));
    }

    /// The header: the icon in its tile, the title and the source, `esc`.
    fn paint_header(&mut self, pen: &mut Pen<'_, '_>, (panel, source_name): (Rect, &str)) {
        let p = pen.ds.palette;
        let px = |x: f32| pen.ds.px(x);
        let mid = panel.min_y() + px(HEADER_H) / 2.0;
        let tile_rect = ds::icon_tile(
            (pen.layer, pen.icons, pen.ds),
            (panel.min_x() + px(space::LG), mid),
            "console",
        );
        let esc = ds::keycap(
            pen,
            ("esc", self.hover == Some(Hit::Esc)),
            (panel.max_x() - px(space::LG), mid),
        );
        self.hits.push((esc, Hit::Esc));
        let tx = tile_rect.max_x() + px(space::MD);
        let title_font =
            pen.ds.ui_font(type_scale::HEADING_XS).with_weight(text_layout::Font::SEMIBOLD);
        let shaped = pen.text.shape_line(&t("console.jump_title"), &title_font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (tx, ds::optical_baseline(mid - px(TITLE_UP), px(TITLE_H), &title_font)),
                p.text,
            ),
        );
        let small = pen.ds.ui_font(type_scale::SECONDARY);
        let subject =
            ds::ellipsize_middle(pen.text, (source_name, &small), esc.min_x() - px(space::MD) - tx);
        let shaped = pen.text.shape_line(&subject, &small);
        draw_text(
            pen.layer,
            (
                &shaped,
                (tx, ds::optical_baseline(mid + px(SUBJECT_DOWN), px(SUBJECT_H), &small)),
                p.text_muted,
            ),
        );
        ds::Divider::across((panel.min_x(), panel.max_x()), panel.min_y() + px(HEADER_H))
            .paint((pen.layer, pen.ds));
    }

    /// Row `row` (the first: a new console), lit while `chosen`: its icon, its name (what
    /// matched lit), its buttons while chosen or under the mouse, and under it the line of
    /// its text that matched, else its last run.
    fn paint_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (row, rect, chosen): (usize, Rect, bool),
        data: &JumpData,
    ) {
        let p = pen.ds.palette;
        let px = |x: f32| pen.ds.px(x);
        let (top, row_h) = (rect.min_y(), rect.size.height);
        let label_font = pen.ds.ui_font(type_scale::BODY);
        let inner = rect.min_x() + px(space::MD);
        let (icon, name, detail, name_lit, line) = if row == 0 {
            ("plus", t("console.new_console"), data.source_name.clone(), Vec::new(), None)
        } else {
            let found = &self.found[row - 1];
            let console = &data.consoles[found.index];
            (
                "console",
                console.name.clone(),
                console.detail.clone(),
                found.name_lit.clone(),
                found.line.clone(),
            )
        };
        if let Some(id) = pen.icons.id(icon) {
            let s = px(ROW_ICON);
            let color = if chosen { p.accent } else { p.text_muted };
            draw_icon(
                (pen.layer, pen.icons),
                (id, Rect::new((inner, (top + (row_h - s) / 2.0).round()), (s, s)), color),
            );
        }
        let text_x = inner + px(ROW_TEXT_X);
        let right = rect.max_x() - px(space::MD);
        // A console's own buttons, while it's chosen or under the mouse.
        let right = self.paint_row_buttons(pen, (row, top, row_h), (chosen, right));
        // The name, what matched in it in bold and the accent's color.
        let shown_name = ds::ellipsize(pen.text, (&name, &label_font), right - text_x);
        let base = ds::optical_baseline(top + px(LABEL_TOP), px(LABEL_H), &label_font);
        let nx = paint_lit_name(pen, (&shown_name, &name_lit), (text_x, base));
        // Under it: the line of its text that matched (lit), else its last run.
        paint_row_detail(pen, (line, &detail), ((text_x, right), (top, nx), chosen));
    }

    /// A console's own buttons (delete, rename), right to left from `right`, while it's
    /// chosen or under the mouse. Where the room left of them ends.
    fn paint_row_buttons(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (row, top, row_h): (usize, f32, f32),
        (chosen, mut right): (bool, f32),
    ) -> f32 {
        let px = |x: f32| pen.ds.px(x);
        let hovered =
            matches!(self.hover, Some(Hit::Row(r) | Hit::Rename(r) | Hit::Delete(r)) if r == row);
        if row > 0 && (chosen || hovered) {
            for (icon, hit) in [("trash", Hit::Delete(row)), ("file-pen", Hit::Rename(row))] {
                let b = ds::square_button(
                    pen.ds,
                    (right - px(button_size::MEDIUM), top + row_h / 2.0),
                    button_size::MEDIUM,
                );
                // Muted at rest, lit under the mouse.
                let spec = ButtonSpec::new(ButtonKind::Ghost)
                    .icon(icon)
                    .rest_tone(Tone::Neutral)
                    .hovered(self.hover == Some(hit));
                ds::button(pen, b, spec);
                self.hits.push((b, hit));
                right = b.min_x() - px(space::XS);
            }
        }
        right
    }

    /// Under the rows: nothing found said (under "New Query Console"), and the footer's keys.
    fn paint_bottom(&mut self, pen: &mut Pen<'_, '_>, (panel, list, shown): (Rect, Rect, usize)) {
        let p = pen.ds.palette;
        let px = |x: f32| pen.ds.px(x);
        let pad = px(space::SM);
        let small = pen.ds.ui_font(type_scale::SECONDARY);
        // Nothing found: said under "New Query Console".
        if self.found.is_empty() && !self.filter.text().trim().is_empty() && shown == 1 {
            let note = i18n::tr!("console.jump_none", query = self.filter.text().trim());
            let shaped = pen.text.shape_line(&note, &small);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (
                        (panel.min_x() + (panel.size.width - shaped.width) / 2.0).round(),
                        ds::optical_baseline(list.max_y(), pad, &small),
                    ),
                    p.text_muted,
                ),
            );
        }
        // The footer: the keys.
        let foot = Rect::new(
            (panel.min_x(), panel.max_y() - px(FOOTER_H)),
            (panel.size.width, px(FOOTER_H)),
        );
        let (choose, open, close) = (t("keys.choose"), t("console.choose_open"), t("keys.close"));
        let hints: &[KeyHint<'_>] = &[(&["↑", "↓"], &choose), (&["↵"], &open), (&["esc"], &close)];
        ds::footer(pen, foot, hints);
    }
}

/// A console's name from `x` on `base`, what matched in it (`lit`) in bold and the accent's
/// color. Where it ends.
fn paint_lit_name(
    pen: &mut Pen<'_, '_>,
    (shown_name, name_lit): (&str, &[std::ops::Range<usize>]),
    (text_x, base): (f32, f32),
) -> f32 {
    let p = pen.ds.palette;
    let label_font = pen.ds.ui_font(type_scale::BODY);
    let lit_font = pen.ds.ui_font(type_scale::BODY).with_weight(text_layout::Font::SEMIBOLD);
    let mut nx = text_x;
    for (i, ch) in shown_name.char_indices() {
        let lit = name_lit.iter().any(|r| r.start == i);
        let piece = &shown_name[i..i + ch.len_utf8()];
        let font = if lit { &lit_font } else { &label_font };
        let shaped = pen.text.shape_line(piece, font);
        draw_text(pen.layer, (&shaped, (nx.round(), base), if lit { p.accent } else { p.text }));
        nx += shaped.width;
    }
    nx
}

/// A console's line that matched, and where in it.
type MatchedLine = (String, Vec<std::ops::Range<usize>>);

/// Under a row's name: the line of its text that matched (lit), its last run at the name's
/// right when there's room; else its last run under the name.
fn paint_row_detail(
    pen: &mut Pen<'_, '_>,
    (line, detail): (Option<MatchedLine>, &str),
    ((text_x, right), (top, nx), chosen): ((f32, f32), (f32, f32), bool),
) {
    let p = pen.ds.palette;
    let px = |x: f32| pen.ds.px(x);
    let detail_font = pen.ds.code_font(-1.5);
    let code_font = pen.ds.code_font(-1.5);
    match line {
        Some((line, lit)) => {
            crate::views::listing::lit_code(
                pen,
                ((&line, &code_font), &lit),
                ((text_x, right), (top + px(MATCH_TOP), px(MATCH_H))),
            );
            // Its last run at the right of the name.
            let shaped = pen.text.shape_line(detail, &detail_font);
            if nx + px(space::LG) + shaped.width < right {
                draw_text(
                    pen.layer,
                    (
                        &shaped,
                        (
                            (right - shaped.width).round(),
                            ds::optical_baseline(top + px(LABEL_TOP), px(LABEL_H), &detail_font),
                        ),
                        p.text_muted,
                    ),
                );
            }
        }
        None => {
            let detail = ds::ellipsize_middle(pen.text, (detail, &detail_font), right - text_x);
            let shaped = pen.text.shape_line(&detail, &detail_font);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (
                        text_x,
                        ds::optical_baseline(top + px(DETAIL_TOP), px(DETAIL_H), &detail_font),
                    ),
                    if chosen { p.code_text } else { p.text_muted },
                ),
            );
        }
    }
}
