//! How a dialog is drawn: its frame, its message, its list.

use super::*;
use crate::ds::space;
use ui_components::Painter;
use ui_components::ds::Pen;

/// A dialog's card (logical pixels): its inset, the room it keeps from the window's sides and
/// from its top and bottom, its icon's box and the gap after it, a field (its height, the gap
/// above it), below its text, a text's line; a checkbox's row (its height, its middle below
/// the top, its hit's height, its warning below the middle); a list's icon and the gap after
/// it; how far it rises while it appears.
const DIALOG_PAD: f32 = 22.0;
const VIEW_MARGIN: f32 = 40.0;
const DIALOG_MARGIN: f32 = 16.0;
const ICON_BOX: f32 = 36.0;
const ICON_GAP: f32 = 14.0;
const FIELD_H: f32 = 36.0;
const FIELD_GAP: f32 = 14.0;
const TEXT_FOOT: f32 = 6.0;
const TEXT_H: f32 = 20.0;
const CHECK_H: f32 = 34.0;
const CHECK_MID: f32 = 20.0;
const CHECK_HIT_H: f32 = 24.0;
const WARNING_TOP: f32 = 18.0;
const LIST_ICON: f32 = 14.0;
const LIST_ICON_GAP: f32 = 6.0;
const APPEAR_LIFT: f32 = 8.0;

impl Dialog {
    pub fn paint(&mut self, painter: Painter<'_>) {
        let Painter { text, scene, palette, icons } = painter;
        self.rects.clear();
        let Some(spec) = self.shown() else { return };
        // Appearing: it asks for its own frames while it's drawn.
        if self.moving() {
            scene.want_frame(kernel::time::now(), "dialog");
        }
        let spec = &spec;
        let t = self.appear.value();
        let ctx = Ctx::new(palette, self.scale).with_opacity(t);
        let px = |v: f32| ctx.px(v);
        let v = self.viewport;
        let style = Style::new(ctx, text);

        let pad = px(DIALOG_PAD);
        // As wide as its buttons need side by side (never less than the usual card), as the
        // window lets it; past that, the buttons one under another.
        let buttons = buttons_width(spec, (&style, text));
        let width = px(CARD_W).max(buttons + 2.0 * pad).min(v.size.width - px(VIEW_MARGIN));
        let stacked = buttons + 2.0 * pad > width;
        let icon_box = px(ICON_BOX);
        let text_x = pad + icon_box + px(ICON_GAP);
        let max_text = width - text_x - pad;
        let rows = wrap_message((&spec.message, (&style.body, &style.strong)), (max_text, text));
        // The title on as many rows as it needs (a long file name broken where it must).
        let title_rows = wrap_title((&spec.title, &style.title), (max_text, text));
        let title_h = (style.title.size * 1.3).round();
        let line_h = (style.body.size * 1.5).round();
        let footer_h = footer_height(spec.buttons.len(), stacked, &ctx);
        let field_h = if self.input.is_some() { px(FIELD_H) + px(FIELD_GAP) } else { 0.0 };
        let (warning, check_h) = self.check_lines(spec, (max_text, line_h), (&style, text));
        let tm = style.title_m;
        let folder = common_folder(&spec.list);
        let list = ListLayout::new((spec.list.len(), !folder.is_empty()), (line_h, &ctx));
        let content_h = (tm.ascent + tm.descent)
            + title_rows.len().saturating_sub(1) as f32 * title_h
            + px(TEXT_FOOT)
            + rows.len() as f32 * line_h
            + field_h
            + check_h;
        // The list's section starts below the rest, edge to edge, down to the footer.
        let list_top = pad + content_h.max(icon_box) + pad;
        // The window's room: the list gives up rows first (down to two), the buttons stay.
        let room = v.size.height - 2.0 * px(DIALOG_MARGIN);
        let above = list.above;
        let list = list.within(room - list_top - footer_h - above);
        let height = list_top + list.height() + footer_h;
        let card = place_card(v, (width, height), (t, &ctx));
        self.card = card;
        let geo = Geometry { card, pad, icon_box, text_x, max_text, line_h, footer_h, stacked };

        paint_card(scene, (v, card), &ctx);
        let layer = scene.push_layer(Some(card));
        paint_icon((spec, &geo), (icons, (layer, &ctx)));
        let mut y = paint_message(((&title_rows, title_h), &rows, &geo), (&style, text, layer));
        if list.rows > 0 {
            let at = card.min_y() + list_top;
            let section =
                ListSection { spec, folder, y: at, list: &list, geo: &geo, style: &style, icons };
            self.paint_list(section, text, scene);
        }
        // The text field (e.g. the new name), below the message.
        if let Some(input) = &mut self.input {
            let field = field_rect(y, &geo, &ctx);
            y = field.max_y() + px(space::XS);
            paint_input((input, field), (&style, text, scene));
        }
        // The checkbox, then (checked) its warning in the danger color.
        if let Some(check) = &spec.check {
            self.paint_check((check, y, &warning), &geo, (&style, text, icons, scene));
        }

        self.paint_buttons(spec, &geo, (&style, text, icons, scene));
    }

    /// The footer and its buttons.
    fn paint_buttons(
        &mut self,
        spec: &DialogSpec,
        geo: &Geometry,
        (style, text, icons, scene): (&Style<'_>, &mut TextSystem, &icons::Icons, &mut Scene),
    ) {
        let layer = paint_footer(geo, scene, &style.ctx);
        let rects = layout_buttons((spec, geo), (style, text));
        for (i, &r) in rects.iter().enumerate() {
            self.paint_button((spec, i, r), (style, icons), (text, layer));
        }
        self.rects = rects;
    }

    /// The checkbox's lines: its warning (in the danger color) while it's checked, and the
    /// room the checkbox and its warning take.
    fn check_lines(
        &self,
        spec: &DialogSpec,
        (max_text, line_h): (f32, f32),
        (style, text): (&Style<'_>, &mut TextSystem),
    ) -> (Vec<MessageRow>, f32) {
        let px = |v: f32| style.ctx.px(v);
        let warning = match &spec.check {
            Some(check) if self.checked => {
                wrap_message((&check.warning, (&style.body, &style.strong)), (max_text, text))
            }
            _ => Vec::new(),
        };
        let check_h = if spec.check.is_some() {
            px(CHECK_H)
                + warning.len() as f32 * line_h
                + if warning.is_empty() { 0.0 } else { px(space::XS) }
        } else {
            0.0
        };
        (warning, check_h)
    }

    /// The checkbox at `y` with its label, then (checked) its warning in the danger color.
    fn paint_check(
        &mut self,
        (check, y, warning): (&DialogCheck, f32, &[MessageRow]),
        geo: &Geometry,
        (style, text, icons, scene): (&Style<'_>, &mut TextSystem, &icons::Icons, &mut Scene),
    ) {
        let ctx = &style.ctx;
        let palette = ctx.palette;
        let px = |v: f32| ctx.px(v);
        let card = geo.card;
        let layer = scene.push_layer(Some(card));
        let x = card.min_x() + geo.text_x;
        let mid = y + px(CHECK_MID);
        let state = if self.checked { ds::Check::On } else { ds::Check::Off };
        let boxed = ds::checkbox(&mut Pen { layer, text, icons, ds: ctx }, (x, mid), (state, true));
        let label = text.shape_line(&check.label, &style.body);
        let lx = boxed.max_x() + px(space::SM);
        let color = if self.checked { palette.danger } else { palette.text };
        draw_text(
            layer,
            (
                &label,
                (lx, centered_baseline(mid - px(TEXT_H / 2.0), px(TEXT_H), &style.body_m)),
                ctx.fade(color),
            ),
        );
        self.check_rect = Some(Rect::new(
            (x - px(space::XS), mid - px(space::MD)),
            (lx + label.width - x + px(space::SM), px(CHECK_HIT_H)),
        ));
        let mut wy = mid + px(WARNING_TOP);
        for row in warning {
            let mut wx = x;
            for (word, bold) in row {
                let font = if *bold { &style.strong } else { &style.body };
                let shaped = text.shape_line(word, font);
                draw_text(
                    layer,
                    (
                        &shaped,
                        (wx.round(), (wy + style.body_m.ascent).round()),
                        ctx.fade(palette.danger),
                    ),
                );
                wx += shaped.width;
            }
            wy += geo.line_h;
        }
    }

    /// The list's section from `y` down to the footer, the card's whole width on its own
    /// color (a line above it): the common `folder` on its row, then the entries, only those
    /// in sight shaped.
    pub(super) fn paint_list(
        &mut self,
        ListSection { spec, folder, y, list, geo, style, icons }: ListSection<'_>,
        text: &mut TextSystem,
        scene: &mut Scene,
    ) {
        let ctx = &style.ctx;
        let px = |v: f32| ctx.px(v);
        let palette = ctx.palette;
        let card = geo.card;
        let x = card.min_x() + geo.pad;
        let width = card.size.width - 2.0 * geo.pad;
        let mut y = y;
        let layer = scene.push_layer(Some(card));
        ds::Divider::across((card.min_x(), card.max_x()), y).paint((layer, ctx));
        if !folder.is_empty() {
            y += list.gap;
            let size = px(LIST_ICON);
            let mid = y + geo.line_h / 2.0;
            if let Some(id) = icons.id("folder") {
                let r = Rect::new((x, (mid - size / 2.0).round()), (size, size));
                draw_icon((layer, icons), (id, r, ctx.fade(palette.text_muted)));
            }
            let room = width - size - px(LIST_ICON_GAP);
            let shown =
                ds::ellipsize_start(text, (folder.trim_end_matches('/'), &style.body), room);
            let shaped = text.shape_line(&shown, &style.body);
            let baseline = centered_baseline(y, geo.line_h, &style.body_m);
            draw_text(
                layer,
                (&shaped, (x + size + px(LIST_ICON_GAP), baseline), ctx.fade(palette.text_muted)),
            );
            y += geo.line_h;
        }
        let boxed = Rect::new((card.min_x(), y.round()), (card.size.width, list.box_h.round()));
        let content = spec.list.len() as f32 * list.row_h + 2.0 * list.inset;
        self.list_row = list.row_h;
        self.list_max = (content - boxed.size.height).max(0.0);
        self.list_scroll = self.list_scroll.clamp(0.0, self.list_max);
        let rows = scene.push_layer(Some(boxed));
        let first = ((self.list_scroll - list.inset) / list.row_h).floor().max(0.0) as usize;
        let room = width;
        for (i, entry) in spec.list.iter().enumerate().skip(first) {
            let top = boxed.min_y() + list.inset + i as f32 * list.row_h - self.list_scroll;
            if top > boxed.max_y() {
                break;
            }
            let entry = entry.get(folder.len()..).unwrap_or(entry);
            let shown = ds::ellipsize_path(text, (entry, &style.body), room);
            let (dirs, name) = match shown.rfind('/') {
                Some(i) => shown.split_at(i + 1),
                None => ("", shown.as_str()),
            };
            let baseline = centered_baseline(top, list.row_h, &style.body_m);
            let mut rx = x;
            if !dirs.is_empty() {
                let shaped = text.shape_line(dirs, &style.body);
                draw_text(rows, (&shaped, (rx, baseline), ctx.fade(palette.text_muted)));
                rx += shaped.width;
            }
            let shaped = text.shape_line(name, &style.body);
            draw_text(rows, (&shaped, (rx, baseline), ctx.fade(palette.text)));
        }
        self.list_bar.paint_in(scene, ctx, (boxed, content, self.list_scroll));
        #[cfg(test)]
        {
            self.list_bottom = boxed.max_y();
        }
    }
}

/// The card's place: centered, a quarter down the window (kept in it), rising into place
/// as it appears (`t`).
fn place_card(v: Rect, (width, height): (f32, f32), (t, ctx): (f32, &Ctx<'_>)) -> Rect {
    let px = |v: f32| ctx.px(v);
    let lift = (1.0 - t) * px(APPEAR_LIFT);
    let top = (v.min_y() + v.size.height * 0.26)
        .min(v.max_y() - px(space::LG) - height)
        .max(v.min_y() + px(space::LG));
    Rect::new(
        ((v.min_x() + (v.size.width - width) / 2.0).round(), (top + lift).round()),
        (width.round(), height.round()),
    )
}

/// The window behind set back, and the card's surface over it.
fn paint_card(scene: &mut Scene, (v, card): (Rect, Rect), ctx: &Ctx<'_>) {
    let layer = scene.push_layer(None);
    ds::backdrop(layer, ctx, v);
    ds::surface((layer, ctx), card, (Elevation::High, radius::LG + 2.0));
}
