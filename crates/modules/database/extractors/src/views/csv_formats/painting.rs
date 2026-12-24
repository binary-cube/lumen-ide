//! How the formats' view is drawn.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;

/// The room on the view's left and right (points).
const PAD: f32 = 20.0;
/// The list's width (points).
const LIST_W: f32 = 190.0;
/// A form's line: its label and its field (points).
const LINE_H: f32 = 44.0;
/// The formats' list (logical pixels): the room kept under it, a row and its text's inset,
/// the room between it and what's under it.
const LIST_FOOT_ROOM: f32 = 120.0;
const ROW_H: f32 = 30.0;
const ROW_TEXT_PAD: f32 = 10.0;
const LIST_GAP: f32 = 10.0;
/// The list's ground and the preview's (of the text's color).
const LIST_FILL: f32 = 0.025;
const PREVIEW_FILL: f32 = 0.035;
/// The fields (logical pixels): a field's height and least width, between chips, between a
/// checkbox and its label; a field beside its label (the label's width, the field's least).
const FIELD_H: f32 = 36.0;
const FIELD_LEAST: f32 = 60.0;
const CHIP_GAP: f32 = 6.0;
const CHECK_GAP: f32 = 10.0;
const LABEL_W: f32 = 110.0;
const BESIDE_LEAST: f32 = 120.0;
/// A field's text inset and its caret (logical pixels).
const FIELD_PADDING: f32 = 10.0;
const CARET_W: f32 = 1.5;
/// The preview (logical pixels): its least height, a line, its text's inset and top.
const PREVIEW_LEAST: f32 = 60.0;
const PREVIEW_LINE: f32 = 18.0;
const PREVIEW_PAD: f32 = 10.0;
const PREVIEW_TOP: f32 = 6.0;
/// The footer (logical pixels): its height, the note above it and its line, between its
/// buttons.
const FOOTER_H: f32 = 56.0;
const NOTE_UP: f32 = 30.0;
const NOTE_H: f32 = 20.0;
const BUTTON_GAP: f32 = 10.0;

impl FormatsView {
    /// How the formats' view is drawn: the list on the left with its buttons, the format on
    /// the right (its fields, its options, its preview), the footer.
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        self.hits.clear();
        // Only the fields drawn now can be pressed.
        self.fields = [Rect::default(); 3];
        let Some(editor) = self.editor.clone() else { return };
        let list = self.paint_list(ctx.lend(), &editor);
        let y = self.paint_fields(ctx.lend(), (&editor, list));
        let y = self.paint_options(ctx.lend(), (&editor, list, y));
        Self::paint_preview(ctx.lend(), (&editor, list, y));
        self.paint_footer(ctx, &editor);
    }

    /// The formats' list on the left, Add / Remove under it. The list's room.
    fn paint_list(&mut self, ctx: ViewerPaint<'_>, editor: &FormatsEditor) -> Rect {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        let pad = px(PAD);
        let font = ds.ui_font(type_scale::FIELD);
        let list_w = px(LIST_W);
        let list = Rect::new(
            (b.min_x() + pad, b.min_y() + px(space::SM)),
            (list_w, b.size.height - px(LIST_FOOT_ROOM)),
        );
        layer.quad(
            render_api::Quad::filled(list, p.text.with_alpha(LIST_FILL))
                .rounded(px(ds::radius::MD))
                .bordered(ds.line(), p.border),
        );
        let row_h = px(ROW_H);
        for (i, f) in editor.formats.iter().enumerate() {
            let r = Rect::new(
                (list.min_x() + px(space::XS), list.min_y() + px(space::XS) + i as f32 * row_h),
                (list_w - px(space::SM), row_h),
            );
            if r.max_y() > list.max_y() {
                break;
            }
            let on = i == editor.selected;
            ds::RowHighlight::new(on, self.hover == Some(Hit::Format(i)))
                .selected_alpha(FORMAT_CHOSEN)
                .hover(ds::HoverFill::Background)
                .radius(ds::radius::SM)
                .paint(layer, &ds, r);
            let label =
                ds::ellipsize(text, (&f.name, &font), r.size.width - px(ROW_TEXT_PAD * 2.0));
            let shaped = text.shape_line(&label, &font);
            draw_text(
                layer,
                (
                    &shaped,
                    (r.min_x() + px(ROW_TEXT_PAD), ds::optical_baseline(r.min_y(), row_h, &font)),
                    if on { p.accent } else { p.text },
                ),
            );
            self.hits.push((r, Hit::Format(i)));
        }
        // Add / remove under the list.
        let bh = px(ds::BUTTON_H);
        let below = list.max_y() + px(LIST_GAP);
        let add = t("extract.format_add");
        let remove = t("extract.format_remove");
        let aw = ds::primary_width(text, &ds, &[&add]);
        let a = Rect::new((list.min_x(), below), (aw, bh));
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (a, &add),
            (true, self.hover == Some(Hit::Add)),
        );
        self.hits.push((a, Hit::Add));
        let rw = ds::primary_width(text, &ds, &[&remove]);
        let r = Rect::new((a.max_x() + px(space::SM), below), (rw, bh));
        let can_remove = editor.formats.len() > 1;
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (r, &remove),
            (can_remove, self.hover == Some(Hit::Remove)),
        );
        if can_remove {
            self.hits.push((r, Hit::Remove));
        }
        list
    }

    /// The format's name, its separator and its quote. Where the next line starts.
    fn paint_fields(
        &mut self,
        ctx: ViewerPaint<'_>,
        (editor, list): (&FormatsEditor, Rect),
    ) -> f32 {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        let form = Form::beside(&ds, (b, list));
        let Form { fx, fw, line_h, .. } = form;
        let font = ds.ui_font(type_scale::FIELD);
        let style = |error: bool| field_style(&ds, p, error);
        let format = editor.current();
        let focus = self.field();
        let mut y = b.min_y() + px(space::SM);
        // Name.
        form.label((layer, text), ("extract.format_name", y), (&font, &ds));
        let field = Rect::new((fx, y + px(space::XS)), (fw, px(FIELD_H)));
        let focused = focus == Some(Field::Name);
        self.name.paint(
            (layer, text),
            (field, focused),
            (&t("extract.format_name"), &style(format.name.trim().is_empty())),
        );
        self.fields[0] = field;
        y += line_h;
        // Separator: the usual ones, or any other typed.
        form.label((layer, text), ("extract.format_separator", y), (&font, &ds));
        let mid = y + line_h / 2.0;
        let mut x = fx;
        for (i, sep) in SEPARATORS.iter().enumerate() {
            let shown = if *sep == "\t" { t("extract.separator_tab") } else { (*sep).to_owned() };
            let r = ds::choice(
                &mut Pen { layer, text, icons, ds: &ds },
                ChoiceSpec {
                    x,
                    mid,
                    label: &shown,
                    selected: format.separator == *sep,
                    hovered: self.hover == Some(Hit::Separator(i)),
                },
            );
            self.hits.push((r, Hit::Separator(i)));
            x = r.max_x() + px(CHIP_GAP);
        }
        let other = Rect::new(
            (x + px(space::XS), y + px(space::XS)),
            ((fx + fw - x - px(space::XS)).max(px(FIELD_LEAST)), px(FIELD_H)),
        );
        let custom = !SEPARATORS.contains(&format.separator.as_str());
        self.separator.paint(
            (layer, text),
            (other, focus == Some(Field::Separator)),
            (&t("extract.separator_other"), &style(custom && format.separator.is_empty())),
        );
        self.fields[1] = other;
        y += line_h;
        // Quote.
        form.label((layer, text), ("extract.format_quote", y), (&font, &ds));
        let mid = y + line_h / 2.0;
        let mut x = fx;
        let none = t("extract.quote_none");
        for (i, (shown, quote)) in
            [("\"", Some('"')), ("'", Some('\'')), (none.as_str(), None)].into_iter().enumerate()
        {
            let r = ds::choice(
                &mut Pen { layer, text, icons, ds: &ds },
                ChoiceSpec {
                    x,
                    mid,
                    label: shown,
                    selected: format.quote == quote,
                    hovered: self.hover == Some(Hit::Quote(i as u8)),
                },
            );
            self.hits.push((r, Hit::Quote(i as u8)));
            x = r.max_x() + px(CHIP_GAP);
        }
        y += line_h;
        y
    }

    /// The format's header, NULL's text and line ending. Where the preview starts.
    fn paint_options(
        &mut self,
        ctx: ViewerPaint<'_>,
        (editor, list, mut y): (&FormatsEditor, Rect, f32),
    ) -> f32 {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        let form = Form::beside(&ds, (b, list));
        let Form { fx, fw, line_h, .. } = form;
        let font = ds.ui_font(type_scale::FIELD);
        let style = |error: bool| field_style(&ds, p, error);
        let format = editor.current();
        let focus = self.field();
        // The header.
        let mid = y + line_h / 2.0;
        let check = ds::checkbox(
            &mut Pen { layer, text, icons, ds: &ds },
            (fx, mid),
            (if format.header { ds::Check::On } else { ds::Check::Off }, true),
        );
        let shaped = text.shape_line(&t("extract.format_header"), &font);
        draw_text(
            layer,
            (
                &shaped,
                (check.max_x() + px(CHECK_GAP), ds::optical_baseline(y, line_h, &font)),
                p.text,
            ),
        );
        self.hits.push((
            Rect::new((fx, y), (check.size.width + px(CHECK_GAP) + shaped.width, line_h)),
            Hit::Header,
        ));
        y += line_h;
        // NULL's text.
        form.label((layer, text), ("extract.format_null", y), (&font, &ds));
        let field = Rect::new((fx, y + px(space::XS)), (fw, px(FIELD_H)));
        self.null.paint(
            (layer, text),
            (field, focus == Some(Field::Null)),
            (&t("extract.null_empty"), &style(false)),
        );
        self.fields[2] = field;
        y += line_h;
        // The line ending.
        form.label((layer, text), ("extract.format_line_end", y), (&font, &ds));
        let mid = y + line_h / 2.0;
        let mut x = fx;
        for (crlf, shown) in [(false, "LF  \\n"), (true, "CRLF  \\r\\n")] {
            let r = ds::choice(
                &mut Pen { layer, text, icons, ds: &ds },
                ChoiceSpec {
                    x,
                    mid,
                    label: shown,
                    selected: (format.line_end == LineEnd::CrLf) == crlf,
                    hovered: self.hover == Some(Hit::LineEnd(crlf)),
                },
            );
            self.hits.push((r, Hit::LineEnd(crlf)));
            x = r.max_x() + px(CHIP_GAP);
        }
        y += line_h + px(space::XS);
        y
    }

    /// The format's preview: its first lines, under the options.
    fn paint_preview(ctx: ViewerPaint<'_>, (editor, list, y): (&FormatsEditor, Rect, f32)) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        let pad = px(PAD);
        let Form { x0, .. } = Form::beside(&ds, (b, list));
        let code = ds.code_font(-1.5);
        let preview =
            Rect::new((x0, y), (b.max_x() - pad - x0, (list.max_y() - y).max(px(PREVIEW_LEAST))));
        layer.quad(
            render_api::Quad::filled(preview, p.text.with_alpha(PREVIEW_FILL))
                .rounded(px(ds::radius::MD))
                .bordered(ds.line(), p.border),
        );
        let lh = px(PREVIEW_LINE);
        for (i, line) in editor.preview().lines().take(4).enumerate() {
            let shown =
                ds::ellipsize(text, (line, &code), preview.size.width - px(PREVIEW_PAD * 2.0));
            let shaped = text.shape_line(&shown, &code);
            draw_text(
                layer,
                (
                    &shaped,
                    (
                        preview.min_x() + px(PREVIEW_PAD),
                        ds::optical_baseline(
                            preview.min_y() + px(PREVIEW_TOP) + i as f32 * lh,
                            lh,
                            &code,
                        ),
                    ),
                    p.text,
                ),
            );
        }
    }

    /// What can't be saved, and the buttons: OK, Cancel, Reset.
    fn paint_footer(&mut self, ctx: ViewerPaint<'_>, editor: &FormatsEditor) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, .. } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        let layer = scene.push_layer(Some(b));
        let pad = px(PAD);
        let small = ds.ui_font(type_scale::LABEL);
        let bh = px(ds::BUTTON_H);
        let by = b.max_y() - px(FOOTER_H) + (px(FOOTER_H) - bh) / 2.0;
        let problem = editor.problem();
        if let Some(why) = &problem {
            let shown = ds::ellipsize(text, (why, &small), b.size.width - 2.0 * pad);
            let shaped = text.shape_line(&shown, &small);
            draw_text(
                layer,
                (
                    &shaped,
                    (b.min_x() + pad, ds::optical_baseline(by - px(NOTE_UP), px(NOTE_H), &small)),
                    p.danger,
                ),
            );
        }
        let ok = t("extract.configure_ok");
        let w = ds::primary_width(text, &ds, &[&ok]);
        let g = Rect::new((b.max_x() - pad - w, by), (w, bh));
        ds::primary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (g, &ok),
            (problem.is_none(), self.hover == Some(Hit::Ok)),
        );
        self.hits.push((g, Hit::Ok));
        let cancel = t("extract.configure_cancel");
        let cw = ds::primary_width(text, &ds, &[&cancel]);
        let c = Rect::new((g.min_x() - px(BUTTON_GAP) - cw, by), (cw, bh));
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (c, &cancel),
            (true, self.hover == Some(Hit::Cancel)),
        );
        self.hits.push((c, Hit::Cancel));
        let reset = t("extract.configure_reset");
        let rw = ds::primary_width(text, &ds, &[&reset]);
        let r = Rect::new((b.min_x() + pad, by), (rw, bh));
        ds::secondary_button(
            &mut Pen { layer, text, icons, ds: &ds },
            (r, &reset),
            (true, self.hover == Some(Hit::Reset)),
        );
        self.hits.push((r, Hit::Reset));
    }
}

/// Where the format's form is, right of the list: its labels' left, its fields' left and
/// width, a line's height.
#[derive(Debug, Clone, Copy)]
struct Form {
    x0: f32,
    fx: f32,
    fw: f32,
    line_h: f32,
}

impl Form {
    /// The label `key` of the line at `y`, muted, on the form's left.
    fn label(
        &self,
        (layer, text): (&mut render_api::Layer, &mut text_layout::TextSystem),
        (key, y): (&str, f32),
        (font, ds): (&text_layout::Font, &Ctx<'_>),
    ) {
        let shaped = text.shape_line(&t(key), font);
        let base = ds::optical_baseline(y, self.line_h, font);
        draw_text(layer, (&shaped, (self.x0, base), ds.palette.text_muted));
    }

    /// The form beside `list`, in the view's room `b`.
    fn beside(ds: &Ctx<'_>, (b, list): (Rect, Rect)) -> Self {
        let px = |v: f32| ds.px(v);
        let x0 = list.max_x() + px(space::XL);
        let label_w = px(LABEL_W);
        let fx = x0 + label_w;
        let fw = (b.max_x() - px(PAD) - fx).max(px(BESIDE_LEAST));
        Self { x0, fx, fw, line_h: px(LINE_H) }
    }
}

/// A field's look, its border red when what it holds can't be saved.
fn field_style(ds: &Ctx<'_>, p: &ui_components::Palette, error: bool) -> TextInputStyle {
    let px = |v: f32| ds.px(v);
    TextInputStyle {
        font: ds.ui_font(type_scale::FIELD),
        background: p.input_background,
        border: if error { p.danger } else { p.input_border },
        border_focused: if error { p.danger } else { p.accent },
        text: p.text,
        placeholder: p.text_muted,
        selection: p.selection,
        caret: p.caret,
        radius: px(ds::radius::MD),
        border_width: ds.line(),
        padding: px(FIELD_PADDING),
        caret_width: px(CARET_W).max(1.0),
        lead: 0.0,
        trail: 0.0,
    }
}
