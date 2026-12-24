//! What each tab of the request editor holds, drawn: its parameters, headers, body, authentication, scripts, settings and documentation.

use super::*;
use ui_components::ds::ScenePen;
use ui_components::ds::radius;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The tabs' forms (logical pixels): a field's height and the row it takes, a kind's chooser,
/// a label's column beside its field, below the chooser, a caption's baseline below its top.
const FIELD_H: f32 = 32.0;
const FIELD_ROW_H: f32 = 42.0;
const KIND_W: f32 = 220.0;
const LABEL_W: f32 = 160.0;
const BELOW_KIND: f32 = 10.0;
const CAPTION_BASE: f32 = 14.0;
/// The URL's preview (logical pixels): its height, its caption's and its URL's baselines, its
/// copy button (from the right, below the top, its side); its ground (of the text's color).
const PREVIEW_H: f32 = 58.0;
const PREVIEW_CAPTION_BASE: f32 = 18.0;
const PREVIEW_URL_BASE: f32 = 42.0;
const COPY_RIGHT: f32 = 40.0;
const COPY_TOP: f32 = 14.0;
const COPY_SIDE: f32 = 30.0;
const PREVIEW_FILL: f32 = 0.04;
/// The headers (logical pixels): above their rows, a cell's text inset; the app's own, dimmed
/// (of the muted color).
const ROWS_GAP: f32 = 6.0;
const CELL_PAD: f32 = 10.0;
const AUTOMATIC_INK: f32 = 0.7;
/// The scripts (logical pixels): the room their two captions take, the first's top, the
/// second caption's baseline and the second's top, below the first.
const SCRIPTS_CAPTIONS: f32 = 48.0;
const SCRIPT_TOP: f32 = 22.0;
const SECOND_CAPTION_BASE: f32 = 20.0;
const SECOND_SCRIPT_TOP: f32 = 28.0;
/// The settings (logical pixels): a checkbox's label after it and its row, a setting's label
/// column and its field, a note below its row.
const CHECK_GAP: f32 = 10.0;
const CHECK_ROW_H: f32 = 38.0;
const SETTING_LABEL_W: f32 = 220.0;
const SETTING_FIELD_W: f32 = 160.0;
const NOTE_DOWN: f32 = 6.0;
/// The docs (logical pixels): the mode's switch above them, the preview's top; GraphQL's two
/// halves, the room between them.
const DOCS_MODE_H: f32 = 40.0;
const DOCS_TOP: f32 = 18.0;
const HALVES_GAP: f32 = 6.0;

impl RequestEditor {
    /// The Params tab's content.
    pub(super) fn paint_params(&mut self, pen: TabPen<'_, '_>) {
        let TabPen { scene, text, icons, ds, hits, tips, b, content, focus, code, .. } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Some(form) = self.form.as_mut() else { return };
        let layer = scene.top_layer();
        // The URL as it goes, and copying it.
        let hovered = self.hover == Some(Hit::CopyUrl);
        let (preview, copy_r) = paint_url_preview(
            &mut ui_components::ds::Pen { layer: &mut *layer, text: &mut *text, icons, ds },
            (content, form.url.text(), &code),
            hovered,
        );
        hits.push((copy_r, Hit::CopyUrl));
        let small = ds.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
        let caption_y = preview.max_y() + px(space::MD);
        let caption = text.shape_line(&t("http.query_params"), &small);
        draw_text(layer, (&caption, (content.min_x(), caption_y + px(CAPTION_BASE)), p.text_muted));
        let actions_y = caption_y + px(space::XL);
        // Add and Delete All while the rows show, Bulk Edit (or back) at the end.
        let mut actions: Vec<Action> = match self.bulk {
            None => table_actions(Table::Params).into(),
            Some(_) => Vec::new(),
        };
        let bulk_label = t(if self.bulk.is_some() { "http.table_edit" } else { "http.bulk_edit" });
        actions.push(Action { label: bulk_label, icon: "file-text", hit: Hit::Bulk, end: true });
        let row = Rect::new((content.min_x(), actions_y), (content.size.width, 0.0));
        actions_row(
            ((layer, text, icons), ds),
            ((row, self.hover), &actions),
            (&mut *hits, &mut *tips),
        );
        let table_top = actions_y + px(ds::TOOLBAR_BUTTON_H) + px(space::SM);
        let area = Rect::new(
            (content.min_x(), table_top),
            (content.size.width, (content.max_y() - table_top).max(0.0)),
        );
        if let Some(bulk) = self.bulk.as_mut() {
            let spec = MultilineSpec {
                placeholder: "name=value",
                focused: focus == Some(Focus::Area(Area::Bulk)),
                subject_limit: None,
                marks: &[],
            };
            bulk.paint(&mut ScenePen { scene, text, icons, ds }, area, spec);
            scene.push_layer(Some(b));
        } else {
            paint_rows(
                ((layer, text, icons), ds),
                (area, Table::Params, &mut form.params),
                ((focus, self.hover), &mut *hits),
            );
        }
    }

    /// The Headers tab's content.
    pub(super) fn paint_headers(&mut self, pen: TabPen<'_, '_>) {
        let TabPen { text, icons, ds, hits, tips, content, focus, font, scene, .. } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Some(form) = self.form.as_mut() else { return };
        let layer = scene.top_layer();
        let actions = actions_row(
            ((layer, text, icons), ds),
            ((content, self.hover), &table_actions(Table::Headers)),
            (&mut *hits, &mut *tips),
        );
        let mut y = actions.max_y() + px(ROWS_GAP);
        // The app's own, dimmed.
        for (name, value) in form.automatic_headers() {
            let n = text.shape_line(&name, &font);
            let v = text.shape_line(&value, &font);
            let base = ds::optical_baseline(y, px(ROW), &font);
            draw_text(
                layer,
                (
                    &n,
                    (content.min_x() + px(CELL_PAD), base),
                    p.text_muted.with_alpha(AUTOMATIC_INK),
                ),
            );
            draw_text(
                layer,
                (
                    &v,
                    (content.min_x() + content.size.width * 0.4 + px(CELL_PAD), base),
                    p.text_muted.with_alpha(AUTOMATIC_INK),
                ),
            );
            y += px(ROW);
        }
        let area =
            Rect::new((content.min_x(), y), (content.size.width, (content.max_y() - y).max(0.0)));
        paint_rows(
            ((layer, text, icons), ds),
            (area, Table::Headers, &mut form.headers),
            ((focus, self.hover), &mut *hits),
        );
    }

    /// The Body tab's content.
    pub(super) fn paint_body(&mut self, pen: TabPen<'_, '_>) {
        let TabPen { scene, text, icons, ds, hits, anchor, b, content, focus, code, .. } = pen;
        let px = |v: f32| ds.px(v);
        let Some(form) = self.form.as_mut() else { return };
        let layer = scene.top_layer();
        let kind_r = Rect::new((content.min_x(), content.min_y()), (px(KIND_W), px(FIELD_H)));
        ds::dropdown(
            &mut ui_components::ds::Pen { layer, text, icons, ds },
            kind_r,
            DropdownSpec {
                value: &t(form.body_kind.label_key()),
                open: self.picker.is_open(),
                hovered: self.hover == Some(Hit::BodyKind),
                enabled: true,
                note: None,
                placeholder: None,
            },
        );
        hits.push((kind_r, Hit::BodyKind));
        *anchor = kind_r;
        let area = Rect::new(
            (content.min_x(), kind_r.max_y() + px(BELOW_KIND)),
            (content.size.width, (content.max_y() - kind_r.max_y() - px(BELOW_KIND)).max(0.0)),
        );
        match form.body_kind {
            BodyKind::None => ds::empty_state(
                &mut ui_components::ds::Pen { layer, text, icons, ds },
                area,
                (&t("http.no_body"), Some(&t("http.no_body_detail"))),
            ),
            BodyKind::UrlEncoded => paint_rows(
                ((layer, text, icons), ds),
                (area, Table::Form, &mut form.form),
                ((focus, self.hover), &mut *hits),
            ),
            BodyKind::FormData => paint_rows(
                ((layer, text, icons), ds),
                (area, Table::Multipart, &mut form.parts),
                ((focus, self.hover), &mut *hits),
            ),
            BodyKind::File => {
                let r = Rect::new((area.min_x(), area.min_y()), (area.size.width, px(FIELD_H)));
                form.file.paint(
                    (layer, text),
                    (r, focus == Some(Focus::File)),
                    (&t("http.file_placeholder"), &ds::field_style(ds, code, false)),
                );
                hits.push((r, Hit::Field(Focus::File)));
            }
            BodyKind::GraphQl => {
                paint_graphql(form, &mut ScenePen { scene, text, icons, ds }, (area, focus, hits));
                scene.push_layer(Some(b));
            }
            _ => {
                hits.push((area, Hit::Field(Focus::Area(Area::Body))));
                form.body.paint(
                    &mut ScenePen { scene, text, icons, ds },
                    area,
                    MultilineSpec {
                        placeholder: &t("http.body_placeholder"),
                        focused: focus == Some(Focus::Area(Area::Body)),
                        subject_limit: None,
                        marks: &[],
                    },
                );
                scene.push_layer(Some(b));
            }
        }
    }

    /// The Auth tab's content.
    pub(super) fn paint_auth(&mut self, pen: TabPen<'_, '_>) {
        let TabPen { text, icons, ds, hits, anchor, content, focus, font, code, scene, .. } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Some(form) = self.form.as_mut() else { return };
        let layer = scene.top_layer();
        let kind_r = Rect::new((content.min_x(), content.min_y()), (px(KIND_W), px(FIELD_H)));
        ds::dropdown(
            &mut ui_components::ds::Pen { layer, text, icons, ds },
            kind_r,
            DropdownSpec {
                value: &t(form.auth_kind.label_key()),
                open: self.picker.is_open(),
                hovered: self.hover == Some(Hit::AuthKind),
                enabled: true,
                note: None,
                placeholder: None,
            },
        );
        hits.push((kind_r, Hit::AuthKind));
        *anchor = kind_r;
        let mut y = kind_r.max_y() + px(space::LG);
        if form.auth_kind == AuthKind::None {
            let area = Rect::new(
                (content.min_x(), y),
                (content.size.width, (content.max_y() - y).max(0.0)),
            );
            ds::empty_state(
                &mut ui_components::ds::Pen { layer, text, icons, ds },
                area,
                (&t("http.no_auth"), None),
            );
        }
        for (i, label) in form.auth_kind.fields().iter().enumerate() {
            let shaped = text.shape_line(&t(label), &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (content.min_x(), ds::optical_baseline(y, px(FIELD_H), &font)),
                    p.text_muted,
                ),
            );
            let r = Rect::new(
                (content.min_x() + px(LABEL_W), y),
                ((content.size.width - px(LABEL_W)).max(0.0), px(FIELD_H)),
            );
            if let Some(input) = form.auth.get(i) {
                input.paint(
                    (layer, text),
                    (r, focus == Some(Focus::Auth(i))),
                    ("", &ds::field_style(ds, code.clone(), false)),
                );
            }
            hits.push((r, Hit::Field(Focus::Auth(i))));
            y += px(FIELD_ROW_H);
        }
        if form.auth_kind == AuthKind::ApiKey {
            let label =
                t(if form.key_in_query { "http.auth_in_query" } else { "http.auth_in_header" });
            let w = ds::toolbar_button_width(text, ds, &label);
            let r = Rect::new((content.min_x() + px(LABEL_W), y), (w, px(ds::TOOLBAR_BUTTON_H)));
            let spec = ButtonSpec::new(ButtonKind::Toolbar)
                .label(&label)
                .icon("arrow-right")
                .hovered(self.hover == Some(Hit::KeyPlace));
            ds::button(&mut ui_components::ds::Pen { layer, text, icons, ds }, r, spec);
            hits.push((r, Hit::KeyPlace));
        }
        if form.auth_kind == AuthKind::OAuth2 {
            let note =
                text.shape_line(&t("http.auth_oauth2_note"), &ds.ui_font(type_scale::SECONDARY));
            draw_text(layer, (&note, (content.min_x(), y + px(CAPTION_BASE)), p.text_muted));
        }
    }

    /// The Scripts tab's content.
    pub(super) fn paint_scripts(&mut self, pen: TabPen<'_, '_>) {
        let TabPen { scene, text, icons, ds, hits, b, content, focus, .. } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Some(form) = self.form.as_mut() else { return };
        let layer = scene.top_layer();
        let small = ds.ui_font(type_scale::SECONDARY).with_weight(Font::SEMIBOLD);
        let half = ((content.size.height - px(SCRIPTS_CAPTIONS)) / 2.0).max(0.0);
        let c1 = text.shape_line(&t("http.script_before"), &small);
        draw_text(
            layer,
            (&c1, (content.min_x(), content.min_y() + px(CAPTION_BASE)), p.text_muted),
        );
        let pre = Rect::new(
            (content.min_x(), content.min_y() + px(SCRIPT_TOP)),
            (content.size.width, half),
        );
        let c2 = text.shape_line(&t("http.script_after"), &small);
        draw_text(
            layer,
            (&c2, (content.min_x(), pre.max_y() + px(SECOND_CAPTION_BASE)), p.text_muted),
        );
        let post = Rect::new(
            (content.min_x(), pre.max_y() + px(SECOND_SCRIPT_TOP)),
            (content.size.width, (content.max_y() - pre.max_y() - px(SECOND_SCRIPT_TOP)).max(0.0)),
        );
        hits.push((pre, Hit::Field(Focus::Area(Area::Pre))));
        hits.push((post, Hit::Field(Focus::Area(Area::Post))));
        form.pre.paint(
            &mut ScenePen { scene, text, icons, ds },
            pre,
            MultilineSpec {
                placeholder: "request.variables.set(\"id\", 1);",
                focused: focus == Some(Focus::Area(Area::Pre)),
                subject_limit: None,
                marks: &[],
            },
        );
        form.post.paint(
            &mut ScenePen { scene, text, icons, ds },
            post,
            MultilineSpec {
                placeholder: "client.test(\"ok\", () => client.assert(response.status === 200));",
                focused: focus == Some(Focus::Area(Area::Post)),
                subject_limit: None,
                marks: &[],
            },
        );
        scene.push_layer(Some(b));
    }

    /// The Settings tab's content.
    pub(super) fn paint_settings(&mut self, pen: TabPen<'_, '_>) {
        let TabPen { text, icons, ds, hits, content, focused, font, code, scene, .. } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Some(form) = self.form.as_mut() else { return };
        let layer = scene.top_layer();
        let mut y = content.min_y();
        for (setting, key, on) in [
            (
                super::super::super::Setting::Redirects,
                "http.setting_redirects",
                form.follow_redirects,
            ),
            (super::super::super::Setting::Cookies, "http.setting_cookies", form.cookie_jar),
            (super::super::super::Setting::History, "http.setting_history", form.history),
            (super::super::super::Setting::Encoding, "http.setting_encoding", form.encoding),
        ] {
            let mid = y + px(space::LG);
            let check = ds::checkbox(
                &mut ui_components::ds::Pen { layer, text, icons, ds },
                (content.min_x(), mid),
                (if on { Check::On } else { Check::Off }, true),
            );
            let shaped = text.shape_line(&t(key), &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (check.max_x() + px(CHECK_GAP), ds::optical_baseline(y, px(FIELD_H), &font)),
                    p.text,
                ),
            );
            hits.push((
                Rect::new(
                    (content.min_x(), y),
                    (check.max_x() - content.min_x() + px(CHECK_GAP) + shaped.width, px(FIELD_H)),
                ),
                Hit::Toggle(setting),
            ));
            y += px(CHECK_ROW_H);
        }
        y += px(space::SM);
        for (focus, key) in [
            (Focus::Timeout, "http.setting_timeout"),
            (Focus::ConnectTimeout, "http.setting_connect_timeout"),
        ] {
            let shaped = text.shape_line(&t(key), &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (content.min_x(), ds::optical_baseline(y, px(FIELD_H), &font)),
                    p.text_muted,
                ),
            );
            let r = Rect::new(
                (content.min_x() + px(SETTING_LABEL_W), y),
                (px(SETTING_FIELD_W), px(FIELD_H)),
            );
            let input = if focus == Focus::Timeout { &form.timeout } else { &form.connect_timeout };
            input.paint(
                (layer, text),
                (r, self.focus == Some(focus) && focused),
                (&t("http.setting_default"), &ds::field_style(ds, code.clone(), false)),
            );
            hits.push((r, Hit::Field(focus)));
            y += px(FIELD_ROW_H);
        }
        let note = text.shape_line(&t("http.setting_units"), &ds.ui_font(type_scale::LABEL));
        draw_text(
            layer,
            (&note, (content.min_x() + px(SETTING_LABEL_W), y + px(NOTE_DOWN)), p.text_muted),
        );
    }

    /// The Docs tab's content.
    pub(super) fn paint_docs(&mut self, pen: TabPen<'_, '_>) {
        let TabPen { scene, text, icons, ds, hits, b, content, focus, font, .. } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let Some(form) = self.form.as_mut() else { return };
        let layer = scene.top_layer();
        let labels = [t("http.docs_write"), t("http.docs_preview")];
        let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let w = ds::segmented_width(text, ds, &label_refs);
        let segments = ds::segmented(
            &mut ui_components::ds::Pen { layer, text, icons, ds },
            ds::SegmentedSpec {
                right: content.min_x() + w,
                mid: content.min_y() + px(space::LG),
                labels: &label_refs,
                selected: usize::from(self.docs_preview),
                hovered: None,
            },
        );
        for (i, r) in segments.into_iter().enumerate() {
            hits.push((r, Hit::DocsMode(i == 1)));
        }
        let area = Rect::new(
            (content.min_x(), content.min_y() + px(DOCS_MODE_H)),
            (content.size.width, (content.size.height - px(DOCS_MODE_H)).max(0.0)),
        );
        if self.docs_preview {
            let mut y = area.min_y() + px(DOCS_TOP);
            for line in form.docs.text().lines() {
                let (line, f) = match line.strip_prefix("# ") {
                    Some(heading) => {
                        (heading, ds.ui_font(type_scale::HEADING_XL).with_weight(Font::SEMIBOLD))
                    }
                    None => (line, font.clone()),
                };
                let shaped = text.shape_line(line, &f);
                draw_text(layer, (&shaped, (area.min_x(), y), p.text));
                y += (f.size * 1.6).round();
            }
        } else {
            hits.push((area, Hit::Field(Focus::Area(Area::Docs))));
            form.docs.paint(
                &mut ScenePen { scene, text, icons, ds },
                area,
                MultilineSpec {
                    placeholder: &t("http.docs_placeholder"),
                    focused: focus == Some(Focus::Area(Area::Docs)),
                    subject_limit: None,
                    marks: &[],
                },
            );
            scene.push_layer(Some(b));
        }
    }
}

/// A GraphQL body: its query over its variables (the query the larger), each a field.
fn paint_graphql(
    form: &mut crate::views::editor::form::Form,
    pen: &mut ScenePen<'_, '_>,
    (area, focus, hits): (Rect, Option<Focus>, &mut Vec<(Rect, Hit)>),
) {
    let px = |v: f32| pen.ds.px(v);
    let half = (area.size.height * 0.62).round();
    let q = Rect::new((area.min_x(), area.min_y()), (area.size.width, half - px(HALVES_GAP)));
    let v = Rect::new(
        (area.min_x(), q.max_y() + px(space::MD)),
        (area.size.width, (area.max_y() - q.max_y() - px(space::MD)).max(0.0)),
    );
    hits.push((q, Hit::Field(Focus::Area(Area::Body))));
    hits.push((v, Hit::Field(Focus::Area(Area::Variables))));
    let field = |placeholder, focused| MultilineSpec {
        placeholder,
        focused,
        subject_limit: None,
        marks: &[],
    };
    form.body.paint(pen, q, field("query { … }", focus == Some(Focus::Area(Area::Body))));
    form.variables.paint(
        pen,
        v,
        field("{ \"variables\": … }", focus == Some(Focus::Area(Area::Variables))),
    );
}

/// The URL as it goes in `content`'s top, and its copy button (`hovered`): where the preview
/// and the button are.
fn paint_url_preview(
    pen: &mut ui_components::ds::Pen<'_, '_>,
    (content, url, code): (Rect, &str, &Font),
    hovered: bool,
) -> (Rect, Rect) {
    let ds = pen.ds;
    let p = ds.palette;
    let px = |v: f32| ds.px(v);
    let preview =
        Rect::new((content.min_x(), content.min_y()), (content.size.width, px(PREVIEW_H)));
    pen.layer.quad(
        Quad::filled(preview, p.text.with_alpha(PREVIEW_FILL))
            .rounded(px(radius::SM))
            .bordered(ds.line(), p.card_border),
    );
    let small = ds.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
    let caption = pen.text.shape_line(&t("http.url_preview"), &small);
    draw_text(
        pen.layer,
        (
            &caption,
            (preview.min_x() + px(space::MD), preview.min_y() + px(PREVIEW_CAPTION_BASE)),
            p.text_muted,
        ),
    );
    let copy_r = Rect::new(
        (preview.max_x() - px(COPY_RIGHT), preview.min_y() + px(COPY_TOP)),
        (px(COPY_SIDE), px(COPY_SIDE)),
    );
    let shown =
        ds::ellipsize(pen.text, (url, code), copy_r.min_x() - preview.min_x() - px(space::XL));
    let shaped = pen.text.shape_line(&shown, code);
    draw_text(
        pen.layer,
        (
            &shaped,
            (preview.min_x() + px(space::MD), preview.min_y() + px(PREVIEW_URL_BASE)),
            p.text,
        ),
    );
    let spec =
        ButtonSpec::new(ButtonKind::Ghost).icon("copy").rest_tone(Tone::Neutral).hovered(hovered);
    ds::button(pen, copy_r, spec);
    (preview, copy_r)
}
