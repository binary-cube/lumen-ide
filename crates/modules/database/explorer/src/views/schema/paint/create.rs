//! The create form's parts: a new object's columns, its keys and their arrows, its indexes.

use super::*;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The columns' table (logical pixels): its heads (their line nudged right, the room they
/// take), a column's field, a tick's cell and its column, a remove button's width; a column's
/// details (stored's chooser, its place after the type).
const HEADS_H: f32 = 20.0;
const HEAD_NUDGE: f32 = 2.0;
const HEADS_ROOM: f32 = 26.0;
const COLUMN_FIELD_H: f32 = 30.0;
const TICK_H: f32 = 24.0;
const TICK_W: f32 = 40.0;
const REMOVE_W: f32 = 30.0;
const STORED_W: f32 = 84.0;
const STORED_X: f32 = 28.0;
/// The keys (logical pixels): "add" (its lead, the room it takes), a key's field and the room
/// its arrow takes, between a key alone's three fields.
const ADD_KEY_LEAD: f32 = 6.0;
const ADD_KEY_ROOM: f32 = 36.0;
const KEY_FIELD_H: f32 = 30.0;
const KEY_ARROW_ROOM: f32 = 28.0;
const KEY_GAP: f32 = 32.0;
/// The indexes (logical pixels): the room after them, a column's text start, the room kept for
/// its order and its hit, its order's place, a name's least room; an order's arrow (its icon,
/// its place).
const INDEX_FOOT: f32 = 14.0;
const INDEX_TEXT_X: f32 = 28.0;
const INDEX_ORDER_ROOM: f32 = 160.0;
const INDEX_HIT_ROOM: f32 = 140.0;
const ORDER_X: f32 = 150.0;
const NAME_LEAST: f32 = 40.0;
const ARROW_ICON: f32 = 14.0;
const ARROW_X: f32 = 7.0;

impl SchemaView {
    /// A new table: its name, its columns as rows, the chosen column's details, its keys.
    pub(super) fn paint_create(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, width): (f32, f32),
        y: &mut f32,
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let Some(form) = &self.form else { return };
        let sqlite = form.ctx.dialect.as_ref().is_some_and(|d| d.name() == "sqlite");
        let without_rowid = form.without_rowid;
        let count = form.columns.len();
        let keys = form.keys.len();
        let half = ((width - px(space::LG)) / 2.0).floor();
        self.group(pen, (Text::TableName, (x0, *y, half)), (&t("schema.table_name"), ""));
        if sqlite {
            let mid = *y + px(FIELD_TOP) + px(FIELD_H) / 2.0;
            self.tick_box(
                pen,
                (Tick::WithoutRowid, &t("schema.without_rowid")),
                ((x0 + half + px(space::LG), mid), without_rowid),
            );
        }
        *y += px(GROUP_H);

        // The columns: name, type, default, then NN / PK / AI / UQ, and ×.
        self.title(pen, (x0, *y), (&t("schema.columns"), None));
        *y += px(TITLE_H);
        let grid = ColumnGrid::of((x0, width), ds);
        self.paint_column_heads(pen, &grid, *y);
        *y += px(HEADS_ROOM);
        for i in 0..count {
            if !self.paint_column_row(pen, (i, &grid), (x0, width, *y)) {
                break;
            }
            *y += px(ROW_H);
        }
        *y += px(space::MD);
        self.paint_column_details(pen, (x0, width, count), y);
        self.paint_keys(pen, (x0, width, keys), y);
    }

    /// The columns' heads: their names over the fields, the ticks' letters (each its tip).
    fn paint_column_heads(&mut self, pen: &mut Pen<'_, '_>, grid: &ColumnGrid, y: f32) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let (cols, ticks_x, tick_w) = (grid.cols, grid.ticks_x, grid.tick_w);
        let head = ds.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
        let heads = [
            (cols[0], t("schema.column_name")),
            (cols[1], t("schema.column_type")),
            (cols[2], t("schema.column_default")),
        ];
        for (x, label) in heads {
            let shaped = pen.text.shape_line(&label.to_uppercase(), &head);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (x + px(HEAD_NUDGE), ds::optical_baseline(y, px(HEADS_H), &head)),
                    p.text_muted,
                ),
            );
        }
        let spelled = TICK_TIPS.map(t);
        for (i, label) in ["NN", "PK", "AI", "UQ"].iter().enumerate() {
            let shaped = pen.text.shape_line(label, &head);
            let cx = ticks_x + i as f32 * tick_w + tick_w / 2.0;
            let cell = Rect::new((ticks_x + i as f32 * tick_w, y), (tick_w, px(HEADS_H)));
            self.tips.push((cell, spelled[i].clone()));
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (
                        (cx - shaped.width / 2.0).round(),
                        ds::optical_baseline(y, px(HEADS_H), &head),
                    ),
                    p.text_muted,
                ),
            );
        }
    }

    /// Column `i`'s row: its name, type and default, then (unless blank) its ticks and ×.
    /// `false`: no such column.
    fn paint_column_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (i, grid): (usize, &ColumnGrid),
        (x0, width, y): (f32, f32, f32),
    ) -> bool {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let (cols, ticks_x, tick_w) = (grid.cols, grid.ticks_x, grid.tick_w);
        let (name_w, type_w, default_w) = (grid.name_w, grid.type_w, grid.default_w);
        let field_h = px(COLUMN_FIELD_H);
        let spelled = TICK_TIPS.map(t);
        let row = Rect::new((x0 - px(space::SM), y), (width + px(space::LG), px(ROW_H)));
        let chosen = self.selected == i;
        ds::RowHighlight::new(chosen, false)
            .selected_alpha(COLUMN_CHOSEN)
            .paint(pen.layer, ds, row);
        self.hits.push((row, Hit::SelectColumn(i)));
        let fy = y + (px(ROW_H) - field_h) / 2.0;
        self.input(
            pen,
            (Text::Name(i), Rect::new((cols[0], fy), (name_w, field_h))),
            (&t("schema.new_column"), true),
        );
        self.input(pen, (Text::Type(i), Rect::new((cols[1], fy), (type_w, field_h))), ("", true));
        self.input(
            pen,
            (Text::Default(i), Rect::new((cols[2], fy), (default_w, field_h))),
            ("", true),
        );
        let Some(c) = self.form.as_ref().and_then(|f| f.columns.get(i)) else { return false };
        let blank = c.is_blank();
        let states = [c.not_null, c.primary, c.auto, c.unique];
        let mid = y + px(ROW_H) / 2.0;
        if !blank {
            let ticks = [Tick::NotNull(i), Tick::Primary(i), Tick::Auto(i), Tick::Unique(i)];
            for (j, (tick, on)) in ticks.into_iter().zip(states).enumerate() {
                let cx = ticks_x + j as f32 * tick_w + tick_w / 2.0;
                self.tick_box(pen, (tick, ""), (((cx - px(space::SM)).round(), mid), on));
                let cell = Rect::new(
                    (ticks_x + j as f32 * tick_w, mid - px(space::MD)),
                    (tick_w, px(TICK_H)),
                );
                self.tips.push((cell, spelled[j].clone()));
            }
            let at = (ticks_x + 4.0 * tick_w + px(space::XS), mid);
            let r = ds::square_button(pen.ds, at, ds::button_size::MEDIUM);
            self.icon_button(pen, ("x", r), (Hit::RemoveColumn(i), t("schema.tip_remove_column")));
        }
        true
    }

    /// The chosen column's details: its check, its collation, what it's generated from
    /// (stored or not).
    fn paint_column_details(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, width, count): (f32, f32, usize),
        y: &mut f32,
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let i = self.selected.min(count.saturating_sub(1));
        let name = self
            .form
            .as_ref()
            .and_then(|f| f.columns.get(i))
            .map(|c| c.name.text().trim().to_owned())
            .unwrap_or_default();
        let third = ((width - px(space::LG * 2.0)) / 3.0).floor();
        let label = |key: &str| {
            if name.is_empty() { t(key) } else { format!("{} · {name}", t(key)) }
        };
        self.group(
            pen,
            (Text::Check(i), (x0, *y, third)),
            (&label("schema.column_check"), &t("schema.optional")),
        );
        self.group(
            pen,
            (Text::Collate(i), (x0 + third + px(space::LG), *y, third)),
            (&t("schema.column_collate"), &t("schema.optional")),
        );
        let gx = x0 + 2.0 * (third + px(space::LG));
        let stored = self.form.as_ref().and_then(|f| f.columns.get(i)).is_some_and(|c| c.stored);
        self.label(pen, (gx, *y), &t("schema.column_generated"));
        let stored_w = px(STORED_W);
        let r = Rect::new((gx, *y + px(FIELD_TOP)), (third - stored_w, px(FIELD_H)));
        self.input(pen, (Text::Generated(i), r), (&t("schema.optional"), false));
        let mid = r.min_y() + r.size.height / 2.0;
        self.tick_box(
            pen,
            (Tick::Stored(i), &t("schema.stored")),
            ((r.max_x() + px(space::MD), mid), stored),
        );
        *y += px(GROUP_H);
    }

    /// The foreign keys, each its row, then "Add a key".
    fn paint_keys(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, width, keys): (f32, f32, usize),
        y: &mut f32,
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let detail = (keys == 0).then(|| t("database.none"));
        self.title(pen, (x0, *y), (&t("schema.foreign_keys"), detail.as_deref()));
        *y += px(TITLE_H);
        for k in 0..keys {
            self.paint_key(pen, (k, false), ((x0, width), y));
        }
        let add = t("schema.add_key");
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon("plus")
            .label(&add)
            .tone(Tone::Accent)
            .hovered(self.hover == Some(Hit::AddKey));
        let h = px(button_size::LARGE);
        let r =
            Rect::new((x0 - px(ADD_KEY_LEAD), *y), (ds::button_width((pen.text, ds), &spec, h), h));
        ds::button(&mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds }, r, spec);
        self.hits.push((r, Hit::AddKey));
        *y += px(ADD_KEY_ROOM);
    }

    /// A foreign key's row: its columns → the table and its columns, the actions (× to
    /// take it out of a new table; its own lines, labeled, when it's the form).
    pub(super) fn paint_key(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (k, alone): (usize, bool),
        ((x0, width), y): ((f32, f32), &mut f32),
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let Some(row) = self.form.as_ref().and_then(|f| f.keys.get(k)) else { return };
        let columns = row.columns.join(", ");
        let target = row.target.as_ref().map(ToString::to_string).unwrap_or_default();
        let references = row.references.join(", ");
        let (on_delete, on_update) = (row.on_delete.sql(), row.on_update.sql());
        if alone {
            let texts = (columns.as_str(), target.as_str(), references.as_str());
            self.paint_key_alone(pen, (k, texts, (on_delete, on_update)), ((x0, width), y));
            return;
        }
        // One line: columns → table (columns), on delete, on update, ×.
        let h = px(KEY_FIELD_H);
        let fy = *y + (px(ROW_H) - h) / 2.0;
        let remove_w = px(REMOVE_W);
        let flex = width - remove_w - px(space::XL) - 3.0 * px(space::SM) - px(KEY_ARROW_ROOM);
        let w = [0.22, 0.2, 0.2, 0.19, 0.19].map(|s: f32| (flex * s).floor());
        let mut x = x0;
        self.dropdown(
            pen,
            (Choice::KeyColumns(k), Rect::new((x, fy), (w[0], h))),
            (&columns, &t("schema.key_columns")),
        );
        x += w[0];
        self.arrow(pen, (x, fy), h);
        x += px(KEY_ARROW_ROOM);
        self.dropdown(
            pen,
            (Choice::KeyTarget(k), Rect::new((x, fy), (w[1], h))),
            (&target, &t("schema.key_table")),
        );
        x += w[1] + px(space::SM);
        self.dropdown(
            pen,
            (Choice::KeyReferences(k), Rect::new((x, fy), (w[2], h))),
            (&references, &t("schema.key_references")),
        );
        x += w[2] + px(space::SM);
        let del = format!("{} {on_delete}", t("schema.on_delete_short"));
        self.dropdown(pen, (Choice::OnDelete(k), Rect::new((x, fy), (w[3], h))), (&del, ""));
        x += w[3] + px(space::SM);
        let upd = format!("{} {on_update}", t("schema.on_update_short"));
        self.dropdown(pen, (Choice::OnUpdate(k), Rect::new((x, fy), (w[4], h))), (&upd, ""));
        let at = (x0 + width - px(KEY_ARROW_ROOM), *y + px(ROW_H) / 2.0);
        let r = ds::square_button(pen.ds, at, ds::button_size::MEDIUM);
        self.icon_button(pen, ("x", r), (Hit::RemoveKey(k), t("schema.tip_remove_key")));
        *y += px(ROW_H) + px(space::SM);
    }

    /// An index: its name and uniqueness, its columns (picked in order, each ascending or
    /// descending), a partial index's condition.
    /// A key alone (adding one): its columns, table and references on one line, then what
    /// happens on delete and on update.
    fn paint_key_alone(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (k, (columns, target, references), (on_delete, on_update)): (
            usize,
            (&str, &str, &str),
            (&str, &str),
        ),
        ((x0, width), y): ((f32, f32), &mut f32),
    ) {
        let px = |v: f32| pen.ds.px(v);
        let third = ((width - px(KEY_GAP * 2.0)) / 3.0).floor();
        let h = px(FIELD_H);
        self.label(pen, (x0, *y), &t("schema.key_columns"));
        self.label(pen, (x0 + third + px(KEY_GAP), *y), &t("schema.key_table"));
        self.label(pen, (x0 + 2.0 * (third + px(KEY_GAP)), *y), &t("schema.key_references"));
        let fy = *y + px(FIELD_TOP);
        self.dropdown(
            pen,
            (Choice::KeyColumns(k), Rect::new((x0, fy), (third, h))),
            (columns, &t("schema.choose")),
        );
        self.arrow(pen, (x0 + third, fy), h);
        self.dropdown(
            pen,
            (Choice::KeyTarget(k), Rect::new((x0 + third + px(KEY_GAP), fy), (third, h))),
            (target, &t("schema.choose")),
        );
        self.dropdown(
            pen,
            (
                Choice::KeyReferences(k),
                Rect::new((x0 + 2.0 * (third + px(KEY_GAP)), fy), (third, h)),
            ),
            (references, &t("schema.choose")),
        );
        *y += px(GROUP_H);
        let half = ((width - px(space::LG)) / 2.0).floor();
        self.label(pen, (x0, *y), &t("schema.on_delete"));
        self.label(pen, (x0 + half + px(space::LG), *y), &t("schema.on_update"));
        let fy = *y + px(FIELD_TOP);
        self.dropdown(pen, (Choice::OnDelete(k), Rect::new((x0, fy), (half, h))), (on_delete, ""));
        self.dropdown(
            pen,
            (Choice::OnUpdate(k), Rect::new((x0 + half + px(space::LG), fy), (half, h))),
            (on_update, ""),
        );
        *y += px(GROUP_H);
    }

    pub(super) fn paint_index(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, width): (f32, f32),
        y: &mut f32,
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let Some(form) = &self.form else { return };
        let unique = form.unique;
        let all = form.own_columns();
        let chosen = form.index_columns.clone();
        let half = ((width - px(space::LG)) / 2.0).floor();
        self.group(pen, (Text::IndexName, (x0, *y, half)), (&t("schema.index_name"), ""));
        let mid = *y + px(FIELD_TOP) + px(FIELD_H) / 2.0;
        self.tick_box(
            pen,
            (Tick::IndexUnique, &t("schema.unique")),
            ((x0 + half + px(space::LG), mid), unique),
        );
        *y += px(GROUP_H);
        self.title(
            pen,
            (x0, *y),
            (&t("schema.index_columns"), Some(&t("schema.index_columns_hint"))),
        );
        *y += px(TITLE_H);
        let font = ds.ui_font(type_scale::FIELD);
        // The columns in two lists side by side (down the first, then the second).
        let per_list = all.len().div_ceil(2).max(1);
        let cell_w = half;
        for (i, name) in all.iter().enumerate() {
            let cx = x0 + if i < per_list { 0.0 } else { half + px(space::LG) };
            let cy = *y + (i % per_list) as f32 * px(LIST_H);
            self.paint_index_column(pen, (name, &chosen, (cx, cy)), (cell_w, &font));
        }
        *y += per_list as f32 * px(LIST_H);
        *y += px(INDEX_FOOT);
        self.group(
            pen,
            (Text::Where, (x0, *y, width)),
            (&t("schema.index_where"), &t("schema.index_where_hint")),
        );
        *y += px(GROUP_H);
    }

    /// A column among the index's choices at (`cx`, `cy`): its checkbox, its name, and (in
    /// the index) its place and its order (a click flips it).
    fn paint_index_column(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (name, chosen, (cx, cy)): (&String, &[(String, bool)], (f32, f32)),
        (cell_w, font): (f32, &Font),
    ) {
        let ds = pen.ds;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let r = Rect::new((cx - px(space::SM), cy), (cell_w + px(space::SM), px(LIST_H)));
        let place = chosen.iter().position(|(c, _)| c == name);
        let hit = Hit::IndexColumn(name.clone());
        let hovered = self.hover.as_ref() == Some(&hit);
        ds::RowHighlight::new(false, hovered)
            .hover(ds::HoverFill::Faint(INDEX_HOVER))
            .radius(radius::SM)
            .paint(pen.layer, ds, r);
        let mid = r.min_y() + r.size.height / 2.0;
        let state = if place.is_some() { Check::On } else { Check::Off };
        ds::Checkbox::new(state)
            .hovered(hovered)
            .paint(&mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds }, (cx, mid));
        let order_right = cx + cell_w;
        let room = cell_w - px(INDEX_TEXT_X) - px(INDEX_ORDER_ROOM);
        let shown = ds::ellipsize(pen.text, (name, font), room.max(px(NAME_LEAST)));
        let shaped = pen.text.shape_line(&shown, font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (cx + px(INDEX_TEXT_X), ds::optical_baseline(r.min_y(), r.size.height, font)),
                p.text,
            ),
        );
        self.hits.push((
            Rect::new((r.min_x(), r.min_y()), (cell_w - px(INDEX_HIT_ROOM), r.size.height)),
            hit,
        ));
        if let Some(at) = place {
            // Its place in the index, and its order (a click flips it).
            let number = format!("{}", at + 1);
            ds::Badge::new(&number)
                .color(p.accent)
                .fill_alpha(PLACE_FILL)
                .pad(PLACE_PAD)
                .min_width(ds::BadgeSize::Regular.height())
                .centered()
                .paint(
                    &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                    order_right - px(ORDER_X),
                    mid,
                );
            let desc = chosen[at].1;
            let labels = ["ASC", "DESC"];
            let hovered = matches!(&self.hover, Some(Hit::IndexOrder(c)) if c == name)
                .then_some(usize::from(!desc));
            let rects = ds::segmented(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                ds::SegmentedSpec {
                    right: order_right,
                    mid,
                    labels: &labels,
                    selected: usize::from(desc),
                    hovered,
                },
            );
            for (j, r) in rects.into_iter().enumerate() {
                if j != usize::from(desc) {
                    self.hits.push((r, Hit::IndexOrder(name.clone())));
                }
            }
        }
    }

    /// `→` between a key's columns and what they point to.
    pub(super) fn arrow(&self, pen: &mut Pen<'_, '_>, (x, top): (f32, f32), h: f32) {
        let ds = pen.ds;
        if let Some(id) = pen.icons.id("arrow-right") {
            let s = ds.px(ARROW_ICON);
            let at =
                Rect::new(((x + ds.px(ARROW_X)).round(), (top + (h - s) / 2.0).round()), (s, s));
            ui_kit::draw_icon((pen.layer, pen.icons), (id, at, ds.palette.text_muted));
        }
    }

    /// One column's definition (added or changed).
    pub(super) fn paint_column(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, width): (f32, f32),
        y: &mut f32,
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let half = ((width - px(space::LG)) / 2.0).floor();
        let x1 = x0 + half + px(space::LG);
        let more = self.form.as_ref().is_some_and(|f| f.texts().len() > 1);
        self.group(pen, (Text::Name(0), (x0, *y, half)), (&t("schema.column_name"), ""));
        if !more {
            *y += px(GROUP_H);
            return;
        }
        self.group(
            pen,
            (Text::Type(0), (x1, *y, half)),
            (&t("schema.column_type"), &t("schema.type_any")),
        );
        *y += px(GROUP_H);
        self.group(
            pen,
            (Text::Default(0), (x0, *y, half)),
            (&t("schema.column_default"), &t("schema.default_hint")),
        );
        self.group(
            pen,
            (Text::Collate(0), (x1, *y, half)),
            (&t("schema.column_collate"), &t("schema.optional")),
        );
        *y += px(GROUP_H);
        self.group(
            pen,
            (Text::Generated(0), (x0, *y, half)),
            (&t("schema.column_generated"), &t("schema.optional")),
        );
        let (not_null, stored) = self
            .form
            .as_ref()
            .and_then(|f| f.columns.first())
            .map_or((false, false), |c| (c.not_null, c.stored));
        let mid = *y + px(FIELD_TOP) + px(FIELD_H) / 2.0;
        let right =
            self.tick_box(pen, (Tick::NotNull(0), &t("schema.not_null")), ((x1, mid), not_null));
        self.tick_box(
            pen,
            (Tick::Stored(0), &t("schema.stored")),
            ((right + px(STORED_X), mid), stored),
        );
        *y += px(GROUP_H);
    }
}

/// Where the columns' parts go across the form: the fields' starts and widths, the ticks'.
struct ColumnGrid {
    cols: [f32; 3],
    name_w: f32,
    type_w: f32,
    default_w: f32,
    ticks_x: f32,
    tick_w: f32,
}

impl ColumnGrid {
    fn of((x0, width): (f32, f32), ds: &ds::Ctx<'_>) -> Self {
        let px = |v: f32| ds.px(v);
        let tick_w = px(TICK_W);
        let remove_w = px(REMOVE_W);
        let fixed = 4.0 * tick_w + remove_w + px(space::XL);
        let flex = width - fixed;
        let (name_w, type_w, default_w) =
            ((flex * 0.36).floor(), (flex * 0.30).floor(), (flex * 0.34).floor() - px(space::LG));
        let cols = [x0, x0 + name_w + px(space::SM), x0 + name_w + type_w + px(space::LG)];
        let ticks_x = cols[2] + default_w + px(space::LG);
        Self { cols, name_w, type_w, default_w, ticks_x, tick_w }
    }
}
