//! The drawer's lists drawn: its menus, a search's results, a menu's items and submenus.

use super::*;
use crate::ds::space;
use ui_components::ds::type_scale;

/// The drawer's lists (logical pixels): above their first row, below their last, the
/// scrollbar's lane, an empty list's note below the top, a row's end inset, a submenu's
/// chevron, the back button's icon and its place, how far a list slides while it appears.
const LIST_TOP: f32 = 2.0;
const LIST_FOOT: f32 = 6.0;
const LANE_W: f32 = 10.0;
const EMPTY_TOP: f32 = 10.0;
const END_INSET: f32 = 10.0;
const SUB_ICON: f32 = 13.0;
const BACK_ICON: f32 = 14.0;
const BACK_X: f32 = 2.0;
const SLIDE: f32 = 4.0;

impl MenuDrawer {
    /// The categories' panel: the filter on top, the categories (or the results) under it.
    pub(in crate::menu_drawer) fn paint_menus(
        &mut self,
        first: Rect,
        pen: &mut ui_components::ds::ScenePen<'_, '_>,
    ) {
        let ui_components::ds::ScenePen { scene, text, icons, ds: ctx } = pen.lend();
        let px = |v: f32| ctx.px(v);
        let p = ctx.palette;
        let pad = px(PAD);
        // The filter.
        let field = Rect::new(
            (first.min_x() + pad, first.min_y() + pad),
            (first.size.width - pad * 2.0, px(FIELD_H)),
        );
        self.field = field;
        let layer = scene.push_layer(Some(first));
        // The drawer's one field: its caret while the drawer is open.
        let placeholder = i18n::t("menu_drawer.filter");
        self.query.paint(
            &mut Pen { layer, text, icons, ds: ctx },
            (field, self.open),
            &placeholder,
        );

        // The list's room, under the field.
        let room = Rect::new(
            (first.min_x(), field.max_y() + px(space::SM)),
            (
                first.size.width,
                (first.max_y() - field.max_y() - px(space::SM) - px(LIST_FOOT)).max(0.0),
            ),
        );
        self.menus_room = room;
        self.menus_scroll.set_viewport(room.size.height);
        let font = ctx.ui_font(type_scale::BODY);
        let row_x = first.min_x() + px(space::SM);
        // The rows' places, from the list's top (content coordinates), then scrolled.
        let filtering = self.nav.filtering();
        let count = if filtering { self.nav.results().len() } else { self.nav.menus().len() };
        let row_h = px(MENU_ROW);
        let content = row_h * count as f32 + px(space::XS);
        // Lit: the result chosen, or the category whose submenu is shown.
        let selected = if filtering { self.nav.selected_result() } else { self.nav.open_menu() };
        // The scroll measured before the rows are placed (their heights are all the same).
        self.menus_scroll.measure(0.0, content);
        // Scrolling, the rows leave the scrollbar its lane.
        let lane = if self.menus_scroll.overflows() { px(LANE_W) } else { 0.0 };
        let row_w = first.size.width - px(space::LG) - lane;
        if self.reveal
            && let Some(i) = selected
        {
            let top = self.menus_scroll.origin(room.min_y()) + px(LIST_TOP) + row_h * i as f32;
            self.menus_scroll.keep_visible(Rect::new((row_x, top), (row_w, row_h)), room);
        }
        let origin = self.menus_scroll.origin(room.min_y()) + px(LIST_TOP);
        let layer = scene.push_layer(Some(room));
        if filtering && count == 0 {
            let empty =
                text.shape_line(&i18n::t("menu_drawer.nothing"), &ctx.ui_font(type_scale::FIELD));
            draw_text(
                layer,
                (
                    &empty,
                    (
                        (first.min_x() + (first.size.width - empty.width) / 2.0).round(),
                        ds::optical_baseline(
                            room.min_y() + px(EMPTY_TOP),
                            row_h,
                            &ctx.ui_font(type_scale::FIELD),
                        ),
                    ),
                    p.text_muted,
                ),
            );
        }
        for i in 0..count {
            let top = origin + row_h * i as f32;
            if top + row_h < room.min_y() || top > room.max_y() {
                continue;
            }
            let row = Rect::new((row_x, top), (row_w, row_h));
            let lit = selected == Some(i);
            let under = match self.under {
                Some(Under::Menu(m)) => !filtering && m == i,
                Some(Under::Result(r)) => filtering && r == i,
                _ => false,
            };
            // The category shown while the keyboard or the mouse is in its submenu: "open"
            // (a neutral fill, an accent mark), the row lit there being the submenu's.
            let open = lit && !filtering && self.nav.focus() == NavFocus::Items;
            if open {
                paint_open_mark(layer, ctx, row);
            } else {
                paint_row_background((layer, ctx), row, (lit, under));
            }
            if filtering {
                let found = self.nav.results()[i];
                self.paint_result(
                    &mut ui_components::ds::Pen { layer, text, icons, ds: ctx },
                    row,
                    (found, lit),
                );
                self.result_rows.push((row, i));
            } else {
                let menu = &self.nav.menus()[i];
                paint_icon((layer, icons, ctx), (menu.icon, row), ((px(ICON), px(ICON_AT)), lit));
                let label = text.shape_line(&menu.title, &font);
                draw_text(
                    layer,
                    (
                        &label,
                        (row.min_x() + px(LABEL_AT), ds::optical_baseline(top, row_h, &font)),
                        p.text,
                    ),
                );
                if let Some(id) = icons.id("chevron-right") {
                    let size = px(SUB_ICON);
                    let at = Rect::new(
                        (
                            (row.max_x() - px(END_INSET) - size).round(),
                            (top + (row_h - size) / 2.0).round(),
                        ),
                        (size, size),
                    );
                    let color = if open {
                        p.accent
                    } else if lit {
                        p.text
                    } else {
                        p.text_muted
                    };
                    draw_icon((layer, icons), (id, at, color));
                }
                self.menu_rows.push((row, i));
            }
        }
        self.menus_bar.paint(
            scene,
            (p, self.scale),
            (room, self.menus_scroll.content(), self.menus_scroll.offset()),
        );
    }

    /// A result: its icon (or its menu's), its path muted (`Code › Folding › `, cut in its
    /// middle when it doesn't fit), then its label; its shortcut on the right.
    pub(in crate::menu_drawer) fn paint_result(
        &mut self,
        pen: &mut ui_components::ds::Pen<'_, '_>,
        row: Rect,
        (found, lit): (crate::menu_nav::Found, bool),
    ) {
        let (layer, text, icons, ctx) = (&mut *pen.layer, &mut *pen.text, pen.icons, &pen.ds);
        let px = |v: f32| ctx.px(v);
        let p = ctx.palette;
        let Some(entry @ MenuEntry::Item { shortcut, icon, .. }) = self.nav.entry(found) else {
            return;
        };
        let Some((path, label)) = self.nav.path(found) else { return };
        let menu = &self.nav.menus()[found.menu];
        // Greyed out when it doesn't apply now; lit, why in its keys' place.
        let disabled = self.nav.disabled(entry);
        let faded = ctx.with_opacity(ctx.opacity * DISABLED);
        let ctx = if disabled.is_some() { &faded } else { ctx };
        let why = disabled.flatten().filter(|_| lit).map(str::to_owned);
        let shortcut = why.or_else(|| shortcut.clone());
        let lit = lit && disabled.is_none();
        paint_icon((layer, icons, ctx), (icon.or(menu.icon), row), ((px(ICON), px(ICON_AT)), lit));
        let font = ctx.ui_font(type_scale::FIELD);
        let key_font = ctx.ui_font(type_scale::SECONDARY);
        let baseline = ds::optical_baseline(row.min_y(), row.size.height, &font);
        let mut right = row.max_x() - px(END_INSET);
        if let Some(key) = shortcut {
            let shaped = text.shape_line(&key, &key_font);
            let x = (right - shaped.width).round();
            draw_text(
                layer,
                (
                    &shaped,
                    (x, ds::optical_baseline(row.min_y(), row.size.height, &key_font)),
                    p.text_muted,
                ),
            );
            right = x - px(space::MD);
        }
        let x = row.min_x() + px(LABEL_AT);
        let room = (right - x).max(0.0);
        let path = format!("{path} › ");
        let path_w = text.shape_line(&path, &font).width;
        let label_w = text.shape_line(&label, &font).width;
        // The label keeps its room first; the path takes what's left (at least a part).
        let path_room =
            if path_w + label_w <= room { path_w } else { (room - label_w).max(room * 0.45) };
        let path = ds::ellipsize_middle(text, (&path, &font), path_room);
        let shaped = text.shape_line(&path, &font);
        let path_w = shaped.width;
        draw_text(layer, (&shaped, (x, baseline), p.text_muted));
        let label = ds::ellipsize(text, (&label, &font), (room - path_w).max(0.0));
        let shaped = text.shape_line(&label, &font);
        draw_text(layer, (&shaped, (x + path_w, baseline), p.text));
    }

    /// The submenu's panel: its title, its rows (icon, label, shortcut on the right — or a
    /// chevron, on a row with a submenu of its own —, separators), laid out at its full
    /// width (`full`) and uncovered as it widens. Where the row whose submenu is open was
    /// drawn (the third panel lines up with it).
    pub(in crate::menu_drawer) fn paint_items(
        &mut self,
        (m, second, full): (usize, Rect, f32),
        pen: &mut ui_components::ds::ScenePen<'_, '_>,
    ) -> Option<Rect> {
        let (scene, text, icons, ctx) = (&mut *pen.scene, &mut *pen.text, pen.icons, &pen.ds);
        let px = |v: f32| ctx.px(v);
        let p = ctx.palette;
        let fade = self.swap.value();
        let ctx = &ctx.with_opacity(fade);
        let menu = self.nav.menus().get(m).cloned()?;
        let pad = px(PAD);
        let inner = Rect::new((second.min_x(), second.min_y()), (full, second.size.height));
        // The title, level with the filter.
        let title_font = ctx.ui_font(type_scale::HEADING_XS).with_weight(Font::SEMIBOLD);
        let head = Rect::new(
            (inner.min_x() + pad, inner.min_y() + pad),
            (inner.size.width - pad * 2.0, px(FIELD_H)),
        );
        let layer = scene.push_layer(Some(second));
        let shaped = text.shape_line(&menu.title, &title_font);
        draw_text(
            layer,
            (
                &shaped,
                (
                    head.min_x() + px(LABEL_AT - PAD + 8.0),
                    ds::optical_baseline(head.min_y(), head.size.height, &title_font),
                ),
                ctx.fade(p.text),
            ),
        );
        let room = Rect::new(
            (second.min_x(), head.max_y() + px(space::SM)),
            (
                second.size.width,
                (second.max_y() - head.max_y() - px(space::SM) - px(LIST_FOOT)).max(0.0),
            ),
        );
        self.items_room = room;
        self.items_scroll.set_viewport(room.size.height);
        let row_x = inner.min_x() + px(space::SM);
        let (tops, content) = row_tops(&menu.entries, ctx);
        self.items_scroll.measure(0.0, content);
        let lane = if self.items_scroll.overflows() { px(LANE_W) } else { 0.0 };
        let row_w = inner.size.width - px(space::LG) - lane;
        let selected = self.nav.selected_item();
        if self.reveal
            && let Some(i) = selected
        {
            let top = self.items_scroll.origin(room.min_y()) + tops[i];
            self.items_scroll.keep_visible(Rect::new((row_x, top), (row_w, px(ITEM_ROW))), room);
        }
        let origin = self.items_scroll.origin(room.min_y());
        let lift = ((1.0 - fade) * px(SLIDE)).round();
        let open = self.sub_last_shown.filter(|(sm, _)| *sm == m).map(|(_, i)| i);
        let in_sub = self.nav.focus() == NavFocus::Sub;
        let layer = scene.push_layer(Some(room));
        let mut anchor = None;
        for (i, entry) in menu.entries.iter().enumerate() {
            let top = origin + tops[i] + lift;
            let row = Rect::new((row_x, top), (row_w, px(ITEM_ROW)));
            if open == Some(i) {
                anchor = Some(row);
            }
            let look = RowLook {
                lit: selected == Some(i),
                under: self.under == Some(Under::Item(i)),
                // Its submenu shown while the keyboard (or the mouse) is in it.
                open: open == Some(i) && in_sub && self.nav.open_sub() == Some(i),
                disabled: self.nav.disabled(entry).map(|why| why.map(str::to_owned)),
            };
            if paint_entry(
                &mut ui_components::ds::Pen { layer, text, icons, ds: ctx },
                (entry, look),
                (row, room),
            ) {
                self.item_rows.push((row, i));
            }
        }
        let bar_room = Rect::new(
            (room.min_x(), room.min_y()),
            (second.size.width.min(full), room.size.height),
        );
        self.items_bar.paint(
            scene,
            (p, self.scale),
            (bar_room, self.items_scroll.content(), self.items_scroll.offset()),
        );
        anchor
    }

    /// The third panel: a row's own submenu (`(category, row)`), at its full width `full`
    /// and uncovered as it widens. Beside the submenu, its title and rows line up with the
    /// row that opened it (`anchor`), moved up as far as they need to fit; over it (a
    /// narrow window), a header back on top: `‹ Code › Folding`.
    pub(in crate::menu_drawer) fn paint_sub(
        &mut self,
        (m, i): (usize, usize),
        (third, full, anchor): (Rect, f32, Option<Rect>),
        pen: &mut ui_components::ds::ScenePen<'_, '_>,
    ) {
        let (scene, text, icons, ctx) = (&mut *pen.scene, &mut *pen.text, pen.icons, &pen.ds);
        let px = |v: f32| ctx.px(v);
        let p = ctx.palette;
        let Some(menu) = self.nav.menus().get(m) else { return };
        let title = menu.title.clone();
        let Some(MenuEntry::Submenu { label, entries, .. }) = menu.entries.get(i).cloned() else {
            self.sub_room = Rect::default();
            return;
        };
        let fade = self.sub_swap.value();
        let layer = scene.push_layer(Some(third));
        if self.narrow {
            // Over the submenu: its own surface.
            layer.quad(Quad::filled(third, p.popup_background));
        } else {
            ds::Divider::down(third.min_x(), (third.min_y(), third.max_y()))
                .fade(ds::Fade::BothEnds)
                .paint((layer, ctx));
        }
        let ctx = &ctx.with_opacity(fade);
        let pad = px(PAD);
        let inner = Rect::new((third.min_x(), third.min_y()), (full, third.size.height));
        let (tops, content) = row_tops(&entries, ctx);
        let head_h = px(FIELD_H);
        let title_font = ctx.ui_font(type_scale::HEADING_XS).with_weight(Font::SEMIBOLD);
        // Where its rows start: under the header (narrow), else level with the row that
        // opened it, as far up as they need to fit (never over the panel's top).
        let highest = inner.min_y() + pad + head_h + px(space::SM);
        let rows_top = match anchor {
            Some(row) if !self.narrow => {
                let lowest = third.max_y() - px(LIST_FOOT) - content;
                (row.min_y() - px(LIST_TOP)).min(lowest).max(highest)
            }
            _ => highest,
        };
        let head = Rect::new(
            (inner.min_x() + pad, rows_top - px(space::SM) - head_h),
            (inner.size.width - pad * 2.0, head_h),
        );
        let x = head.min_x() + px(LABEL_AT - PAD + 8.0);
        let baseline = ds::optical_baseline(head.min_y(), head.size.height, &title_font);
        if self.narrow {
            // ‹ Code › Folding: a click (or ←) back to the submenu.
            self.sub_back = Rect::new(
                (inner.min_x() + px(space::SM), head.min_y()),
                (inner.size.width - px(space::LG), head_h),
            );
            ds::RowHighlight::new(false, self.under == Some(Under::SubBack))
                .hover(ds::HoverFill::Faint(ROW_UNDER))
                .paint(layer, ctx, self.sub_back);
            if let Some(id) = icons.id("chevron-left") {
                let size = px(BACK_ICON);
                let at = Rect::new(
                    (
                        (head.min_x() + px(BACK_X)).round(),
                        (head.min_y() + (head_h - size) / 2.0).round(),
                    ),
                    (size, size),
                );
                draw_icon((layer, icons), (id, at, ctx.fade(p.text_muted)));
            }
            let path = text.shape_line(&format!("{title} › "), &title_font);
            draw_text(layer, (&path, (x, baseline), ctx.fade(p.text_muted)));
            let room = (head.max_x() - x - path.width).max(0.0);
            let label = ds::ellipsize(text, (&label, &title_font), room);
            let shaped = text.shape_line(&label, &title_font);
            draw_text(layer, (&shaped, (x + path.width, baseline), ctx.fade(p.text)));
        } else {
            let shaped = text.shape_line(&label, &title_font);
            draw_text(layer, (&shaped, (x, baseline), ctx.fade(p.text)));
        }
        let room = Rect::new(
            (third.min_x(), rows_top),
            (third.size.width, (third.max_y() - rows_top - px(LIST_FOOT)).max(0.0)),
        );
        self.sub_room = room;
        self.sub_scroll.set_viewport(room.size.height);
        self.sub_scroll.measure(0.0, content);
        let row_x = inner.min_x() + px(space::SM);
        let lane = if self.sub_scroll.overflows() { px(LANE_W) } else { 0.0 };
        let row_w = inner.size.width - px(space::LG) - lane;
        let selected = self.nav.selected_sub_item();
        if self.reveal
            && let Some(j) = selected
        {
            let top = self.sub_scroll.origin(room.min_y()) + tops[j];
            self.sub_scroll.keep_visible(Rect::new((row_x, top), (row_w, px(ITEM_ROW))), room);
        }
        let origin = self.sub_scroll.origin(room.min_y());
        let lift = ((1.0 - fade) * px(SLIDE)).round();
        let layer = scene.push_layer(Some(room));
        for (j, entry) in entries.iter().enumerate() {
            let row = Rect::new((row_x, origin + tops[j] + lift), (row_w, px(ITEM_ROW)));
            let look = RowLook {
                lit: selected == Some(j),
                under: self.under == Some(Under::SubItem(j)),
                open: false,
                disabled: self.nav.disabled(entry).map(|why| why.map(str::to_owned)),
            };
            if paint_entry(
                &mut ui_components::ds::Pen { layer, text, icons, ds: ctx },
                (entry, look),
                (row, room),
            ) {
                self.sub_rows.push((row, j));
            }
        }
        let bar_room =
            Rect::new((room.min_x(), room.min_y()), (third.size.width.min(full), room.size.height));
        self.sub_bar.paint(
            scene,
            (p, self.scale),
            (bar_room, self.sub_scroll.content(), self.sub_scroll.offset()),
        );
    }
}
