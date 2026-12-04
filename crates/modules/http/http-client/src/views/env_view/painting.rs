//! How the environments' view is drawn.

use super::*;
use ui_components::ds::Pen;

impl EnvView {
    /// How the environments' view is drawn.
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint {
            bounds: b, scale, text, scene, palette: p, icons, waker, focused, ..
        } = ctx;
        self.files.set_waker(&waker);
        self.take_work();
        self.save();
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, p.editor_background));
        let mut hits = Vec::new();
        let font = ds.ui_font(0.0);
        // The bar: the folder, the JSON files.
        let bar = Rect::new((b.min_x(), b.min_y()), (b.size.width, px(BAR)));
        ds::divider((layer, &ds), (bar.min_x(), bar.max_x()), bar.max_y());
        let folder = self.files.model().folder.get().as_ref();
        let folder = folder.map(|f| f.display().to_string()).unwrap_or_default();
        let mut x = bar.max_x() - px(12.0);
        for (hit, key) in
            [(Hit::OpenPrivate, "http.env_open_private"), (Hit::OpenPublic, "http.env_open_public")]
        {
            let label = t(key);
            let w = ds::toolbar_button_width(text, &ds, &label);
            let r = Rect::new(
                (x - w, bar.min_y() + (bar.size.height - px(ds::TOOLBAR_BUTTON_H)) / 2.0),
                (w, px(ds::TOOLBAR_BUTTON_H)),
            );
            ds::toolbar_button(
                &mut Pen { layer, text, icons, ds: &ds },
                r,
                ToolbarButton {
                    label: &label,
                    icon: "file-json",
                    accent: false,
                    hovered: self.hover == Some(hit),
                },
            );
            hits.push((r, hit));
            x = r.min_x() - px(8.0);
        }
        let shown = ds::ellipsize(text, (&folder, &font), (x - bar.min_x() - px(24.0)).max(0.0));
        let shaped = text.shape_line(&shown, &font);
        draw_text(
            layer,
            (
                &shaped,
                (bar.min_x() + px(14.0), ds::optical_baseline(bar.min_y(), bar.size.height, &font)),
                p.text_muted,
            ),
        );
        // The environments' tabs.
        let tabs = Rect::new((b.min_x(), bar.max_y()), (b.size.width, px(38.0)));
        ds::divider((layer, &ds), (tabs.min_x(), tabs.max_x()), tabs.max_y());
        let mut x = tabs.min_x() + px(14.0);
        let mut style = ds::field_style(&ds, font.clone(), true);
        style.padding = px(6.0);
        let tabs_mid = tabs.min_y() + tabs.size.height / 2.0;
        for (i, name) in self.names.iter().enumerate() {
            // Its name being typed: a field in its place.
            if let Some((_, input)) = self.renaming.as_ref().filter(|(r, _)| *r == i) {
                let typed = text.shape_line(input.text(), &font).width;
                let w = (typed + px(28.0)).max(px(120.0));
                let field =
                    Rect::new((x, tabs.min_y() + px(5.0)), (w, tabs.size.height - px(10.0)));
                input.paint((layer, text), (field, focused), ("", &style));
                hits.push((field, Hit::Tab(i)));
                x = field.max_x() + px(4.0);
                continue;
            }
            let tab = UnderlineTab::new(name).on(i == self.tab);
            let at = (x, tabs.min_y(), tabs.size.height);
            let r = tab_strip::underline_tab(
                &mut Pen { layer, text, icons, ds: &ds },
                (&font, &tab),
                at,
            );
            hits.push((r, Hit::Tab(i)));
            x = r.max_x() + px(TAB_GAP);
        }
        let add = ds::square_button(&ds, (x, tabs_mid), button_size::COMPACT);
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("plus")
            .rest_tone(Tone::Neutral)
            .hovered(self.hover == Some(Hit::AddEnvironment));
        ds::button(&mut Pen { layer, text, icons, ds: &ds }, add, spec);
        hits.push((add, Hit::AddEnvironment));
        // Its variables.
        let area = Rect::new(
            (b.min_x() + px(14.0), tabs.max_y() + px(10.0)),
            (b.size.width - px(28.0), (b.max_y() - tabs.max_y() - px(14.0)).max(0.0)),
        );
        let mut style = ds::field_style(&ds, ds.code_font(-0.5), false);
        style.background = Rgba::TRANSPARENT;
        style.border = Rgba::TRANSPARENT;
        // Between the table's lines: no frame of its own, typed in or not.
        style.border_focused = Rgba::TRANSPARENT;
        let row_h = px(ROW);
        let tail = px(130.0);
        let name_w = ((area.size.width - tail) * 0.4).round();
        let focus = if focused { self.focus } else { None };
        let rows = self.lines.get(self.tab).map_or(0, Vec::len);
        // Scrolled by whole rows: none drawn half under the tabs (nor clicked there).
        let visible = (area.size.height / row_h).floor().max(1.0);
        self.row_px = row_h;
        self.visible_rows = visible as usize;
        self.max_scroll = (rows as f32 - visible).max(0.0) * row_h;
        self.scroll = self.scroll.clamp(0.0, self.max_scroll);
        let first = (self.scroll / row_h).round() * row_h;
        if let Some(lines) = self.lines.get(self.tab) {
            for (i, line) in lines.iter().enumerate() {
                let y = area.min_y() + i as f32 * row_h - first;
                if y < area.min_y() {
                    continue;
                }
                if y + row_h > area.max_y() {
                    break;
                }
                let name_r = Rect::new((area.min_x(), y + px(1.0)), (name_w, row_h - px(2.0)));
                let value_r = Rect::new(
                    (name_r.max_x() + px(6.0), y + px(1.0)),
                    ((area.size.width - tail - name_w - px(6.0)).max(0.0), row_h - px(2.0)),
                );
                line.name.paint(
                    (layer, text),
                    (name_r, focus == Some((i, false))),
                    (&t("http.cell_name"), &style),
                );
                line.value.paint(
                    (layer, text),
                    (value_r, focus == Some((i, true))),
                    (&t("http.cell_value"), &style),
                );
                hits.push((name_r, Hit::Cell(i, false)));
                hits.push((value_r, Hit::Cell(i, true)));
                let mid = y + row_h / 2.0;
                let check = ds::checkbox(
                    &mut Pen { layer, text, icons, ds: &ds },
                    (value_r.max_x() + px(12.0), mid),
                    (if line.private { Check::On } else { Check::Off }, true),
                );
                let label = text.shape_line(&t("http.env_private"), &ds.ui_font(-1.0));
                draw_text(
                    layer,
                    (
                        &label,
                        (
                            check.max_x() + px(6.0),
                            ds::optical_baseline(y, row_h, &ds.ui_font(-1.0)),
                        ),
                        p.text_muted,
                    ),
                );
                hits.push((
                    Rect::new(
                        (check.min_x(), y),
                        (check.size.width + px(6.0) + label.width, row_h),
                    ),
                    Hit::Private(i),
                ));
                // Removing it: in the danger color under the mouse.
                let at = area.max_x() - px(TRASH_RIGHT) - px(button_size::SMALL) / 2.0;
                let trash = ds::square_button(&ds, (at, mid), button_size::SMALL);
                let spec = ButtonSpec::new(ButtonKind::Ghost)
                    .icon("trash")
                    .rest_tone(Tone::Neutral)
                    .hover_content_tone(Tone::Danger)
                    .hovered(self.hover == Some(Hit::Remove(i)));
                ds::button(&mut Pen { layer, text, icons, ds: &ds }, trash, spec);
                hits.push((trash, Hit::Remove(i)));
                ds::divider((layer, &ds), (area.min_x(), area.max_x()), y + row_h);
            }
        }
        let rows_r = Rect::new((b.min_x(), area.min_y()), (b.size.width, visible * row_h));
        self.bar.paint(scene, (p, scale), (rows_r, rows as f32 * row_h, first));
        // A name that can't be one, else why the files weren't written.
        let said = self.error.as_ref().or(self.files.model().error.get().as_ref());
        if let Some(why) = said {
            let layer = scene.push_layer(Some(b));
            let shaped = text.shape_line(why, &ds.ui_font(-1.0));
            draw_text(layer, (&shaped, (area.min_x(), area.max_y() - px(8.0)), p.danger));
        }
        self.hits = hits;
    }
}
