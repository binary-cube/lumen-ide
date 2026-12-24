//! The source's other tabs: options, SSL, schemas, the checks, the advanced fields.

use super::*;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The other pages (logical pixels): a flag's group; SSH's title room and its switch's; a
/// schema's check line and its indent; an advanced pair (the room besides its key and value,
/// between them, its remove button from the end).
const FLAG_GROUP_H: f32 = 52.0;
const SSL_TITLE_ROOM: f32 = 32.0;
const SSL_SWITCH_ROOM: f32 = 28.0;
const CHECK_LINE_H: f32 = 32.0;
const CHECK_INDENT: f32 = 26.0;
const PAIR_ROOM: f32 = 48.0;
const PAIR_GAP: f32 = 10.0;
const REMOVE_X: f32 = 30.0;

impl SourcesView {
    pub(super) fn paint_options(&mut self, pen: &mut Pen<'_, '_>, (x, w): (f32, f32), y: &mut f32) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let Some(editor) = &self.editor else { return };
        let Some(entry) = editor.current() else { return };
        let file_based = editor.driver(&entry.source.driver).is_some_and(|d| d.file_based);
        let read_only = entry.source.read_only;
        let mid = *y + px(CHECK_MID);
        let state = if read_only { Check::On } else { Check::Off };
        let check = ds::checkbox(
            &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
            (x, mid),
            (state, true),
        );
        let font = ds.ui_font(type_scale::FIELD);
        let shaped = pen.text.shape_line(&t("datasources.read_only"), &font);
        let lx = check.max_x() + px(space::SM);
        draw_text(
            pen.layer,
            (
                &shaped,
                (lx, ds::optical_baseline(mid - px(TEXT_H / 2.0), px(TEXT_H), &font)),
                ds.palette.text,
            ),
        );
        self.hits.push((
            Rect::new(
                (x - px(space::XS), mid - px(space::MD)),
                (lx + shaped.width - x + px(space::SM), px(CHECK_HIT_H)),
            ),
            Hit::ReadOnly,
        ));
        *y += px(CHECK_STEP);
        *y += self.note(pen, ((lx, *y), w - (lx - x)), &t("datasources.read_only_note"))
            + px(space::LG);
        // Production: its own mark, or its folder's (shown on, the box disabled).
        let inherited =
            editor.selected.and_then(|i| editor.inherited_production(i)).map(|f| f.name.clone());
        let on = entry.source.production || inherited.is_some();
        let lx = self.check_row(
            pen,
            (x, *y),
            (&t("datasources.production"), (on, inherited.is_none()), Hit::Production),
        );
        *y += px(CHECK_STEP);
        let note = match inherited {
            Some(folder) => tr!("datasources.production_inherited", folder = folder.as_str()),
            None => t("datasources.production_note"),
        };
        *y += self.note(pen, ((lx, *y), w - (lx - x)), &note) + px(space::LG);
        let Some(editor) = &self.editor else { return };
        let fields = editor.fields_in(FieldTab::Options);
        for field in fields {
            let h = if field.kind == FieldKind::Flag { px(FLAG_GROUP_H) } else { px(GROUP_H) };
            self.spec_field(pen, &field, ((x, *y), w));
            *y += h;
        }
        if !file_based {
            self.label(pen, ((x, *y), w), (&t("datasources.field_startup"), None));
            self.input(
                pen,
                (Field::Startup, Rect::new((x, *y + px(FIELD_TOP)), (w, px(FIELD_H)))),
                &t("datasources.startup_hint"),
            );
            *y += px(GROUP_H);
        }
        *y += self.note(pen, ((x, *y), w), &t("datasources.idle_note")) + px(space::SM);
    }

    pub(super) fn paint_ssl(&mut self, pen: &mut Pen<'_, '_>, (x, w): (f32, f32), y: &mut f32) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let Some(editor) = &self.editor else { return };
        let Some(entry) = editor.current() else { return };
        if editor.driver(&entry.source.driver).is_some_and(|d| d.file_based) {
            *y += self.note(pen, ((x, *y), w), &t("datasources.ssl_file_note"));
            return;
        }
        self.title(pen, (x, *y), &t("datasources.ssl_title"));
        *y += px(SSL_TITLE_ROOM);
        let fields = editor.fields_in(FieldTab::Ssl);
        if fields.is_empty() {
            *y += self.note(pen, ((x, *y), w), &t("datasources.ssl_none")) + px(space::MD);
        }
        let mut i = 0;
        while i < fields.len() {
            // A client's certificate and its key side by side.
            let file = |f: &FieldSpec| matches!(f.kind, FieldKind::File { .. });
            if i > 0
                && file(&fields[i])
                && file(&fields[i - 1])
                && fields.get(i + 1).is_some_and(file)
            {
                let half = ((w - px(space::MD)) / 2.0).floor();
                self.spec_field(pen, &fields[i], ((x, *y), half));
                self.spec_field(
                    pen,
                    &fields[i + 1],
                    ((x + half + px(space::MD), *y), w - half - px(space::MD)),
                );
                i += 2;
            } else {
                self.spec_field(pen, &fields[i], ((x, *y), w));
                i += 1;
            }
            *y += px(GROUP_H);
        }
        *y += px(space::SM);
        self.title(pen, (x, *y), &t("datasources.ssh_title"));
        *y += px(SSL_SWITCH_ROOM);
        *y += self.note(pen, ((x, *y), w), &t("datasources.ssh_note")) + px(space::MD);
        let port_w = px(PORT_W);
        self.label(pen, ((x, *y), w), (&t("datasources.field_ssh_host"), None));
        self.label(pen, ((x + w - port_w, *y), port_w), (&t("datasources.field_port"), None));
        self.disabled(
            pen,
            Rect::new((x, *y + px(FIELD_TOP)), (w - port_w - px(space::MD), px(FIELD_H))),
            "",
        );
        self.disabled(
            pen,
            Rect::new((x + w - port_w, *y + px(FIELD_TOP)), (port_w, px(FIELD_H))),
            "22",
        );
        *y += px(GROUP_H);
        let half = ((w - px(space::MD)) / 2.0).floor();
        self.label(pen, ((x, *y), half), (&t("datasources.field_user"), None));
        self.label(
            pen,
            ((x + half + px(space::MD), *y), half),
            (&t("datasources.field_ssh_key"), None),
        );
        self.disabled(pen, Rect::new((x, *y + px(FIELD_TOP)), (half, px(FIELD_H))), "");
        self.disabled(
            pen,
            Rect::new((x + half + px(space::MD), *y + px(FIELD_TOP)), (half, px(FIELD_H))),
            "~/.ssh/id_ed25519",
        );
        *y += px(GROUP_H);
    }

    pub(super) fn paint_schemas(&mut self, pen: &mut Pen<'_, '_>, (x, w): (f32, f32), y: &mut f32) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let Some(editor) = &self.editor else { return };
        let Some(entry) = editor.current() else { return };
        let driver = editor.driver(&entry.source.driver);
        let has = driver.is_some_and(|d| d.schemas);
        let has_databases = driver.is_some_and(|d| d.databases);
        if !has {
            *y += self.note(pen, ((x, *y), w), &t("datasources.schemas_none"));
            return;
        }
        // A server's databases first (those the tree shows), then the schemas shown in each.
        if has_databases {
            let all = editor.databases();
            let every = entry.source.databases.is_empty();
            *y += self.note(pen, ((x, *y), w), &t("datasources.databases_note")) + px(space::MD);
            if all.is_empty() {
                *y +=
                    self.note(pen, ((x, *y), w), &t("datasources.databases_test")) + px(space::LG);
            } else {
                let rows: Vec<(String, bool, Hit)> =
                    std::iter::once((t("datasources.databases_all"), every, Hit::AllDatabases))
                        .chain(all.iter().map(|d| {
                            (d.clone(), editor.shows_database(d), Hit::Database(d.clone()))
                        }))
                        .collect();
                self.paint_checks(pen, ((x, w), y), rows);
                *y += px(space::LG);
            }
        }
        let Some(editor) = &self.editor else { return };
        let Some(entry) = editor.current() else { return };
        let all = editor.schemas();
        let every = entry.source.schemas.is_empty();
        *y += self.note(pen, ((x, *y), w), &t("datasources.schemas_note")) + px(space::MD);
        if all.is_empty() {
            *y += self.note(pen, ((x, *y), w), &t("datasources.schemas_test"));
            return;
        }
        let rows: Vec<(String, bool, Hit)> =
            std::iter::once((t("datasources.schemas_all"), every, Hit::AllSchemas))
                .chain(
                    all.iter().map(|s| (s.clone(), editor.shows_schema(s), Hit::Schema(s.clone()))),
                )
                .collect();
        self.paint_checks(pen, ((x, w), y), rows);
    }

    /// A list of checkboxes, the first ("all") flush, the others under it.
    fn paint_checks(
        &mut self,
        pen: &mut Pen<'_, '_>,
        ((x, w), y): ((f32, f32), &mut f32),
        rows: Vec<(String, bool, Hit)>,
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let font = ds.ui_font(type_scale::FIELD);
        for (i, (label, on, hit)) in rows.into_iter().enumerate() {
            let h = px(CHECK_LINE_H);
            let row = Rect::new((x - px(space::XS), *y), (w + px(space::SM), h));
            let hovered = self.hover.as_ref() == Some(&hit);
            list_row(false, hovered).paint(pen.layer, ds, row);
            let mid = *y + h / 2.0;
            let indent = if i == 0 { 0.0 } else { px(CHECK_INDENT) };
            let state = if on { Check::On } else { Check::Off };
            let check = ds::Checkbox::new(state).hovered(hovered).paint(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                (x + indent, mid),
            );
            let shaped = pen.text.shape_line(&label, &font);
            draw_text(
                pen.layer,
                (
                    &shaped,
                    (
                        check.max_x() + px(space::SM),
                        ds::optical_baseline(mid - px(TEXT_H / 2.0), px(TEXT_H), &font),
                    ),
                    ds.palette.text,
                ),
            );
            self.hits.push((row, hit));
            *y += h;
        }
    }

    pub(super) fn paint_advanced(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (x, w): (f32, f32),
        y: &mut f32,
    ) {
        let ds = pen.ds;
        let px = |v: f32| ds.px(v);
        let Some(editor) = &self.editor else { return };
        *y += self.note(pen, ((x, *y), w), &t("datasources.advanced_note")) + px(space::MD);
        let n = editor.options.len();
        let key_w = ((w - px(PAIR_ROOM)) * 0.4).floor();
        let value_w = w - key_w - px(PAIR_ROOM);
        if n > 0 {
            self.label(pen, ((x, *y), key_w), (&t("datasources.option_name"), None));
            self.label(
                pen,
                ((x + key_w + px(PAIR_GAP), *y), value_w),
                (&t("datasources.option_value"), None),
            );
            *y += px(FIELD_TOP);
        }
        for i in 0..n {
            let secret = self
                .editor
                .as_ref()
                .and_then(|e| e.options.get(i))
                .is_some_and(|(k, _)| database::source::is_secret_option(k.text().trim()));
            self.input(
                pen,
                (Field::OptionKey(i), Rect::new((x, *y), (key_w, px(FIELD_H)))),
                "sslmode",
            );
            self.input(
                pen,
                (
                    Field::OptionValue(i),
                    Rect::new((x + key_w + px(PAIR_GAP), *y), (value_w, px(FIELD_H))),
                ),
                "",
            );
            let remove = ds::square_button(
                ds,
                (x + w - px(REMOVE_X), *y + px(FIELD_H) / 2.0),
                button_size::LARGE,
            );
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon("minus")
                .hovered(self.hover == Some(Hit::RemoveOption(i)));
            ds::button(
                &mut Pen { layer: pen.layer, text: pen.text, icons: pen.icons, ds },
                remove,
                spec,
            );
            self.hits.push((remove, Hit::RemoveOption(i)));
            self.tips.push((remove, t("datasources.option_remove")));
            *y += px(FIELD_H) + px(space::SM);
            if secret {
                let font = ds.ui_font(type_scale::SECONDARY);
                let shaped = pen.text.shape_line(&t("datasources.option_secret"), &font);
                draw_text(
                    pen.layer,
                    (
                        &shaped,
                        (x, ds::optical_baseline(*y - px(space::XS), px(LABEL_H), &font)),
                        ds.palette.danger,
                    ),
                );
                *y += px(LABEL_H);
            }
        }
        let label = t("datasources.option_add");
        let bw = ds::primary_width(pen.text, ds, &[&label]);
        self.secondary(
            pen,
            (Rect::new((x, *y + px(space::XS)), (bw, px(ds::BUTTON_H))), &label),
            (Hit::AddOption, true),
        );
        *y += px(ds::BUTTON_H) + px(space::MD);
    }
}
