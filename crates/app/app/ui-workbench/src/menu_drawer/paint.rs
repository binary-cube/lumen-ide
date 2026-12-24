//! Painting the drawer: its panels (the menus, a menu's items, a submenu), the search's results,
//! the footer, each row.

mod lists;
use super::*;
use crate::ds::space;
use ui_components::Painter;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::ds::type_scale;

impl MenuDrawer {
    pub fn paint(&mut self, painter: Painter<'_>) {
        let Painter { text, scene, palette, icons } = painter;
        let Some(shown) = self.follow(scene) else { return };
        let ctx = Ctx::new(palette, self.scale);
        let px = |v: f32| ctx.px(v);
        let a = self.area;
        // The backdrop: the window behind set back (the theme's style; more in a dark
        // theme), fading with the slide — the window's own buttons (Windows) too, under it
        // like the rest (they still take their clicks).
        let back = scene.push_layer(Some(a));
        ds::backdrop_faded((back, &ctx), (a, None), (BackdropRole::Drawer, shown));
        let Panels { panel, width, items_w, items_full, sub_full, first, second, third } =
            self.place_panels(shown, &ctx);
        let layer = scene.push_layer(Some(a));
        self.paint_glass(layer, (panel, shown), &ctx);

        // The footer, across both panels.
        let hints = self.footer_hints();
        let hints: Vec<KeyHint<'_>> =
            hints.iter().map(|(keys, action)| (keys.as_slice(), action.as_str())).collect();
        let room = width - px(PAD) * 2.0;
        let style = palette.key_hints(self.scale);
        let fit = ui_kit::fitting_key_hints((text, &hints), (&style, room));
        let footer = KeyFooter { panel, height: px(FOOTER_H), pad: px(PAD), radius: 0.0 };
        paint_key_footer(&mut ScenePen { scene, text, icons, ds: &ctx }, (footer, room), fit);

        self.paint_menus(first, &mut ui_components::ds::ScenePen { scene, text, icons, ds: &ctx });
        let mut anchor = None;
        if items_w > 0.0 {
            let layer = scene.push_layer(Some(second));
            ds::Divider::down(second.min_x(), (second.min_y(), second.max_y()))
                .fade(ds::Fade::BothEnds)
                .paint((layer, &ctx));
            if let Some(m) = self.last_shown {
                anchor = self.paint_items(
                    (m, second, items_full),
                    &mut ui_components::ds::ScenePen { scene, text, icons, ds: &ctx },
                );
            }
        } else {
            self.items_room = Rect::default();
        }
        self.sub_back = Rect::default();
        match self.sub_last_shown {
            Some((m, i)) if third.size.width > 0.0 => {
                self.paint_sub(
                    (m, i),
                    (third, sub_full, anchor),
                    &mut ui_components::ds::ScenePen { scene, text, icons, ds: &ctx },
                );
            }
            _ => self.sub_room = Rect::default(),
        }
        self.paint_button(&mut ScenePen { scene, text, icons, ds: &ctx });
        self.reveal = false;
    }

    /// The drawer's state followed before it's drawn: the menus the mouse rested on shown,
    /// its rows let go, its panels widening or swapping (asking for its frames while it
    /// moves). How far it's shown; `None`: hidden, nothing to draw.
    fn follow(&mut self, scene: &mut render_api::Scene) -> Option<f32> {
        self.sync_query();
        // The category the mouse rested on, its time come.
        if let Some(m) = self.intent.due(kernel::time::now())
            && self.under == Some(Under::Menu(m))
        {
            self.nav.show_menu(m);
        }
        if let Some(i) = self.sub_intent.due(kernel::time::now())
            && self.under == Some(Under::Item(i))
        {
            self.nav.show_sub(i);
        }
        self.menu_rows.clear();
        self.item_rows.clear();
        self.sub_rows.clear();
        self.result_rows.clear();
        let shown = self.shown.value();
        if shown <= 0.0 && !self.open {
            self.panel = Rect::default();
            self.items_panel = Rect::default();
            self.sub_panel = Rect::default();
            return None;
        }
        let open_menu = self.nav.open_menu();
        self.widen.retarget(if open_menu.is_some() && self.open { 1.0 } else { 0.0 });
        if open_menu != self.painted {
            if open_menu.is_some() && self.painted.is_some() {
                self.swap.start(SWAP);
            }
            self.painted = open_menu;
            self.items_scroll.reset();
        }
        if open_menu.is_some() {
            self.last_shown = open_menu;
        }
        let open_sub = open_menu.zip(self.nav.open_sub());
        self.widen_sub.retarget(if open_sub.is_some() && self.open { 1.0 } else { 0.0 });
        if open_sub != self.sub_painted {
            if open_sub.is_some() && self.sub_painted.is_some() {
                self.sub_swap.start(SWAP);
            }
            self.sub_painted = open_sub;
            self.sub_scroll.reset();
        }
        // Sliding in or out, widening, a page swapping (started just now too): it asks for its
        // own frames while it's drawn.
        if self.moving() {
            scene.want_frame(kernel::time::now(), "menu-drawer");
        }
        if open_sub.is_some() {
            self.sub_last_shown = open_sub;
        }
        Some(shown)
    }

    /// The panels: the categories' and (widening) the submenu's, as one square surface
    /// flush with the window's left, top and bottom edges, sliding in (kept as `panel`,
    /// `items_panel`, `sub_panel`); their parts under the header row.
    fn place_panels(&mut self, shown: f32, ctx: &Ctx<'_>) -> Panels {
        let px = |v: f32| ctx.px(v);
        let a = self.area;
        let menus_w = px(MENUS_W).min(a.size.width - px(space::XL)).max(0.0);
        let items_full = px(ITEMS_W).min(a.size.width - menus_w - px(space::XL)).max(0.0);
        let widen = self.widen.value();
        let items_w = (items_full * widen).round();
        // A row's own submenu beside the submenu; where three don't fit, over it.
        self.narrow = a.size.width < menus_w + items_full + px(SUB_W) + px(space::XL);
        let sub_full = if self.narrow { items_full } else { px(SUB_W) };
        let sub_w = (sub_full * self.widen_sub.value()).round().min(sub_full);
        let width = menus_w + items_w + if self.narrow { 0.0 } else { sub_w };
        let travel = width + px(TRAVEL_EXTRA);
        let x0 = (a.min_x() - travel * (1.0 - shown)).round();
        let panel = Rect::new((x0, a.min_y()), (width, a.size.height));
        self.panel = Rect::new(
            (x0.max(a.min_x()), a.min_y()),
            ((panel.max_x() - x0.max(a.min_x())).max(0.0), a.size.height),
        );
        // Under the header row (the bar's height: its menu button, macOS' window buttons).
        let body_top = panel.min_y() + self.bar_h;
        let first = Rect::new(
            (panel.min_x(), body_top),
            (menus_w, (panel.max_y() - px(FOOTER_H) - body_top).max(0.0)),
        );
        let second = Rect::new((first.max_x(), body_top), (items_w, first.size.height));
        self.items_panel = if items_w > 0.0 { second } else { Rect::default() };
        let third_x = if self.narrow { second.min_x() } else { second.max_x() };
        let third_w = if self.narrow { sub_w.min(items_w) } else { sub_w };
        let third = Rect::new((third_x, body_top), (third_w, first.size.height));
        self.sub_panel = if third.size.width > 0.0 { third } else { Rect::default() };
        Panels { panel, width, items_w, items_full, sub_full, first, second, third }
    }

    /// The panel's ground: no shadow, a border line on its right edge.
    fn paint_glass(&self, layer: &mut Layer, (panel, shown): (Rect, f32), ctx: &Ctx<'_>) {
        let palette = ctx.palette;
        // The panel's glass (the theme's `[floating]`, the user's over it): its color slightly
        // translucent over a blurred copy of what's under it. The backdrop's own glass under
        // it already blurs that (as much or more): nothing more to make. Otherwise its own
        // blur, once it has slid in (made once there, kept while nothing under it changes;
        // while it slides, opaque). Simple, or nothing blurred under it: opaque, as always.
        let glass = palette.floating;
        let scale = self.scale;
        let backdrop_blurs = palette
            .backdrop
            .blur_radius(scale)
            .is_some_and(|b| glass.blur_radius(scale).is_some_and(|g| b >= g));
        let settled = shown >= 1.0 && !self.shown.animating();
        let own_blur = glass.blur_radius(scale).filter(|_| !backdrop_blurs && settled);
        let frosted = glass.is_glass() && (backdrop_blurs || own_blur.is_some());
        if let Some(radius) = own_blur {
            layer.backdrop_blur(panel, radius, 1.0);
        }
        let fill =
            if frosted { glass.fill(palette.popup_background) } else { palette.popup_background };
        layer.quad(Quad::filled(panel, fill));
        let line = ctx.line();
        if frosted {
            // A faint lighter inner edge: the glass's rim.
            layer.quad(Quad::filled(
                Rect::new((panel.max_x() - 2.0 * line, panel.min_y()), (line, panel.size.height)),
                palette.text.with_alpha(GLASS_EDGE),
            ));
        }
        crate::ds::Divider::down(panel.max_x() - line, (panel.min_y(), panel.max_y()))
            .paint((layer, ctx));
    }

    /// The menu button where the bar has it, lit (the drawer is its menu): it stays put
    /// while the drawer slides in and out under it.
    pub(super) fn paint_button(&self, pen: &mut ScenePen<'_, '_>) {
        let (icons, ctx) = (pen.icons, pen.ds);
        let b = self.button;
        if b.size.width <= 0.0 {
            return;
        }
        let layer = pen.scene.push_layer(Some(self.area));
        // The bar's own menu button, lit as far as the drawer is out.
        let lit = if self.open { 1.0 } else { self.shown.value() };
        let spec = ui_components::ds::ButtonSpec::new(ui_components::ds::ButtonKind::Ghost)
            .icon("menu")
            .rest_tone(ui_components::ds::Tone::Neutral)
            .hover_amount(lit);
        ui_components::ds::button(&mut Pen { layer, text: pen.text, icons, ds: ctx }, b, spec);
    }

    /// The keys that work now: on the categories, in a submenu, on the filter's results.
    pub(super) fn footer_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        let t = i18n::t;
        let mut hints = vec![(vec!["↑", "↓"], t("menu_drawer.hint_move"))];
        match self.nav.focus() {
            NavFocus::Menus => {
                hints.push((vec!["→"], t("menu_drawer.hint_open")));
                hints.push((vec!["esc"], t("menu_drawer.hint_close")));
            }
            NavFocus::Items => {
                // On a row with a submenu of its own: → opens it.
                match self.nav.selected_item() {
                    Some(i) if self.nav.item_is_submenu(i) => {
                        hints.push((vec!["→"], t("menu_drawer.hint_open")));
                    }
                    _ if self.nav.selected_disabled() => {}
                    _ => hints.push((vec!["↵"], t("menu_drawer.hint_run"))),
                }
                hints.push((vec!["←"], t("menu_drawer.hint_back")));
                hints.push((vec!["esc"], t("menu_drawer.hint_close")));
            }
            NavFocus::Sub => {
                if !self.nav.selected_disabled() {
                    hints.push((vec!["↵"], t("menu_drawer.hint_run")));
                }
                hints.push((vec!["←"], t("menu_drawer.hint_back")));
                hints.push((vec!["esc"], t("menu_drawer.hint_close")));
            }
            NavFocus::Results => {
                if !self.nav.selected_disabled() {
                    hints.push((vec!["↵"], t("menu_drawer.hint_run")));
                }
                hints.push((vec!["esc"], t("menu_drawer.hint_clear")));
            }
        }
        hints
    }
}

/// How a submenu's row is lit: the keyboard's, the mouse's, its own submenu open; greyed
/// out when it doesn't apply now (with why, told while it's lit or under the mouse).
#[derive(Debug, Clone)]
struct RowLook {
    lit: bool,
    under: bool,
    open: bool,
    disabled: Option<Option<String>>,
}

/// Each row's top from the list's top (separators are shorter), and the list's height.
fn row_tops(entries: &[MenuEntry], ctx: &Ctx<'_>) -> (Vec<f32>, f32) {
    let (row_h, sep_h) = (ctx.px(ITEM_ROW), ctx.px(SEPARATOR));
    let mut tops = Vec::with_capacity(entries.len());
    let mut y = ctx.px(LIST_TOP);
    for entry in entries {
        tops.push(y);
        y += if matches!(entry, MenuEntry::Separator) { sep_h } else { row_h };
    }
    (tops, y + ctx.px(LIST_TOP))
}

/// A submenu's row in `row` (a separator in its upper part), if it's in sight in `room`:
/// its background, icon, label and shortcut — or a chevron, a row with a submenu of its
/// own. `true` if it's a row the mouse can be over (drawn, not a separator).
fn paint_entry(
    pen: &mut ui_components::ds::Pen<'_, '_>,
    (entry, look): (&MenuEntry, RowLook),
    (row, room): (Rect, Rect),
) -> bool {
    let (layer, text, icons, ctx) = (&mut *pen.layer, &mut *pen.text, pen.icons, &pen.ds);
    let px = |v: f32| ctx.px(v);
    let p = ctx.palette;
    let (top, row_h) = (row.min_y(), row.size.height);
    let h = if matches!(entry, MenuEntry::Separator) { px(SEPARATOR) } else { row_h };
    if top + h < room.min_y() || top > room.max_y() {
        return false;
    }
    let (label, shortcut, icon, submenu) = match entry {
        MenuEntry::Separator => {
            let y = (top + px(SEPARATOR) / 2.0).round();
            ds::Divider::across((row.min_x() + px(END_INSET), row.max_x() - px(END_INSET)), y)
                .paint((layer, ctx));
            return false;
        }
        MenuEntry::Item { label, shortcut, icon, .. } => (label, shortcut.as_deref(), *icon, false),
        MenuEntry::Submenu { label, icon, .. } => (label, None, *icon, true),
    };
    if look.open {
        paint_open_mark(layer, ctx, row);
    } else {
        paint_row_background((layer, ctx), row, (look.lit, look.under));
    }
    // Greyed out: its icon, label and keys faded, never in the accent; lit or under the
    // mouse, why it doesn't apply in its keys' place.
    let faded = ctx.with_opacity(ctx.opacity * DISABLED);
    let disabled = look.disabled.is_some();
    let ctx = if disabled { &faded } else { ctx };
    let why = look.disabled.flatten().filter(|_| look.lit || look.under);
    let lit = look.lit && !look.open && !disabled;
    paint_icon((layer, icons, ctx), (icon, row), ((px(ICON), px(ICON_AT)), lit));
    let font = ctx.ui_font(type_scale::FIELD);
    let key_font = ctx.ui_font(type_scale::SECONDARY);
    let mut right = row.max_x() - px(END_INSET);
    if submenu {
        if let Some(id) = icons.id("chevron-right") {
            let size = px(CHEVRON);
            let at = Rect::new(
                ((right - size).round(), (top + (row_h - size) / 2.0).round()),
                (size, size),
            );
            let color = if look.open {
                p.accent
            } else if look.lit {
                p.text
            } else {
                p.text_muted
            };
            draw_icon((layer, icons), (id, at, ctx.fade(color)));
            right = at.min_x() - px(END_INSET);
        }
    } else {
        // A setting it turns on or off: how it stands at the end (as the context menus
        // show it), its keys before it.
        if let (MenuEntry::Item { on: Some(on), .. }, None) = (entry, &why) {
            let x = (right - px(ds::SMALL_SWITCH_W)).round();
            ds::small_switch((layer, ctx), (x, top + row_h / 2.0), *on);
            right = x - px(KEY_GAP);
        }
        if let Some(key) = why.as_deref().or(shortcut) {
            let room = (row.size.width * 0.55).max(0.0);
            let key = ds::ellipsize(text, (key, &key_font), room);
            let shaped = text.shape_line(&key, &key_font);
            let x = (right - shaped.width).round();
            draw_text(
                layer,
                (&shaped, (x, ds::optical_baseline(top, row_h, &key_font)), ctx.fade(p.text_muted)),
            );
            right = x - px(KEY_GAP);
        }
    }
    let x = row.min_x() + px(LABEL_AT);
    let label = ds::ellipsize(text, (label, &font), (right - x).max(0.0));
    let shaped = text.shape_line(&label, &font);
    draw_text(layer, (&shaped, (x, ds::optical_baseline(top, row_h, &font)), ctx.fade(p.text)));
    true
}

/// A row's background as the list modals light theirs: the keyboard's (or the open
/// category's) in the accent, the mouse's faintly.
fn paint_row_background(
    (layer, ctx): (&mut Layer, &Ctx<'_>),
    row: Rect,
    (lit, under): (bool, bool),
) {
    ds::RowHighlight::new(lit, under)
        .selected_alpha(ROW_LIT)
        .hover(ds::HoverFill::Faint(ROW_UNDER))
        .paint(layer, ctx, row);
}

/// A row lit (the accent's alpha), under the mouse (the text's), and the open category's
/// (the text's).
const ROW_LIT: f32 = 0.12;
const ROW_UNDER: f32 = 0.05;
const ROW_OPEN: f32 = 0.07;
/// The drawer's panels (logical pixels): how far past their width they travel while they
/// slide, above the first row and below the last, a row's end inset, a submenu's chevron,
/// the gap before a key, the open row's mark (its width, from the left); the glass's edge (of
/// the text's color).
const TRAVEL_EXTRA: f32 = 48.0;
const LIST_TOP: f32 = 2.0;
const END_INSET: f32 = 10.0;
const CHEVRON: f32 = 13.0;
const KEY_GAP: f32 = 14.0;
const OPEN_MARK_W: f32 = 3.0;
const OPEN_MARK_X: f32 = 2.0;
const GLASS_EDGE: f32 = 0.06;

/// A row's icon (`size`, at `inset` from its left edge), in the accent when lit.
fn paint_icon(
    (layer, icons, ctx): (&mut Layer, &Icons, &Ctx<'_>),
    (name, row): (Option<&'static str>, Rect),
    ((size, inset), lit): ((f32, f32), bool),
) {
    let Some(id) = name.and_then(|n| icons.id(n)) else { return };
    let p = ctx.palette;
    let at = Rect::new(
        (row.min_x() + inset, (row.min_y() + (row.size.height - size) / 2.0).round()),
        (size, size),
    );
    draw_icon((layer, icons), (id, at, ctx.fade(if lit { p.accent } else { p.text_muted })));
}

/// The open category's row: a neutral fill and an accent mark on its left.
fn paint_open_mark(layer: &mut Layer, ctx: &Ctx<'_>, row: Rect) {
    let p = ctx.palette;
    ds::RowHighlight::new(false, true).hover(ds::HoverFill::Faint(ROW_OPEN)).paint(layer, ctx, row);
    let (w, h) = (ctx.px(OPEN_MARK_W), (row.size.height * 0.5).round());
    let mark = Rect::new(
        (row.min_x() + ctx.px(OPEN_MARK_X), (row.min_y() + (row.size.height - h) / 2.0).round()),
        (w, h),
    );
    layer.quad(Quad::filled(mark, ctx.fade(p.accent)).rounded(w / 2.0));
}

/// Where the drawer's panels stand: the whole surface and its width, the submenu's width as
/// it widens and in full, a row's submenu's in full, and the three columns under the header.
struct Panels {
    panel: Rect,
    width: f32,
    items_w: f32,
    items_full: f32,
    sub_full: f32,
    first: Rect,
    second: Rect,
    third: Rect,
}
