//! The remote folder chosen: its contents, the root's chip, the tree and its rows, the exclusions.

use super::*;

impl ConnectView {
    pub(in crate::views::connect_view) fn paint_folder(
        &mut self,
        pen: Pen<'_, '_>,
        column: Column,
        (y, body): (&mut f32, Rect),
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = column;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(-0.5);
        let mono = ds.code_font(-0.5);
        // "Up", and where we are (typed: gone there with ↵).
        let field_h = px(38.0);
        let up = Rect::new((x0, *y), (px(38.0), field_h));
        let spec =
            ButtonSpec::new(ButtonKind::Soft).icon("arrow-up").hovered(self.hover == Some(Hit::Up));
        ds::button(&mut Pen { layer, text, icons, ds }, up, spec);
        self.hits.push((up, Hit::Up));
        let r = Rect::new((up.max_x() + px(8.0), *y), (width - up.size.width - px(8.0), field_h));
        let style = TextInputStyle { font: mono, ..self.style(ds) };
        self.input(Field::Path).paint((layer, text), (r, !self.on_list), ("/", &style));
        self.hits.push((r, Hit::Field(Field::Path)));
        self.completed_field = r;
        *y += field_h + px(10.0);
        if *self.model().waiting.get() > 0 && self.listing().is_empty() {
            let loading = t("remote.listing");
            ds::loader(
                &mut Pen { layer, text, icons, ds },
                (x0, *y + px(14.0)),
                &ds::Loader::with_text(&loading),
            );
            *y += px(36.0);
            return;
        }
        // The folder's entries, in a card.
        let row_h = px(34.0);
        let inset = px(6.0);
        if !self.listing().is_empty() {
            let card =
                Rect::new((x0, *y), (width, self.listing().len() as f32 * row_h + 2.0 * inset));
            layer.quad(
                Quad::filled(card, Rgba::TRANSPARENT)
                    .rounded(px(radius::LG))
                    .bordered(ds.line(), p.card_border),
            );
            *y += inset;
        }
        let (x0, width) = (x0 + inset, width - 2.0 * inset);
        for (i, entry) in self.wizard.model().listing.get().iter().enumerate() {
            let top = *y;
            *y += row_h;
            if top + row_h < body.min_y() || top > body.max_y() {
                continue;
            }
            let row = Rect::new((x0, top), (width, row_h));
            let name = entry.path.rsplit('/').next().unwrap_or(&entry.path);
            let chosen = self.on_list && self.highlight == Some(i);
            lit_row(chosen, entry.is_dir && self.hover == Some(Hit::Enter(i)))
                .paint(layer, ds, row);
            let (icon, color) = if entry.is_dir {
                ("folder", p.folder_icon)
            } else {
                ("file", p.text_muted.with_alpha(0.6))
            };
            if let Some(id) = icons.id(icon) {
                let s = px(16.0);
                ui_kit::draw_icon(
                    (layer, icons),
                    (id, Rect::new((x0 + px(8.0), top + (row_h - s) / 2.0), (s, s)), color),
                );
            }
            let label = text.shape_line(name, &font);
            let label_color = if entry.is_dir { p.text } else { p.text_muted };
            draw_text(
                layer,
                (&label, (x0 + px(34.0), ds::optical_baseline(top, row_h, &font)), label_color),
            );
            if entry.is_dir {
                // A folder opens: a chevron says so.
                let s = px(12.0);
                let at = Rect::new((row.max_x() - px(12.0) - s, top + (row_h - s) / 2.0), (s, s));
                tree::chevron((layer, icons), at, (false, p.text_muted));
                self.hits.push((row, Hit::Enter(i)));
            }
        }
        if !self.listing().is_empty() {
            *y += inset;
        }
    }

    /// The last step: the folder, how it's worked on, the transfers, the tree, where it's
    /// saved.
    pub(in crate::views::connect_view) fn paint_contents(
        &mut self,
        mut pen: Pen<'_, '_>,
        column: Column,
        y: &mut f32,
    ) {
        let fonts = Fonts::of(pen.ds);
        self.paint_root_chip(pen.lend(), (column, &fonts), y);
        self.paint_modes(pen.lend(), (column, &fonts), y);
        self.paint_transfers(pen.lend(), (column, &fonts), y);
        let auto = (self.form_choices().auto_upload, "remote.auto_upload", Hit::AutoUpload);
        self.paint_option(pen.lend(), (column, &fonts), (y, auto));
        let moves = (self.form_choices().moves, "remote.moves", Hit::Moves);
        self.paint_option(pen.lend(), (column, &fonts), (y, moves));
        *y += pen.ds.px(8.0);
        self.paint_write_as(pen.lend(), (column, &fonts), y);
        self.paint_tree(pen.lend(), (column, &fonts), y);
        self.paint_exclusions(pen.lend(), (column, &fonts), y);
        self.paint_saving(pen, column, y);
    }

    /// The chosen folder, in a chip.
    pub(in crate::views::connect_view) fn paint_root_chip(
        &self,
        pen: Pen<'_, '_>,
        (column, fonts): (Column, &Fonts),
        y: &mut f32,
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = column;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Fonts { small, mono, .. } = fonts;
        // Editing, on the form: the saved folder ("Continue" browses from it).
        let key =
            if self.step() == Step::Connection { "remote.server_folder" } else { "remote.from" };
        let from = text.shape_line(&t(key), small);
        let row_h = px(28.0);
        draw_text(layer, (&from, (x0, ds::optical_baseline(*y, row_h, small)), p.text_muted));
        let chip_x = x0 + from.width + px(12.0);
        let path =
            ds::ellipsize(text, (self.root(), mono), (width - from.width - px(40.0)).max(0.0));
        ds::Badge::new(&path)
            .color(p.accent)
            .fill_alpha(CHIP_FILL)
            .font(mono)
            .size(ds::BadgeSize::Custom(FOLDER_CHIP_H))
            .pad(FOLDER_CHIP_PAD)
            .radius(radius::SM)
            .paint(&mut Pen { layer, text, icons, ds }, chip_x, *y + row_h / 2.0);
        *y += row_h + px(18.0);
    }

    /// The folder's tree under its hint (a loader while it's listed), one row per entry.
    pub(in crate::views::connect_view) fn paint_tree(
        &mut self,
        mut pen: Pen<'_, '_>,
        (column, fonts): (Column, &Fonts),
        y: &mut f32,
    ) {
        let ds = pen.ds;
        let x0 = column.x0;
        let px = |v: f32| ds.px(v);
        let small = &fonts.small;
        let hint = pen.text.shape_line(&t("remote.contents_hint"), small);
        draw_text(
            pen.layer,
            (&hint, (x0, ds::optical_baseline(*y, px(18.0), small)), ds.palette.text_muted),
        );
        *y += px(28.0);
        if self.tree().is_empty() && *self.model().waiting.get() > 0 {
            let loading = t("remote.listing");
            let loader = ds::Loader::with_text(&loading);
            ds::loader(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                (x0, *y + px(14.0)),
                &loader,
            );
            *y += px(36.0);
        }
        let row_h = px(30.0);
        for i in 0..self.tree().len() {
            let top = *y;
            *y += row_h;
            self.paint_tree_row(pen.lend(), (column, fonts), (i, top));
        }
        *y += px(14.0);
    }

    /// A row of the tree: a checkbox (included), the chevron of a folder, the name.
    pub(in crate::views::connect_view) fn paint_tree_row(
        &mut self,
        pen: Pen<'_, '_>,
        (column, fonts): (Column, &Fonts),
        (i, top): (usize, f32),
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = column;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let font = &fonts.ui;
        let row_h = px(30.0);
        let node = self.tree()[i].clone();
        let indent = node.depth as f32 * px(18.0);
        let mid = top + row_h / 2.0;
        // The whole line: selected in the accent, under the mouse in a light tint (a
        // little apart from the next one's, so two lit ones don't touch).
        let line = Rect::new((x0, top + px(1.5)), (width, row_h - px(3.0)));
        // The guides: a line down from each folder above it, under its checkbox (left
        // of its children's).
        let guide_x = |level: usize| x0 + level as f32 * px(18.0) + px(14.0);
        let guide_w = ds.line().max(1.0);
        tree::guides(layer, (0..node.depth, guide_x), ((top, row_h), guide_w, p.indent_guide));
        let lit = matches!(self.hover, Some(Hit::Check(h) | Hit::Expand(h)) if h == i);
        if self.on_list && self.highlight == Some(i) {
            tree::highlight(layer, line, (p.accent.with_alpha(0.14), px(radius::MD)));
        } else if lit {
            tree::highlight(layer, line, (p.text.with_alpha(0.05), px(radius::MD)));
        }
        let by_parent = !self.excluded().contains(&node.path) && self.is_excluded(&node.path);
        let state = if self.is_excluded(&node.path) { Check::Off } else { Check::On };
        let check = ds::checkbox(
            &mut Pen { layer, text, icons, ds },
            (x0 + indent + px(6.0), mid),
            (state, !by_parent),
        );
        self.hits.push((
            Rect::new(
                (check.min_x() - px(4.0), check.min_y() - px(4.0)),
                (check.size.width + px(8.0), check.size.height + px(8.0)),
            ),
            Hit::Check(i),
        ));
        let mut x = check.max_x() + px(8.0);
        if node.is_dir {
            let s = px(12.0);
            let at = Rect::new((x, mid - s / 2.0), (s, s));
            tree::chevron((layer, icons), at, (node.expanded, p.text_muted));
        }
        x += px(16.0);
        let (icon, color) =
            if node.is_dir { ("folder", p.folder_icon) } else { ("file", p.text_muted) };
        if let Some(id) = icons.id(icon) {
            let s = px(15.0);
            ui_kit::draw_icon((layer, icons), (id, Rect::new((x, mid - s / 2.0), (s, s)), color));
        }
        x += px(22.0);
        let name = node.path.rsplit('/').next().unwrap_or(&node.path);
        let shaped = text.shape_line(name, font);
        let color =
            if self.is_excluded(&node.path) { p.text_muted.with_alpha(0.6) } else { p.text };
        draw_text(layer, (&shaped, (x, ds::optical_baseline(top, row_h, font)), color));
        // The rest of the line: a folder opens / closes, a file is checked.
        let rest = Rect::new(
            (check.max_x() + px(4.0), top),
            ((line.max_x() - check.max_x() - px(4.0)).max(0.0), row_h),
        );
        self.hits.push((rest, if node.is_dir { Hit::Expand(i) } else { Hit::Check(i) }));
    }

    /// The exclusions, with their full paths (each with an × that includes it again).
    pub(in crate::views::connect_view) fn paint_exclusions(
        &mut self,
        pen: Pen<'_, '_>,
        (column, fonts): (Column, &Fonts),
        y: &mut f32,
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = column;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Fonts { small, mono, .. } = fonts;
        let excluded = self.exclusions();
        if excluded.is_empty() {
            return;
        }
        let title = text.shape_line(&tr!("remote.excluded", count = excluded.len()), small);
        draw_text(layer, (&title, (x0, ds::optical_baseline(*y, px(18.0), small)), p.text_muted));
        *y += px(24.0);
        for (i, path) in excluded.iter().enumerate() {
            let row = Rect::new((x0, *y), (width, px(26.0)));
            let shaped = text.shape_line(path, mono);
            draw_text(
                layer,
                (
                    &shaped,
                    (x0 + px(8.0), ds::optical_baseline(row.min_y(), row.size.height, mono)),
                    p.text,
                ),
            );
            let size = px(18.0);
            let close = Rect::new(
                (row.max_x() - size - px(4.0), row.min_y() + (row.size.height - size) / 2.0),
                (size, size),
            );
            let spec = quiet_icon("x").round().hovered(self.hover == Some(Hit::Unexclude(i)));
            ds::button(&mut Pen { layer, text, icons, ds }, close, spec);
            self.hits.push((close, Hit::Unexclude(i)));
            *y += px(26.0);
        }
        *y += px(10.0);
    }
}
