//! The remote folder chosen: its contents, the root's chip, the tree and its rows, the exclusions.

use super::*;
use ui_components::ds::space;

/// The folders (logical pixels): below the folder's field, a loader's middle and its step,
/// the tree's inset and the room after it, the root's chip (its height, its text's room, after
/// it), the hint's room; the exclusions (their label's room, a row, its remove button, after
/// them).
const BELOW_FOLDER: f32 = 10.0;
const LOADER_MID: f32 = 14.0;
const LOADER_STEP: f32 = 36.0;
const TREE_INSET: f32 = 6.0;
const TREE_FOOT: f32 = 14.0;
const ROOT_CHIP_H: f32 = 28.0;
const ROOT_TEXT_ROOM: f32 = 40.0;
const ROOT_GAP: f32 = 18.0;
const HINT_ROOM: f32 = 28.0;
const EXCLUSIONS_LABEL_ROOM: f32 = 24.0;
const EXCLUSION_ROW: f32 = 26.0;
const REMOVE_BUTTON: f32 = 18.0;
const EXCLUSIONS_FOOT: f32 = 10.0;

impl ConnectView {
    pub(in crate::views::connect_view) fn paint_folder(
        &mut self,
        pen: Pen<'_, '_>,
        column: Column,
        y: &mut f32,
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let Column { x0, width } = column;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let mono = ds.code_font(-0.5);
        // "Up", and where we are (typed: gone there with ↵).
        let field_h = px(FIELD_H);
        let up = Rect::new((x0, *y), (px(FIELD_H), field_h));
        let spec =
            ButtonSpec::new(ButtonKind::Soft).icon("arrow-up").hovered(self.hover == Some(Hit::Up));
        ds::button(&mut Pen { layer, text, icons, ds }, up, spec);
        self.hits.push((up, Hit::Up));
        let r = Rect::new(
            (up.max_x() + px(space::SM), *y),
            (width - up.size.width - px(space::SM), field_h),
        );
        let style = TextInputStyle { font: mono, ..self.style(ds) };
        self.input(Field::Path).paint((layer, text), (r, !self.on_list), ("/", &style));
        self.hits.push((r, Hit::Field(Field::Path)));
        self.completed_field = r;
        *y += field_h + px(BELOW_FOLDER);
        if *self.model().waiting.get() > 0 && self.listing().is_empty() {
            let loading = t("remote.listing");
            ds::loader(
                &mut Pen { layer, text, icons, ds },
                (x0, *y + px(LOADER_MID)),
                &ds::Loader::with_text(&loading),
            );
            *y += px(LOADER_STEP);
            return;
        }
        // The folder's entries, in a card: the shared list's rows, drawn after the step
        // (see `paint_list`).
        let count = self.listing().len();
        if count == 0 {
            self.place_list((x0, *y, width), 0);
            return;
        }
        let inset = px(TREE_INSET);
        let height = self.place_list((x0 + inset, *y + inset, width - 2.0 * inset), count);
        let card = Rect::new((x0, *y), (width, height + 2.0 * inset));
        layer.quad(
            Quad::filled(card, Rgba::TRANSPARENT)
                .rounded(px(radius::LG))
                .bordered(ds.line(), p.card_border),
        );
        *y += card.size.height;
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
        *y += pen.ds.px(space::SM);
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
        let row_h = px(ROOT_CHIP_H);
        draw_text(layer, (&from, (x0, ds::optical_baseline(*y, row_h, small)), p.text_muted));
        let chip_x = x0 + from.width + px(space::MD);
        let path = ds::ellipsize(
            text,
            (self.root(), mono),
            (width - from.width - px(ROOT_TEXT_ROOM)).max(0.0),
        );
        ds::Badge::new(&path)
            .color(p.accent)
            .fill_alpha(CHIP_FILL)
            .font(mono)
            .size(ds::BadgeSize::Custom(FOLDER_CHIP_H))
            .pad(FOLDER_CHIP_PAD)
            .radius(radius::SM)
            .paint(&mut Pen { layer, text, icons, ds }, chip_x, *y + row_h / 2.0);
        *y += row_h + px(ROOT_GAP);
    }

    /// The folder's tree under its hint (a loader while it's listed), one row per entry.
    pub(in crate::views::connect_view) fn paint_tree(
        &mut self,
        pen: Pen<'_, '_>,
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
            (&hint, (x0, ds::optical_baseline(*y, px(LABEL_H), small)), ds.palette.text_muted),
        );
        *y += px(HINT_ROOM);
        if self.tree().is_empty() && *self.model().waiting.get() > 0 {
            let loading = t("remote.listing");
            let loader = ds::Loader::with_text(&loading);
            ds::loader(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                (x0, *y + px(LOADER_MID)),
                &loader,
            );
            *y += px(LOADER_STEP);
        }
        // Its rows: the shared tree, drawn after the step (see `paint_list`).
        let count = self.tree().len();
        *y += self.place_list((x0, *y, column.width), count);
        *y += px(TREE_FOOT);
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
        draw_text(
            layer,
            (&title, (x0, ds::optical_baseline(*y, px(LABEL_H), small)), p.text_muted),
        );
        *y += px(EXCLUSIONS_LABEL_ROOM);
        for (i, path) in excluded.iter().enumerate() {
            let row = Rect::new((x0, *y), (width, px(EXCLUSION_ROW)));
            let shaped = text.shape_line(path, mono);
            draw_text(
                layer,
                (
                    &shaped,
                    (x0 + px(space::SM), ds::optical_baseline(row.min_y(), row.size.height, mono)),
                    p.text,
                ),
            );
            let size = px(REMOVE_BUTTON);
            let close = Rect::new(
                (row.max_x() - size - px(space::XS), row.min_y() + (row.size.height - size) / 2.0),
                (size, size),
            );
            let spec = quiet_icon("x").round().hovered(self.hover == Some(Hit::Unexclude(i)));
            ds::button(&mut Pen { layer, text, icons, ds }, close, spec);
            self.hits.push((close, Hit::Unexclude(i)));
            *y += px(EXCLUSION_ROW);
        }
        *y += px(EXCLUSIONS_FOOT);
    }
}
