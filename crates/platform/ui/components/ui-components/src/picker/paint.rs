//! The picker drawn: its search, its rows and their checks, its footer; how wide it wants to be.

use super::*;
use crate::ds::Pen;
use crate::ds::ScenePen;

impl Picker {
    /// Paints it from `anchor` (the field it opened from) within `bounds`, `hints`' keys at
    /// its bottom, in layers of its own.
    /// Where: under (or over) `anchor`, within `bounds`.
    pub fn paint(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (anchor, bounds): (Rect, Rect),
        placeholder: &str,
    ) {
        let ScenePen { scene, text, icons, ds: ctx } = pen.lend();
        self.rows.clear();
        self.search = Rect::default();
        if !self.open {
            return;
        }
        let faded = ctx.with_opacity(ctx.opacity * self.appear.value());
        let ctx = &faded;
        let p = ctx.palette;
        let px = |v: f32| ctx.px(v);
        self.row_h = px(ROW_H);
        let search_h = if self.searches() { px(SEARCH_H) } else { px(6.0) };
        let header_h = px(self.render.0.header_height());
        let footer_h = px(FOOTER_H);
        let chrome = search_h + header_h + footer_h + px(6.0);
        // Below if it fits there whole, else on the side with more room.
        let gap = px(4.0);
        let fits = |room: f32| ((room - chrome) / self.row_h).floor().max(1.0) as usize;
        let wanted = self.shown.len().clamp(1, ROWS);
        let below = fits(bounds.max_y() - anchor.max_y() - gap);
        let above = fits(anchor.min_y() - gap - bounds.min_y());
        let down = below >= wanted || below >= above;
        let visible = wanted.min(if down { below } else { above });
        let height = chrome + visible as f32 * self.row_h;
        // As wide as its field, never narrower than its rows need (one opened from a button:
        // the `+`), within its bounds; rows that fit any width keep the field's (paths).
        let least = if self.render.0.widens() { self.natural_width(text, ctx) } else { 0.0 };
        let width = anchor.size.width.max(least).min(bounds.size.width);
        let top = if down { anchor.max_y() + gap } else { anchor.min_y() - gap - height };
        let left = anchor.min_x().min(bounds.max_x() - width).max(bounds.min_x());
        let r = Rect::new((left, top), (width, height));
        self.area = r;
        let layer = scene.push_layer(None);
        ds::surface_with((layer, ctx), r, ((Elevation::High, radius::LG), p.hover_background));
        // The search.
        if self.searches() {
            let field = Rect::new(
                (r.min_x() + px(8.0), r.min_y() + px(8.0)),
                (r.size.width - px(16.0), px(FIELD_H)),
            );
            // The list open is its focus: the caret always in its field.
            self.query.paint(&mut Pen { layer, text, icons, ds: ctx }, (field, true), placeholder);
            self.search = field;
            ds::divider((layer, ctx), (r.min_x(), r.max_x()), r.min_y() + search_h);
        }
        // The keys, at the bottom.
        let footer = Rect::new((r.min_x(), r.max_y() - footer_h), (r.size.width, footer_h));
        layer.quad(Quad::filled(footer, ctx.fade(p.text.with_alpha(ds::BAND_TINT))));
        ds::divider((layer, ctx), (r.min_x(), r.max_x()), footer.min_y());
        let labels = hint_labels();
        let [pick, select, close] = &*labels;
        let style = p.key_hints(ctx.scale);
        let room = footer.size.width - px(28.0);
        let full: [ui_kit::KeyHint<'_>; 3] =
            [(&["↑", "↓"], pick), (&["↵"], select), (&["esc"], close)];
        // Narrow: the keys alone (what they do left out), else nothing.
        let bare: [ui_kit::KeyHint<'_>; 3] = [(&["↑", "↓"], ""), (&["↵"], ""), (&["esc"], "")];
        let hints = [&full[..], &bare[..]]
            .into_iter()
            .find(|h| ui_kit::key_hints_width(text, h, &style) <= room)
            .unwrap_or(&[]);
        let row = Rect::new((footer.min_x() + px(14.0), footer.min_y()), (room, footer_h));
        paint_key_hints((layer, text), (hints, row, &style));
        // The rows, scrolled.
        let list = Rect::new(
            (r.min_x(), r.min_y() + search_h + header_h + px(3.0)),
            (r.size.width, visible as f32 * self.row_h),
        );
        self.list = list;
        // The content's room in a row: from its left padding to the marks' room (kept,
        // whether shown or not: nothing moves when `↵` comes).
        let marks = px(if self.checks() { 54.0 } else { 32.0 });
        let content_x = list.min_x() + px(16.0);
        let content_w = (list.max_x() - px(14.0) - marks - content_x).max(0.0);
        let key = (content_w as u32, (ctx.scale * 100.0) as u32);
        if self.prepared != Some(key) {
            self.render.0.prepare((text, ctx), &self.items, content_w);
            self.prepared = Some(key);
        }
        // The header (a table's), fixed over the rows.
        if header_h > 0.0 {
            let area = Rect::new((content_x, r.min_y() + search_h), (content_w, header_h));
            let mut pen = RowPaint { layer: &mut *layer, text: &mut *text, icons, ctx };
            self.render.0.paint_header(&mut pen, area);
            ds::divider((layer, ctx), (r.min_x(), r.max_x()), area.max_y());
        }
        let content = self.shown.len() as f32 * self.row_h;
        let max = (content - list.size.height).max(0.0);
        if self.reveal {
            self.reveal = false;
            let at = self.highlight as f32 * self.row_h;
            if at < self.scroll {
                self.scroll = at;
            } else if at + self.row_h > self.scroll + list.size.height {
                self.scroll = at + self.row_h - list.size.height;
            }
        }
        self.scroll = self.scroll.clamp(0.0, max);
        let scroll = self.scroll.round();
        if self.shown.is_empty() {
            let none = i18n::t("picker.none");
            ds::empty_state(&mut Pen { layer, text, icons, ds: ctx }, list, (&none, None));
            self.want_frames(scene);
            return;
        }
        let rows = scene.push_layer(Some(list));
        let first = (scroll / self.row_h) as usize;
        let count = (list.size.height / self.row_h) as usize + 2;
        // The rows in view, by their place among those shown (read in place, never copied).
        let in_view = first..(first + count).min(self.shown.len());
        let right = list.max_x() - px(14.0);
        // To a screen reader: a list of all its rows, the ones shown under it.
        let total = self.shown.len();
        let list_node = move || {
            ui_kit::access::Described::new(ui_kit::access::Role::List, "", list).count(total)
        };
        ui_kit::access::group(list_node, || {
            for at in in_view {
                let i = self.shown[at];
                let top = list.min_y() + at as f32 * self.row_h - scroll;
                let row = Rect::new(
                    (list.min_x() + px(6.0), top + px(1.0)),
                    (list.size.width - px(12.0), self.row_h - px(2.0)),
                );
                let lit = at == self.highlight && (!self.suggest || self.moved);
                // As the git log's lists: the row under the keys (or the mouse) a shade darker.
                ds::RowHighlight::new(false, lit || self.hover == Some(at))
                    .hover(ds::HoverFill::Faint(ROW_LIT))
                    .paint(rows, ctx, row);
                let mid = top + self.row_h / 2.0;
                // On the right: the check on the chosen one, `↵` on the one under the keys.
                if self.chosen.contains(&i)
                    && let Some(id) = icons.id("check")
                {
                    let cs = px(14.0);
                    let at = Rect::new((right - cs, (mid - cs / 2.0).round()), (cs, cs));
                    ui_kit::draw_icon((rows, icons), (id, at, p.accent));
                }
                if lit {
                    let at = if self.checks() { right - px(22.0) } else { right };
                    let hint: [ui_kit::KeyHint<'_>; 1] = [(&["↵"], "")];
                    let w = ui_kit::key_hints_width(text, &hint, &style);
                    let cap = Rect::new(((at - w).round(), top), (w, self.row_h));
                    paint_key_hints((rows, text), (&hint, cap, &style));
                }
                let content =
                    Rect::new((content_x - px(6.0), top), (content_w + px(6.0), self.row_h));
                let mut pen = RowPaint { layer: &mut *rows, text: &mut *text, icons, ctx };
                // A list's item to a screen reader, named by its label (its texts, drawn in it,
                // are that name), chosen when checked.
                let item = &self.items[i];
                let described = || {
                    use ui_kit::access::{Described, Role};
                    Described::new(Role::ListItem, item.label.as_str(), row)
                        .key(i as u64)
                        .index(at)
                        .selected(self.chosen.contains(&i))
                        .focused(lit)
                };
                ui_kit::access::group(described, || {
                    self.render.0.paint_row(&mut pen, item, content)
                });
                if let Some(visible_row) = row.intersect(&list) {
                    self.rows.push((visible_row, at));
                }
            }
        });
        self.bar.paint_in(scene, ctx, (list, content, scroll));
        self.want_frames(scene);
    }

    /// Its own frames while it appears, asked as it's drawn (whoever holds it); its
    /// scrollbar asks for its fading itself.
    fn want_frames(&self, scene: &mut render_api::Scene) {
        if self.moving() {
            scene.want_frame(kernel::time::now(), "picker");
        }
    }

    /// The width its rows need (physical pixels): the longest name, its lead (an avatar or
    /// an icon), the marks' room, the paddings — at least a search field's when it has one.
    pub(super) fn natural_width(&mut self, text: &mut TextSystem, ctx: &Ctx<'_>) -> f32 {
        let key = (ctx.scale * 100.0) as u32;
        if let Some((at, width)) = self.natural
            && at == key
        {
            return width;
        }
        let font = name_font(ctx);
        let widest =
            self.items.iter().map(|i| text.shape_line(&i.label, &font).width).fold(0.0, f32::max);
        let lead = if self.items.iter().any(|i| i.avatar || i.icon.is_some()) { 40.0 } else { 0.0 };
        let least = if self.searches() { 260.0 } else { 180.0 };
        // Its keys at the bottom read whole too.
        let labels = hint_labels();
        let [pick, select, close] = &*labels;
        let hints: [ui_kit::KeyHint<'_>; 3] =
            [(&["↑", "↓"], pick), (&["↵"], select), (&["esc"], close)];
        let keys = ui_kit::key_hints_width(text, &hints, &ctx.palette.key_hints(ctx.scale));
        let width = (widest + ctx.px(18.0 + lead + 76.0 + 14.0 + 12.0))
            .max(keys + ctx.px(28.0))
            .max(ctx.px(least));
        self.natural = Some((key, width));
        width
    }
}
