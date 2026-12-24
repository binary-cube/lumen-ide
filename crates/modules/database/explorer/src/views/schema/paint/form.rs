//! A form drawn: its fields, labels, groups, ticks, dropdowns, buttons and titles.

use super::*;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The form (logical pixels): a tick's line (below its row's top, its height, the room it
/// takes), a tick's label's line, a title's line and the room before its detail.
const TICK_TOP: f32 = 6.0;
const TICK_LINE_H: f32 = 24.0;
const TICK_ROOM: f32 = 44.0;
const TICK_TEXT_H: f32 = 20.0;
const TITLE_LINE_H: f32 = 22.0;
const TITLE_DETAIL_GAP: f32 = 10.0;

impl SchemaView {
    pub(super) fn paint_form(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x0, width): (f32, f32),
        y: &mut f32,
    ) {
        let Some(kind) = self.form.as_ref().map(|f| f.kind.clone()) else { return };
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let half = ((width - px(space::LG)) / 2.0).floor();
        match &kind {
            Kind::CreateTable => self.paint_create(pen, (x0, width), y),
            Kind::RenameTable => {
                self.group(pen, (Text::TableName, (x0, *y, half)), (&t("schema.table_name"), ""));
                *y += px(GROUP_H);
            }
            Kind::CreateDatabase => {
                self.group(
                    pen,
                    (Text::TableName, (x0, *y, half)),
                    (&t("schema.database_name"), ""),
                );
                *y += px(GROUP_H);
            }
            Kind::CreateSchema => {
                self.group(pen, (Text::TableName, (x0, *y, half)), (&t("schema.schema_name"), ""));
                *y += px(GROUP_H);
            }
            Kind::AddColumn | Kind::AlterColumn(_) => self.paint_column(pen, (x0, width), y),
            Kind::MoveColumn(_) => {
                self.label(pen, (x0, *y), &t("schema.position"));
                let r = Rect::new((x0, *y + px(FIELD_TOP)), (half, px(FIELD_H)));
                let value = self
                    .options(Choice::Position)
                    .into_iter()
                    .find(|(_, on)| *on)
                    .map(|(l, _)| l)
                    .unwrap_or_default();
                self.dropdown(pen, (Choice::Position, r), (&value, ""));
                *y += px(GROUP_H);
            }
            Kind::CreateIndex => self.paint_index(pen, (x0, width), y),
            Kind::AddForeignKey => {
                let name_w = half;
                self.group(
                    pen,
                    (Text::KeyName(0), (x0, *y, name_w)),
                    (&t("schema.key_name"), &t("schema.optional")),
                );
                *y += px(GROUP_H);
                self.paint_key(pen, (0, true), ((x0, width), y));
            }
            k => {
                // Something dropped: said in a sentence (what it loses is listed below).
                let what = self.drop_text(k);
                let font = ds.ui_font(type_scale::BODY);
                let shown = ds::ellipsize(pen.text, (&what, &font), width);
                let shaped = pen.text.shape_line(&shown, &font);
                draw_text(
                    pen.layer,
                    (
                        &shaped,
                        (x0, ds::optical_baseline(*y + px(TICK_TOP), px(TICK_LINE_H), &font)),
                        ds.palette.text,
                    ),
                );
                *y += px(TICK_ROOM);
            }
        }
    }

    /// What dropping says it does, in a sentence (what it loses is listed below).
    fn drop_text(&self, k: &Kind) -> String {
        match k {
            Kind::DropTable => tr!(
                "schema.drop_table_text",
                table = self
                    .form
                    .as_ref()
                    .and_then(|f| f.table())
                    .map(|t| t.to_string())
                    .unwrap_or_default()
            ),
            Kind::DropColumn(c) => tr!("schema.drop_column_text", column = c.as_str()),
            Kind::DropIndex(n) => tr!("schema.drop_index_text", name = n.as_str()),
            Kind::DropForeignKey(key) => tr!(
                "schema.drop_key_text",
                columns = key.columns.join(", "),
                table = key.table.to_string(),
                references = key.references.join(", ")
            ),
            _ => String::new(),
        }
    }

    /// A field's label over it.
    pub(super) fn label(&self, pen: &mut Pen<'_, '_>, (x, y): (f32, f32), label: &str) {
        let font = pen.ds.ui_font(type_scale::SECONDARY);
        let shaped = pen.text.shape_line(label, &font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (x, ds::optical_baseline(y, pen.ds.px(LABEL_H), &font)),
                pen.ds.palette.text_muted,
            ),
        );
    }

    /// A text field in `r` (its hit; the anchor of its suggestions).
    pub(super) fn input(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (which, r): (Text, Rect),
        (placeholder, small): (&str, bool),
    ) {
        let style = self.style(pen.ds, small);
        let focused = self.focus == Some(which);
        if let Some(input) = self.form.as_ref().and_then(|f| f.input(which)) {
            input.paint((pen.layer, pen.text), (r, focused), (placeholder, &style));
        }
        self.hits.push((r, Hit::Field(which)));
        self.anchors.insert(Popup::Suggest(which), r);
    }

    /// A labeled field at (`x`, `y`), `w` wide.
    pub(super) fn group(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (which, (x, y, w)): (Text, (f32, f32, f32)),
        (label, placeholder): (&str, &str),
    ) {
        self.label(pen, (x, y), label);
        let r = Rect::new((x, y + pen.ds.px(FIELD_TOP)), (w, pen.ds.px(FIELD_H)));
        self.input(pen, (which, r), (placeholder, false));
    }

    /// A box with its label; its hit takes both.
    pub(super) fn tick_box(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (tick, label): (Tick, &str),
        ((x, mid), on): ((f32, f32), bool),
    ) -> f32 {
        let ds = pen.ds;
        let state = if on { Check::On } else { Check::Off };
        let r = ds::checkbox(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            (x, mid),
            (state, true),
        );
        let mut right = r.max_x();
        if !label.is_empty() {
            let font = ds.ui_font(type_scale::FIELD);
            let shaped = pen.text.shape_line(label, &font);
            let lx = r.max_x() + ds.px(space::SM);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (
                        lx,
                        ds::optical_baseline(
                            mid - ds.px(TICK_TEXT_H / 2.0),
                            ds.px(TICK_TEXT_H),
                            &font,
                        ),
                    ),
                    ds.palette.text,
                ),
            );
            right = lx + shaped.width;
        }
        let hit = Rect::new(
            (x - ds.px(space::XS), mid - ds.px(space::MD)),
            (right - x + ds.px(space::SM), ds.px(TICK_LINE_H)),
        );
        self.hits.push((hit, Hit::Tick(tick)));
        right
    }

    /// A list to choose from, shown as a field with its chosen value(s) and a chevron.
    pub(super) fn dropdown(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (choice, r): (Choice, Rect),
        (value, placeholder): (&str, &str),
    ) {
        let spec = ds::DropdownSpec {
            value,
            open: self.popup == Some(Popup::Choice(choice)),
            hovered: self.hover == Some(Hit::Choice(choice)),
            enabled: true,
            note: None,
            placeholder: Some(placeholder),
        };
        ds::dropdown(&mut pen.lend(), r, spec);
        self.hits.push((r, Hit::Choice(choice)));
        self.anchors.insert(Popup::Choice(choice), r);
    }

    /// An icon's button (take a row out, add one): the shared one, its hit and its tooltip
    /// kept.
    pub(super) fn icon_button(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (icon, r): (&str, Rect),
        (hit, tip): (Hit, String),
    ) {
        let spec = ButtonSpec::new(ButtonKind::Ghost)
            .icon(icon)
            .hovered(self.hover.as_ref() == Some(&hit));
        ds::button(&mut pen.lend(), r, spec);
        self.hits.push((r, hit));
        self.tips.push((r, tip));
    }

    /// A section's title, with what it says after it (muted).
    pub(super) fn title(
        &self,
        pen: &mut Pen<'_, '_>,
        (x, y): (f32, f32),
        (title, detail): (&str, Option<&str>),
    ) {
        let ds = pen.ds;
        let font = ds.ui_font(type_scale::BODY).with_weight(Font::SEMIBOLD);
        let shaped = pen.text.shape_line(title, &font);
        let base = ds::optical_baseline(y, ds.px(TITLE_LINE_H), &font);
        draw_text(pen.layer, (&shaped, (x, base), ds.palette.text));
        if let Some(detail) = detail {
            let small = ds.ui_font(type_scale::SECONDARY);
            let d = pen.text.shape_line(detail, &small);
            draw_text(
                pen.layer,
                (&d, (x + shaped.width + ds.px(TITLE_DETAIL_GAP), base), ds.palette.text_muted),
            );
        }
    }
}
