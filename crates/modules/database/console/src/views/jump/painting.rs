//! How the jump's list is drawn.

use super::*;
use ui_components::ds::Pen;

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
        let width = px(WIDTH).min(v.size.width - px(32.0));
        let field_h = px(FIELD_H) + px(space::SM) * 2.0;
        let height = px(HEADER_H) + field_h + pad + shown as f32 * px(ROW_H) + pad + px(FOOTER_H);
        let x = (v.min_x() + (v.size.width - width) / 2.0).max(v.min_x() + px(16.0));
        let y = (v.min_y() + v.size.height * 0.18)
            .min(v.max_y() - height - px(ds::POPOVER_GAP))
            .max(v.min_y() + px(8.0));
        let panel = Rect::new((x.round(), y.round()), (width.round(), height));
        self.panel = panel;
        let layer = scene.push_layer(None);
        ds::surface_with((layer, &ds), panel, ((Elevation::High, radius::LG), p.hover_background));
        let layer = scene.push_layer(Some(panel));
        // The header: the icon in its tile, the title and the source, `esc`.
        let mid = panel.min_y() + px(HEADER_H) / 2.0;
        let tile_rect =
            ds::icon_tile((layer, icons, &ds), (panel.min_x() + px(space::LG), mid), "console");
        let esc = ds::keycap(
            &mut Pen { layer, text, icons, ds: &ds },
            ("esc", self.hover == Some(Hit::Esc)),
            (panel.max_x() - px(space::LG), mid),
        );
        self.hits.push((esc, Hit::Esc));
        let tx = tile_rect.max_x() + px(space::MD);
        let title_font = ds.ui_font(0.5).with_weight(text_layout::Font::SEMIBOLD);
        let shaped = text.shape_line(&t("console.jump_title"), &title_font);
        draw_text(
            layer,
            (&shaped, (tx, ds::optical_baseline(mid - px(17.0), px(18.0), &title_font)), p.text),
        );
        let small = ds.ui_font(-1.0);
        let subject = ds::ellipsize_middle(
            text,
            (&data.source_name, &small),
            esc.min_x() - px(space::MD) - tx,
        );
        let shaped = text.shape_line(&subject, &small);
        draw_text(
            layer,
            (&shaped, (tx, ds::optical_baseline(mid + px(1.0), px(16.0), &small)), p.text_muted),
        );
        ds::divider((layer, &ds), (panel.min_x(), panel.max_x()), panel.min_y() + px(HEADER_H));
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
        let label_font = ds.ui_font(0.0);
        let lit_font = ds.ui_font(0.0).with_weight(text_layout::Font::SEMIBOLD);
        let detail_font = ds.code_font(-1.5);
        let code_font = ds.code_font(-1.5);
        let row_h = px(ROW_H);
        for row in self.first..(self.first + shown).min(rows) {
            let top = list.min_y() + (row - self.first) as f32 * row_h;
            let rect = Rect::new((panel.min_x() + pad, top), (panel.size.width - pad * 2.0, row_h));
            let chosen = row == self.selected;
            ds::RowHighlight::new(chosen, self.hover == Some(Hit::Row(row)))
                .selected_alpha(ROW_CHOSEN)
                .hover(ds::HoverFill::Faint(ROW_HOVER))
                .paint(rows_layer, &ds, rect);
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
            if let Some(id) = icons.id(icon) {
                let s = px(16.0);
                let color = if chosen { p.accent } else { p.text_muted };
                draw_icon(
                    (rows_layer, icons),
                    (id, Rect::new((inner, (top + (row_h - s) / 2.0).round()), (s, s)), color),
                );
            }
            let text_x = inner + px(28.0);
            let mut right = rect.max_x() - px(space::MD);
            // A console's own buttons, while it's chosen or under the mouse.
            let hovered = matches!(self.hover, Some(Hit::Row(r) | Hit::Rename(r) | Hit::Delete(r)) if r == row);
            if row > 0 && (chosen || hovered) {
                for (icon, hit) in [("trash", Hit::Delete(row)), ("file-pen", Hit::Rename(row))] {
                    let b = ds::square_button(
                        &ds,
                        (right - px(button_size::MEDIUM), top + row_h / 2.0),
                        button_size::MEDIUM,
                    );
                    // Muted at rest, lit under the mouse.
                    let spec = ButtonSpec::new(ButtonKind::Ghost)
                        .icon(icon)
                        .rest_tone(Tone::Neutral)
                        .hovered(self.hover == Some(hit));
                    ds::button(&mut Pen { layer: rows_layer, text, icons, ds: &ds }, b, spec);
                    self.hits.push((b, hit));
                    right = b.min_x() - px(space::XS);
                }
            }
            // The name, what matched in it in bold and the accent's color.
            let shown_name = ds::ellipsize(text, (&name, &label_font), right - text_x);
            let base = ds::optical_baseline(top + px(7.0), px(18.0), &label_font);
            let mut nx = text_x;
            for (i, ch) in shown_name.char_indices() {
                let lit = name_lit.iter().any(|r| r.start == i);
                let piece = &shown_name[i..i + ch.len_utf8()];
                let font = if lit { &lit_font } else { &label_font };
                let shaped = text.shape_line(piece, font);
                draw_text(
                    rows_layer,
                    (&shaped, (nx.round(), base), if lit { p.accent } else { p.text }),
                );
                nx += shaped.width;
            }
            // Under it: the line of its text that matched (lit), else its last run.
            match line {
                Some((line, lit)) => {
                    crate::views::listing::lit_code(
                        &mut Pen { layer: rows_layer, text, icons, ds: &ds },
                        ((&line, &code_font), &lit),
                        ((text_x, right), (top + px(27.0), px(20.0))),
                    );
                    // Its last run at the right of the name.
                    let shaped = text.shape_line(&detail, &detail_font);
                    if nx + px(16.0) + shaped.width < right {
                        draw_text(
                            rows_layer,
                            (
                                &shaped,
                                (
                                    (right - shaped.width).round(),
                                    ds::optical_baseline(top + px(7.0), px(18.0), &detail_font),
                                ),
                                p.text_muted,
                            ),
                        );
                    }
                }
                None => {
                    let detail =
                        ds::ellipsize_middle(text, (&detail, &detail_font), right - text_x);
                    let shaped = text.shape_line(&detail, &detail_font);
                    draw_text(
                        rows_layer,
                        (
                            &shaped,
                            (text_x, ds::optical_baseline(top + px(28.0), px(16.0), &detail_font)),
                            if chosen { p.code_text } else { p.text_muted },
                        ),
                    );
                }
            }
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
        // Nothing found: said under "New Query Console".
        if self.found.is_empty() && !self.filter.text().trim().is_empty() && shown == 1 {
            let note = i18n::tr!("console.jump_none", query = self.filter.text().trim());
            let shaped = text.shape_line(&note, &small);
            draw_text(
                layer,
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
        ds::footer(&mut Pen { layer, text, icons, ds: &ds }, foot, hints);
    }
}
