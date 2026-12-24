//! The right-click menu, drawn by us (not the system's): the same look on every system,
//! in the theme's colors — icons, labels, shortcuts, separators and submenus (opened on
//! hover, a click or →; ← closes one), with keyboard navigation (↑ ↓, ↵, esc). A click
//! outside closes it.

use crate::ds::space;
use ui_components::Painter;
use ui_components::ds::type_scale;

use icons::Icons;
use kernel::{Point, Rect};
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_kit::{draw_icon, draw_text};

use crate::RowLook;
use crate::anim::Appear;
use crate::ds::{self, Ctx, Elevation, radius};
use crate::palette::Palette;

/// A row of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Item {
        /// What is run (a command id, as the native menus send it).
        id: String,
        label: String,
        /// As the system shows it (`⌘⇧C`, `Ctrl+Shift+C`).
        shortcut: Option<String>,
        icon: Option<&'static str>,
        /// A setting it turns on or off: how it stands, a small switch at the row's end
        /// (in place of a shortcut).
        on: Option<bool>,
        /// Greyed out (never run, never selected), checked (a ✓ at its end), a color dot
        /// in its icon's place.
        look: RowLook,
    },
    /// A row opening more rows beside it.
    Submenu {
        label: String,
        icon: Option<&'static str>,
        entries: Vec<MenuEntry>,
    },
    Separator,
}

impl MenuEntry {
    fn is_row(&self) -> bool {
        !matches!(self, MenuEntry::Separator)
    }

    /// A row the keys and the mouse can stop on (not a separator, not greyed out).
    fn selectable(&self) -> bool {
        match self {
            MenuEntry::Item { look, .. } => !look.disabled,
            MenuEntry::Submenu { .. } => true,
            MenuEntry::Separator => false,
        }
    }
}

/// The rows as they're shown: no empty section anywhere — separators at the start, at the
/// end or after another one dropped, and submenus left without rows dropped (in submenus
/// too), so whoever builds a menu may add a separator before each optional group.
pub fn tidy_menu(entries: Vec<MenuEntry>) -> Vec<MenuEntry> {
    let mut out: Vec<MenuEntry> = Vec::with_capacity(entries.len());
    for entry in entries {
        match entry {
            MenuEntry::Separator => {
                if out.last().is_some_and(MenuEntry::is_row) {
                    out.push(MenuEntry::Separator);
                }
            }
            MenuEntry::Submenu { label, icon, entries } => {
                let entries = tidy_menu(entries);
                if !entries.is_empty() {
                    out.push(MenuEntry::Submenu { label, icon, entries });
                }
            }
            item => out.push(item),
        }
    }
    if matches!(out.last(), Some(MenuEntry::Separator)) {
        out.pop();
    }
    out
}

/// What a click on the menu did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextAction {
    /// Run this item's id (the menu closes).
    Run(String),
    /// Run this setting's id (the menu stays, showing how it stands now).
    Switch(String),
    /// Inside, not on an item (or on a submenu's row: it opens).
    Inside,
    /// Outside: the menu closes.
    Close,
}

/// The widest a row's label is drawn (logical pixels): what's longer is shortened.
const MAX_LABEL_W: f32 = 420.0;

#[derive(Debug, Default)]
pub struct ContextMenu {
    open: bool,
    entries: Vec<MenuEntry>,
    at: Point,
    /// A submenu opens to the left of this x when it doesn't fit on the right (its parent's
    /// left edge).
    flip_at: Option<f32>,
    /// The button it was opened for, on the window's right side: it stands to its left.
    left_of: Option<Rect>,
    selected: Option<usize>,
    viewport: Rect,
    scale: f32,
    panel: Rect,
    /// The rows (from the last paint), with their entry index.
    rows: Vec<(Rect, usize)>,
    appear: Appear,
    /// The open submenu, and the entry it belongs to.
    child: Option<(usize, Box<ContextMenu>)>,
}

impl ContextMenu {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the menu with its top-left corner at `at` (moved to stay in the window).
    /// Its rows are tidied first ([`tidy_menu`]): no empty section is ever shown.
    pub fn open(&mut self, entries: Vec<MenuEntry>, at: Point) {
        let entries = tidy_menu(entries);
        if entries.is_empty() {
            return;
        }
        self.open = true;
        self.entries = entries;
        self.at = at;
        self.left_of = None;
        self.selected = None;
        self.child = None;
        self.appear.start(kernel::anim::look::POPOVER.time);
    }

    /// Opens the menu to the left of `button` (one on the window's right side), `gap` away,
    /// its top on the button's, or its bottom when it doesn't fit below: never over it,
    /// however wide its rows are.
    pub fn open_left_of(&mut self, entries: Vec<MenuEntry>, button: Rect, gap: f32) {
        self.open(entries, Point::new(button.min_x() - gap, button.min_y()));
        self.left_of = Some(button);
    }

    pub fn close(&mut self) {
        self.open = false;
        self.entries = Vec::new();
        self.rows.clear();
        self.child = None;
    }

    pub fn moving(&self) -> bool {
        self.open
            && (self.appear.animating() || self.child.as_ref().is_some_and(|(_, c)| c.moving()))
    }

    pub fn set_viewport(&mut self, viewport: Rect, scale: f32) {
        self.viewport = viewport;
        self.scale = scale;
        if let Some((_, child)) = &mut self.child {
            child.set_viewport(viewport, scale);
        }
    }

    fn rows_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.entries.iter().enumerate().filter(|(_, e)| e.selectable()).map(|(i, _)| i)
    }

    /// The deepest open menu (where the keyboard acts).
    fn deepest(&mut self) -> &mut ContextMenu {
        match self.child {
            Some((_, ref mut child)) => child.deepest(),
            None => self,
        }
    }

    /// Opens entry `i`'s submenu beside its row (from the last paint). `false` if it isn't
    /// one.
    fn open_child(&mut self, i: usize) -> bool {
        if self.child.as_ref().is_some_and(|(at, _)| *at == i) {
            return true;
        }
        let Some(MenuEntry::Submenu { entries, .. }) = self.entries.get(i) else { return false };
        let row = self.rows.iter().find(|(_, e)| *e == i).map(|(r, _)| *r).unwrap_or_default();
        let pad = (5.0 * self.scale).round();
        let mut child = ContextMenu::default();
        child.set_viewport(self.viewport, self.scale);
        child.open(entries.clone(), Point::new(self.panel.max_x() - pad / 2.0, row.min_y() - pad));
        child.flip_at = Some(self.panel.min_x() + pad / 2.0);
        self.child = Some((i, Box::new(child)));
        true
    }

    /// The next / previous row (keyboard), skipping separators.
    pub fn step(&mut self, delta: isize) {
        let menu = self.deepest();
        let rows: Vec<usize> = menu.rows_indices().collect();
        if rows.is_empty() {
            return;
        }
        let at = menu.selected.and_then(|s| rows.iter().position(|&i| i == s));
        let next = match at {
            Some(k) => ui_kit::step_index(k, delta, rows.len()),
            None if delta < 0 => rows.len() - 1,
            None => 0,
        };
        menu.selected = Some(rows[next]);
    }

    /// → opens the selected submenu (its first row selected); ← closes the deepest one.
    pub fn enter_submenu(&mut self, open: bool) -> bool {
        if !open {
            return self.close_deepest_child();
        }
        let parent = self.deepest();
        let Some(i) = parent.selected else { return false };
        if !parent.open_child(i) {
            return false;
        }
        parent.step(1);
        true
    }

    fn close_deepest_child(&mut self) -> bool {
        match &mut self.child {
            Some((_, child)) if child.child.is_some() => child.close_deepest_child(),
            Some(_) => {
                self.child = None;
                true
            }
            None => false,
        }
    }

    /// The selected item's id (Enter); a selected submenu opens instead (`None`).
    /// The keys' current row is a setting's (run, it leaves the menu open).
    pub fn on_switch(&mut self) -> bool {
        let menu = self.deepest();
        menu.selected
            .and_then(|i| menu.entries.get(i))
            .is_some_and(|e| matches!(e, MenuEntry::Item { on: Some(_), .. }))
    }

    /// The settings' rows brought up to date (`state`: how the row's id stands now).
    pub fn refresh_switches(&mut self, state: &dyn Fn(&str) -> Option<bool>) {
        for entry in &mut self.entries {
            if let MenuEntry::Item { id, on: on @ Some(_), .. } = entry
                && let Some(now) = state(id)
            {
                *on = Some(now);
            }
        }
        if let Some((_, child)) = &mut self.child {
            child.refresh_switches(state);
        }
    }

    pub fn confirm(&mut self) -> Option<String> {
        let menu = self.deepest();
        let entry = menu.entries.get(menu.selected?)?.clone();
        match entry {
            MenuEntry::Item { look, .. } if look.disabled => None,
            MenuEntry::Item { id, .. } => Some(id),
            MenuEntry::Submenu { .. } => {
                self.enter_submenu(true);
                None
            }
            MenuEntry::Separator => None,
        }
    }

    pub fn hit(&mut self, p: Point) -> Option<ContextAction> {
        if !self.open {
            return None;
        }
        if let Some((_, child)) = &mut self.child
            && child.contains(p)
        {
            return child.hit(p);
        }
        if !self.panel.contains(p) {
            return Some(ContextAction::Close);
        }
        let entry = self.rows.iter().find(|(r, _)| r.contains(p)).map(|(_, i)| *i);
        Some(match entry.and_then(|i| self.entries.get(i).map(|e| (i, e))) {
            // Greyed out: nothing runs, the menu stays.
            Some((_, MenuEntry::Item { look, .. })) if look.disabled => ContextAction::Inside,
            Some((_, MenuEntry::Item { id, on: Some(_), .. })) => ContextAction::Switch(id.clone()),
            Some((_, MenuEntry::Item { id, .. })) => ContextAction::Run(id.clone()),
            Some((i, MenuEntry::Submenu { .. })) => {
                self.selected = Some(i);
                self.open_child(i);
                ContextAction::Inside
            }
            _ => ContextAction::Inside,
        })
    }

    /// The menu or one of its open submenus is under `p`.
    fn contains(&self, p: Point) -> bool {
        self.panel.contains(p) || self.child.as_ref().is_some_and(|(_, c)| c.contains(p))
    }

    pub fn hover(&mut self, p: Point) -> bool {
        if let Some((_, child)) = &mut self.child
            && child.contains(p)
        {
            return child.hover(p);
        }
        let hover = self.rows.iter().find(|(r, _)| r.contains(p)).map(|(_, i)| *i);
        let Some(i) = hover else { return false };
        // A greyed-out row isn't lit: whatever was stays.
        if self.entries.get(i).is_some_and(|e| !e.selectable()) {
            return false;
        }
        let changed = Some(i) != self.selected;
        self.selected = Some(i);
        if changed {
            // Another row: its submenu opens, any other closes.
            self.child = None;
            if matches!(self.entries.get(i), Some(MenuEntry::Submenu { .. })) {
                self.open_child(i);
            }
        }
        changed
    }

    pub fn over_item(&self, p: Point) -> bool {
        self.rows.iter().any(|(r, _)| r.contains(p))
            || self.child.as_ref().is_some_and(|(_, c)| c.over_item(p))
    }

    pub fn paint(&mut self, painter: Painter<'_>) {
        let Painter { text, scene, palette, icons } = painter;
        self.rows.clear();
        if !self.open {
            return;
        }
        // Appearing: it asks for its own frames while it's drawn.
        if self.appear.animating() {
            scene.want_frame(kernel::time::now(), "context-menu");
        }
        let shown = self.appear.value();
        let ctx = Ctx::new(palette, self.scale).with_opacity(shown);
        let look = MenuLook::of(&ctx);
        let (width, height) = self.measure(text, (&ctx, &look));
        self.panel = self.place((width, height), &ctx);
        let p = self.panel;

        let layer = scene.push_layer(None);
        ds::surface_with(
            (layer, &ctx),
            p,
            ((Elevation::Medium, radius::MD), palette.popup_background),
        );
        let layer = scene.push_layer(Some(p));
        let mut top = p.min_y() + look.pad;
        let open_child = self.child.as_ref().map(|(i, _)| *i);
        // To a screen reader: a menu of its rows (its separators aren't any).
        let total = self.entries.iter().filter(|e| !matches!(e, MenuEntry::Separator)).count();
        let menu =
            move || ui_kit::access::Described::new(ui_kit::access::Role::Menu, "", p).count(total);
        ui_kit::access::group(menu, || {
            let mut index = 0;
            for (i, entry) in self.entries.iter().enumerate() {
                let (label, shortcut, icon, submenu, on, row_look) = match entry {
                    MenuEntry::Separator => {
                        let y = (top + look.separator_h / 2.0).round();
                        ds::Divider::across(
                            (
                                p.min_x() + ctx.px(SEPARATOR_INSET),
                                p.max_x() - ctx.px(SEPARATOR_INSET),
                            ),
                            y,
                        )
                        .paint((layer, &ctx));
                        top += look.separator_h;
                        continue;
                    }
                    MenuEntry::Item { label, shortcut, icon, on, look, .. } => {
                        (label, shortcut.as_deref(), icon, false, *on, *look)
                    }
                    MenuEntry::Submenu { label, icon, .. } => {
                        (label, None, icon, true, None, RowLook::default())
                    }
                };
                let row = Rect::new(
                    (p.min_x() + look.pad, top),
                    (p.size.width - look.pad * 2.0, look.row_h),
                );
                let selected =
                    (self.selected == Some(i) || open_child == Some(i)) && !row_look.disabled;
                let shown = ShownRow {
                    label,
                    shortcut,
                    icon: *icon,
                    submenu,
                    on,
                    look: row_look,
                    selected,
                    open: open_child == Some(i),
                };
                shown.describe(row, index);
                shown.paint((layer, text, icons), (&ctx, &look, palette), row);
                self.rows.push((row, i));
                top += look.row_h;
                index += 1;
            }
        });
        if let Some((_, child)) = &mut self.child {
            child.paint(Painter { text, scene, palette, icons });
        }
    }

    /// The menu's width and height: the widest label and shortcut (a submenu's row has its
    /// chevron there), each row's and separator's height.
    fn measure(&self, text: &mut TextSystem, (ctx, look): (&Ctx, &MenuLook)) -> (f32, f32) {
        let px = |v: f32| ctx.px(v);
        let (font, key_font) = (&look.font, &look.key_font);
        let mut label_w: f32 = 0.0;
        let mut key_w: f32 = 0.0;
        let mut height = look.pad * 2.0;
        for entry in &self.entries {
            match entry {
                MenuEntry::Item { label, shortcut, on, look: row, .. } => {
                    label_w = label_w.max(text.shape_line(label, font).width.min(look.max_label));
                    if on.is_some() {
                        key_w = key_w.max(px(ds::SMALL_SWITCH_W));
                    } else if let Some(key) = shortcut {
                        key_w = key_w.max(text.shape_line(key, key_font).width);
                    }
                    if row.checked {
                        key_w = key_w.max(px(CHECK_ICON));
                    }
                    height += look.row_h;
                }
                MenuEntry::Submenu { label, .. } => {
                    label_w = label_w.max(text.shape_line(label, font).width.min(look.max_label));
                    key_w = key_w.max(px(SUBMENU_KEY_W));
                    height += look.row_h;
                }
                MenuEntry::Separator => height += look.separator_h,
            }
        }
        let gap = if key_w > 0.0 { px(KEY_GAP) } else { 0.0 };
        let width = (look.icon_w + label_w + gap + key_w + px(MENU_EXTRA) + look.pad * 2.0)
            .clamp(px(MENU_MIN_W), self.viewport.size.width - px(space::LG));
        (width, height)
    }

    /// Where the menu stands: at the pointer (or left of its button), kept in the window; a
    /// submenu without room on its parent's right on its left, above the pointer when it
    /// doesn't fit below.
    fn place(&self, (width, height): (f32, f32), ctx: &Ctx) -> Rect {
        let px = |v: f32| ctx.px(v);
        let v = self.viewport;
        let mut x = if self.left_of.is_some() { self.at.x - width } else { self.at.x };
        if let Some(left) = self.flip_at
            && x + width > v.max_x() - px(space::SM)
        {
            x = left - width;
        }
        let x = x.min(v.max_x() - width - px(space::SM)).max(v.min_x() + px(space::SM));
        let y = if self.at.y + height > v.max_y() - px(space::SM) {
            if let Some(button) = self.left_of {
                (button.max_y() - height).max(v.min_y() + px(space::SM))
            } else if self.flip_at.is_some() {
                (v.max_y() - px(space::SM) - height).max(v.min_y() + px(space::SM))
            } else {
                (self.at.y - height).max(v.min_y() + px(space::SM))
            }
        } else {
            self.at.y
        };
        Rect::new((x.round(), y.round()), (width.round(), height.round()))
    }
}

/// The menu's fonts and sizes at its scale.
struct MenuLook {
    font: Font,
    key_font: Font,
    row_h: f32,
    separator_h: f32,
    pad: f32,
    icon_w: f32,
    max_label: f32,
}

impl MenuLook {
    fn of(ctx: &Ctx) -> Self {
        let px = |v: f32| ctx.px(v);
        Self {
            font: ctx.ui_font(type_scale::FIELD),
            key_font: ctx.ui_font(type_scale::SECONDARY),
            row_h: px(ROW_H),
            separator_h: px(SEPARATOR_H),
            pad: px(MENU_PAD),
            icon_w: px(ICON_COLUMN),
            max_label: px(MAX_LABEL_W),
        }
    }
}

/// A row as it's drawn: its texts, its icon, what it ends with, how it stands.
struct ShownRow<'a> {
    label: &'a str,
    shortcut: Option<&'a str>,
    icon: Option<&'static str>,
    submenu: bool,
    on: Option<bool>,
    look: RowLook,
    selected: bool,
    /// A submenu's row whose submenu is open.
    open: bool,
}

impl ShownRow<'_> {
    /// A menu's row to a screen reader: its whole label, its keys, greyed out, checked or
    /// on, a submenu's open or not (its texts drawn in it are its own).
    fn describe(&self, row: Rect, index: usize) {
        ui_kit::access::node(|| {
            use ui_kit::access::{Described, Role};
            let mut node = Described::new(Role::MenuItem, self.label, row)
                .index(index)
                .disabled(self.look.disabled)
                .focused(self.selected);
            node.state.checked = self.on.or(self.look.checked.then_some(true));
            // Its keys said with it, not read after it as a text of their own.
            node.shortcut = self.shortcut.map(std::sync::Arc::from);
            if self.submenu {
                node.state.expanded = Some(self.open);
            }
            node
        });
    }

    /// The row: its highlight, its color dot or icon, its label, then its switch, keys or ✓,
    /// a submenu's chevron.
    fn paint(
        &self,
        (layer, text, icons): (&mut Layer, &mut TextSystem, &Icons),
        (ctx, look, palette): (&Ctx, &MenuLook, &Palette),
        row: Rect,
    ) {
        let px = |v: f32| ctx.px(v);
        let (top, row_h) = (row.min_y(), look.row_h);
        let selected = self.selected;
        let row_look = self.look;
        // A greyed-out row: its icon, label and keys faded.
        let dim = |c: kernel::Rgba| if row_look.disabled { c.with_alpha(c.a * 0.45) } else { c };
        let (label_ink, icon_ink) = row_ink(row_look, selected, palette);
        ds::RowHighlight::new(selected, false)
            .selected_alpha(ROW_LIT)
            .radius(radius::SM)
            .paint(layer, ctx, row);
        if let Some(rgb) = row_look.swatch {
            // A label's color: a dot in the icon's place.
            let size = px(SWATCH);
            let dot = Rect::new(
                (row.min_x() + px(SWATCH_X), (top + (row_h - size) / 2.0).round()),
                (size, size),
            );
            layer.quad(Quad::filled(dot, ctx.fade(dim(kernel::Rgba::rgb(rgb)))).rounded(size));
        } else if let Some(id) = self.icon.and_then(|name| icons.id(name)) {
            let size = px(ROW_ICON);
            draw_icon(
                (layer, icons),
                (
                    id,
                    Rect::new(
                        (row.min_x() + px(ROW_ICON_X), (top + (row_h - size) / 2.0).round()),
                        (size, size),
                    ),
                    ctx.fade(dim(icon_ink)),
                ),
            );
        }
        // A file's long name keeps its start, its end and its extension.
        let fitted = ds::ellipsize_file(text, (self.label, &look.font), look.max_label);
        let shaped = text.shape_line(&fitted, &look.font);
        draw_text(
            layer,
            (
                &shaped,
                (row.min_x() + look.icon_w, ds::optical_baseline(top, row_h, &look.font)),
                ctx.fade(dim(label_ink)),
            ),
        );
        self.paint_end((layer, text, icons), (ctx, look, palette), row);
    }

    /// What the row ends with: a setting's switch, its keys or a ✓ for the choice made, and
    /// a submenu's chevron.
    fn paint_end(
        &self,
        (layer, text, icons): (&mut Layer, &mut TextSystem, &Icons),
        (ctx, look, palette): (&Ctx, &MenuLook, &Palette),
        row: Rect,
    ) {
        let px = |v: f32| ctx.px(v);
        let (top, row_h) = (row.min_y(), look.row_h);
        let dim = |c: kernel::Rgba| if self.look.disabled { c.with_alpha(c.a * 0.45) } else { c };
        if let Some(on) = self.on {
            let x = (row.max_x() - px(END_INSET) - px(ds::SMALL_SWITCH_W)).round();
            ds::small_switch((layer, ctx), (x, top + row_h / 2.0), on);
        } else if let Some(key) = self.shortcut {
            let shaped = text.shape_line(key, &look.key_font);
            draw_text(
                layer,
                (
                    &shaped,
                    (
                        (row.max_x() - px(END_INSET) - shaped.width).round(),
                        ds::optical_baseline(top, row_h, &look.key_font),
                    ),
                    ctx.fade(dim(palette.text_muted)),
                ),
            );
        } else if self.look.checked
            && let Some(id) = icons.id("check")
        {
            // The choice made: a ✓ at the row's end.
            let size = px(CHECK_ICON);
            draw_icon(
                (layer, icons),
                (
                    id,
                    Rect::new(
                        (
                            (row.max_x() - px(CHECK_X) - size).round(),
                            (top + (row_h - size) / 2.0).round(),
                        ),
                        (size, size),
                    ),
                    ctx.fade(dim(palette.text)),
                ),
            );
        }
        if self.submenu
            && let Some(id) = icons.id("chevron-right")
        {
            let size = px(CHEVRON);
            draw_icon(
                (layer, icons),
                (
                    id,
                    Rect::new(
                        (
                            (row.max_x() - px(space::SM) - size).round(),
                            (top + (row_h - size) / 2.0).round(),
                        ),
                        (size, size),
                    ),
                    ctx.fade(if self.selected { palette.text } else { palette.text_muted }),
                ),
            );
        }
    }
}

/// The colors of a row's label and icon: a dangerous one's both in the danger color, else
/// the text's and a muted icon (in the accent while selected).
fn row_ink(look: RowLook, selected: bool, palette: &Palette) -> (kernel::Rgba, kernel::Rgba) {
    if look.danger {
        return (palette.danger, palette.danger);
    }
    (palette.text, if selected { palette.accent } else { palette.text_muted })
}

/// The row under the mouse or the keys (the accent's alpha).
const ROW_LIT: f32 = 0.14;
/// The context menu (logical pixels): a row, a separator's height and inset, the menu's
/// inset, the icons' column, its least width, what else its width takes, the gap before the
/// keys, a submenu's chevron's room; a row's icon (its side, from the left), a label's color
/// swatch (its side, from the left), its end (its inset, the ✓'s side and place, the
/// chevron's side).
const ROW_H: f32 = 30.0;
const SEPARATOR_H: f32 = 9.0;
const SEPARATOR_INSET: f32 = 10.0;
const MENU_PAD: f32 = 5.0;
const ICON_COLUMN: f32 = 30.0;
const MENU_MIN_W: f32 = 180.0;
const MENU_EXTRA: f32 = 14.0;
const KEY_GAP: f32 = 28.0;
const SUBMENU_KEY_W: f32 = 12.0;
const ROW_ICON: f32 = 15.0;
const ROW_ICON_X: f32 = 9.0;
const SWATCH: f32 = 12.0;
const SWATCH_X: f32 = 10.5;
const END_INSET: f32 = 10.0;
const CHECK_ICON: f32 = 14.0;
const CHECK_X: f32 = 9.0;
const CHEVRON: f32 = 13.0;

#[cfg(test)]
#[path = "../tests/unit/context_menu.rs"]
mod tests;
