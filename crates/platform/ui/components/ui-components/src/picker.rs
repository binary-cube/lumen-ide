//! A list to choose one from, opened over a field (a dropdown's): a search field on top
//! (typing filters by name and detail), the rows — an avatar of initials in a tint of its
//! own (or an icon), the name, a muted detail —, a check on the chosen one, `↵` on the one
//! under the keys, a scrollbar when they don't all fit, the keys at the bottom. Below the
//! field, or above when there's more room there. Its colors are the theme's.
//!
//! It keeps what's typed, the highlighted row and the scroll; the view keeps it open, sends
//! it the keys, the text, the clicks and the wheel while it is, and paints it last (it
//! draws in layers of its own, over everything).
//!
//! How a row's content is drawn is injected ([`PickerRows`]): [`ItemRows`] by default (an
//! avatar, the name, the detail in a column of its own), [`TableRows`] for columns under a
//! header that stays while the rows scroll. The list keeps what's common: the search, the
//! row's background, `↵` and the check (their room kept: nothing moves), the scroll.

mod input;
mod paint;
mod process_wide;
use crate::ds::Pen;
use crate::ds::type_scale;
use kernel::{Point, Rect};
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_kit::{draw_text, paint_key_hints};

use crate::control::{Control, Press};
use crate::ds::{self, Ctx, Elevation, radius};
use crate::scrollbar::EdgeScrollbar;
use crate::search_field::SearchField;
use crate::{KeyReach, ViewerKey};

/// A row.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PickerItem {
    pub label: String,
    /// Muted, after the name (an id, an address).
    pub detail: String,
    /// An avatar of the name's initials (else `icon`, else nothing).
    pub avatar: bool,
    pub icon: Option<&'static str>,
    /// The table's cells after the first column (the name's): see [`TableRows`].
    pub cells: Vec<String>,
    /// The label's characters matched by what was typed (byte positions, in order): drawn
    /// in the accent by the rows that show them ([`PathRows`]).
    pub marks: Vec<usize>,
}

impl PickerItem {
    /// A row with an avatar.
    pub fn person(label: impl Into<String>, detail: impl Into<String>) -> Self {
        Self { label: label.into(), detail: detail.into(), avatar: true, ..Self::default() }
    }

    #[must_use]
    pub fn with_cells(mut self, cells: Vec<String>) -> Self {
        self.cells = cells;
        self
    }
}

/// What a row's content is drawn with.
#[allow(missing_debug_implementations)]
pub struct RowPaint<'a, 'c> {
    pub layer: &'a mut Layer,
    pub text: &'a mut TextSystem,
    pub icons: &'a icons::Icons,
    pub ctx: &'a Ctx<'c>,
}

/// How a picker draws its rows' content (and a header over them): injected by the view
/// that opens it ([`Picker::open_with`]).
pub trait PickerRows: std::fmt::Debug + Send {
    /// A header over the rows, fixed while they scroll (logical pixels; 0: none).
    fn header_height(&self) -> f32 {
        0.0
    }
    /// Made ready for `items` in a list `width` wide (physical pixels): the columns'
    /// places, once (not per row, not per frame).
    fn prepare(&mut self, tools: (&mut TextSystem, &Ctx<'_>), items: &[PickerItem], width: f32);
    fn paint_header(&self, _p: &mut RowPaint<'_, '_>, _area: Rect) {}
    /// Item's content in `content` (its row but the room kept for `↵` and the check).
    fn paint_row(&self, p: &mut RowPaint<'_, '_>, item: &PickerItem, content: Rect);
    /// What a row's tooltip says (`None`: none).
    fn tooltip(&self, _item: &PickerItem) -> Option<String> {
        None
    }
    /// Whether the list widens past its field for these rows (their names read whole).
    /// Rows that fit any width (a path shortened, told whole in its tooltip) keep the
    /// field's width: the list never grows and shrinks as its rows change while typing.
    fn widens(&self) -> bool {
        true
    }
}

/// Rows of paths (folders, files): the name first, the characters typed lit in the accent;
/// its folder after it, muted, cut in the middle when it doesn't fit; the whole path in the
/// tooltip. Nothing allocated as they're drawn.
#[derive(Debug, Default)]
pub struct PathRows;

/// The room between a path's name and its folder (logical pixels).
const PATH_GAP: f32 = 10.0;

impl PickerRows for PathRows {
    fn prepare(&mut self, (_, _): (&mut TextSystem, &Ctx<'_>), _: &[PickerItem], _: f32) {}

    /// Its paths shorten to the field's width (told whole in the tooltip).
    fn widens(&self) -> bool {
        false
    }

    fn paint_row(&self, p: &mut RowPaint<'_, '_>, item: &PickerItem, content: Rect) {
        let (ctx, pal) = (p.ctx, p.ctx.palette);
        let px = |v: f32| ctx.px(v);
        let mid = content.min_y() + content.size.height / 2.0;
        let mut x = content.min_x();
        if let Some(id) = item.icon.and_then(|i| p.icons.id(i)) {
            let (s, is) = (px(20.0), px(14.0));
            let at = Rect::new((x + (s - is) / 2.0, (mid - is / 2.0).round()), (is, is));
            ui_kit::draw_icon((p.layer, p.icons), (id, at, ctx.fade(pal.text_muted)));
            x += px(LEAD);
        }
        let path = item.label.trim_end_matches('/');
        let (folder, name, from) = match path.rfind('/') {
            Some(i) => (&path[..i], &path[i + 1..], i + 1),
            None => ("", path, 0),
        };
        let font = name_font(ctx);
        let base = ds::optical_baseline(content.min_y(), content.size.height, &font);
        let marks = ds::Marks { at: &item.marks, color: ctx.fade(pal.accent), from };
        let room = (content.max_x() - x).max(0.0);
        let (w, _) = ds::draw_ellipsized_marked(
            (p.layer, p.text),
            (name, &font, (ctx.fade(pal.text), marks)),
            ((x, base), room),
        );
        let fx = x + w + px(PATH_GAP);
        if folder.is_empty() || content.max_x() - fx < px(24.0) {
            return;
        }
        let small = ctx.ui_font(type_scale::LABEL);
        let base = ds::optical_baseline(content.min_y(), content.size.height, &small);
        let muted = ctx.fade(pal.text_muted);
        ds::draw_ellipsized_middle(
            (p.layer, p.text),
            (folder, &small, muted),
            ((fx, base), content.max_x() - fx),
        );
    }

    fn tooltip(&self, item: &PickerItem) -> Option<String> {
        Some(item.label.clone())
    }
}

/// The avatar (or icon) and the name (the leading part of every row).
fn paint_lead(p: &mut RowPaint<'_, '_>, item: &PickerItem, (content, name_room): (Rect, f32)) {
    let (ctx, pal) = (p.ctx, p.ctx.palette);
    let px = |v: f32| ctx.px(v);
    let mid = content.min_y() + content.size.height / 2.0;
    let s = px(20.0);
    let badge = Rect::new((content.min_x(), (mid - s / 2.0).round()), (s, s));
    if item.avatar {
        let tint = crate::tag_colors::for_key(&item.label, pal);
        ds::Avatar::new(&item.label, tint)
            .paint(&mut Pen { layer: p.layer, text: p.text, icons: p.icons, ds: ctx }, badge);
    } else if let Some(id) = item.icon.and_then(|i| p.icons.id(i)) {
        let is = px(14.0);
        let at = Rect::new((badge.min_x() + (s - is) / 2.0, (mid - is / 2.0).round()), (is, is));
        ui_kit::draw_icon((p.layer, p.icons), (id, at, pal.text_muted));
    }
    let lead = if item.avatar || item.icon.is_some() { px(LEAD) } else { 0.0 };
    let font = name_font(ctx);
    let base = ds::optical_baseline(content.min_y(), content.size.height, &font);
    let at = (content.min_x() + lead, base);
    ds::draw_ellipsized((p.layer, p.text), (&item.label, &font, pal.text), (at, name_room - lead));
}

/// What its keys at the bottom do: pick, select, close — written once per language, shared
/// by every picker.
fn hint_labels() -> std::sync::Arc<[String; 3]> {
    use std::sync::Arc;
    let now = i18n::generation();
    let Ok(mut kept) = process_wide::KEPT.lock() else {
        return Arc::new(
            ["picker.hint_pick", "picker.hint_select", "picker.hint_close"].map(i18n::t),
        );
    };
    match &*kept {
        Some((seen, labels)) if *seen == now => labels.clone(),
        _ => {
            let labels = Arc::new(
                ["picker.hint_pick", "picker.hint_select", "picker.hint_close"].map(i18n::t),
            );
            *kept = Some((now, labels.clone()));
            labels
        }
    }
}

/// The room an avatar or an icon takes before the name (logical pixels).
const LEAD: f32 = 28.0;

fn name_font(ctx: &Ctx<'_>) -> Font {
    ctx.ui_font(type_scale::FIELD)
}

/// The default rows: the avatar, the name, the detail muted in a column of its own — after
/// the longest name of them all (not of those shown: it never moves while scrolling).
#[derive(Debug, Default)]
pub struct ItemRows {
    /// Where the detail starts, from the content's left (physical pixels).
    detail_at: f32,
}

impl PickerRows for ItemRows {
    fn prepare(
        &mut self,
        (text, ctx): (&mut TextSystem, &Ctx<'_>),
        items: &[PickerItem],
        width: f32,
    ) {
        let font = name_font(ctx);
        let lead =
            if items.iter().any(|i| i.avatar || i.icon.is_some()) { ctx.px(LEAD) } else { 0.0 };
        // No details (a list of names): the names have the whole row.
        if items.iter().all(|i| i.detail.is_empty()) {
            self.detail_at = width + ctx.px(12.0);
            return;
        }
        let widest =
            items.iter().map(|i| text.shape_line(&i.label, &font).width).fold(0.0, f32::max);
        self.detail_at = (lead + widest + ctx.px(20.0)).min(width * 0.58);
    }

    fn paint_row(&self, p: &mut RowPaint<'_, '_>, item: &PickerItem, content: Rect) {
        paint_lead(p, item, (content, (self.detail_at - p.ctx.px(12.0)).max(p.ctx.px(40.0))));
        let x = content.min_x() + self.detail_at;
        if item.detail.is_empty() || content.max_x() <= x {
            return;
        }
        let small = p.ctx.ui_font(type_scale::LABEL);
        let base = ds::optical_baseline(content.min_y(), content.size.height, &small);
        let (room, muted) = (content.max_x() - x, p.ctx.palette.text_muted);
        ds::draw_ellipsized((p.layer, p.text), (&item.detail, &small, muted), ((x, base), room));
    }
}

/// A table's column.
#[derive(Debug, Clone, PartialEq)]
pub struct PickerColumn {
    pub title: String,
    /// Logical pixels; 0: it takes the room the others leave (the first, the name's).
    pub width: f32,
    /// Its cells against its right edge (numbers).
    pub right: bool,
}

/// Rows as a table: the first column the avatar and the name, the others an item's
/// [`cells`](PickerItem::cells), each in its column; the columns' titles in a header that
/// stays while the rows scroll.
#[derive(Debug, Default)]
pub struct TableRows {
    pub columns: Vec<PickerColumn>,
    /// Each column's left and width from the content's left (physical pixels).
    spans: Vec<(f32, f32)>,
}

impl TableRows {
    pub fn new(columns: Vec<PickerColumn>) -> Self {
        Self { columns, spans: Vec::new() }
    }
}

/// A table's header height (logical pixels).
const TABLE_HEADER: f32 = 28.0;

impl PickerRows for TableRows {
    fn header_height(&self) -> f32 {
        TABLE_HEADER
    }

    fn prepare(&mut self, (_, ctx): (&mut TextSystem, &Ctx<'_>), _: &[PickerItem], width: f32) {
        let gap = ctx.px(16.0);
        let fixed: f32 = self.columns.iter().map(|c| ctx.px(c.width) + gap).sum();
        let fills = self.columns.iter().filter(|c| c.width <= 0.0).count().max(1) as f32;
        let fill = ((width - fixed) / fills).max(ctx.px(40.0));
        let mut x = 0.0;
        self.spans = self
            .columns
            .iter()
            .map(|c| {
                let w = if c.width > 0.0 { ctx.px(c.width) } else { fill };
                let span = (x, w);
                x += w + gap;
                span
            })
            .collect();
    }

    fn paint_header(&self, p: &mut RowPaint<'_, '_>, area: Rect) {
        let font = p.ctx.ui_font(type_scale::LABEL).with_weight(Font::SEMIBOLD);
        let base = ds::optical_baseline(area.min_y(), area.size.height, &font);
        for (column, (x, w)) in self.columns.iter().zip(&self.spans) {
            let title = ds::ellipsize(p.text, (&column.title, &font), *w);
            let shaped = p.text.shape_line(&title, &font);
            let at = area.min_x() + x + if column.right { w - shaped.width } else { 0.0 };
            draw_text(p.layer, (&shaped, (at, base), p.ctx.palette.text_muted));
        }
    }

    fn paint_row(&self, p: &mut RowPaint<'_, '_>, item: &PickerItem, content: Rect) {
        let small = p.ctx.ui_font(type_scale::FIELD);
        for (i, (column, (x, w))) in self.columns.iter().zip(&self.spans).enumerate() {
            if i == 0 {
                let cell =
                    Rect::new((content.min_x() + x, content.min_y()), (*w, content.size.height));
                paint_lead(p, item, (cell, *w));
                continue;
            }
            let Some(value) = item.cells.get(i - 1) else { continue };
            let value = ds::ellipsize(p.text, (value, &small), *w);
            let shaped = p.text.shape_line(&value, &small);
            let at = content.min_x() + x + if column.right { w - shaped.width } else { 0.0 };
            let base = ds::optical_baseline(content.min_y(), content.size.height, &small);
            draw_text(p.layer, (&shaped, (at, base), p.ctx.palette.text_muted));
        }
    }
}

/// The rows' drawing a picker was opened with ([`ItemRows`] by default).
#[derive(Debug)]
struct Render(Box<dyn PickerRows>);

impl Default for Render {
    fn default() -> Self {
        Self(Box::new(ItemRows::default()))
    }
}

/// What happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerEvent {
    /// Item `i` (of those it was opened with) was chosen: it closed.
    Chosen(usize),
    /// Several to choose ([`Picker::open_many`]): item `i` ticked or not; it stays open.
    Toggled(usize),
    /// Closed without choosing (Esc, a click outside).
    Closed,
}

/// The rows shown at most (fewer where there's less room).
const ROWS: usize = 6;
/// As the git log's filter lists (one look for every list to choose from).
const ROW_H: f32 = 28.0;
/// The row under the keys or the mouse: the text's alpha it's lit with.
const ROW_LIT: f32 = 0.06;
const SEARCH_H: f32 = 46.0;
/// Its search field's height (as the other filters').
const FIELD_H: f32 = 30.0;
const FOOTER_H: f32 = 34.0;
/// More items than this: the search field shows.
const SEARCH_FROM: usize = 6;

#[derive(Debug, Default)]
pub struct Picker {
    open: bool,
    items: Vec<PickerItem>,
    /// The chosen ones (several when `many`).
    chosen: Vec<usize>,
    many: bool,
    /// Its search (the app's search field: ×, ⌘A; it has the keys while the list is open).
    query: SearchField,
    /// The items the search keeps (their indices), and the one under the keys (in it).
    shown: Vec<usize>,
    highlight: usize,
    scroll: f32,
    /// The highlighted row brought into view at the next paint.
    reveal: bool,
    /// Where it went (the last paint): all of it, its search field, the rows' area, each row.
    area: Rect,
    search: Rect,
    list: Rect,
    rows: Vec<(Rect, usize)>,
    hover: Option<usize>,
    row_h: f32,
    bar: EdgeScrollbar,
    /// How its rows are drawn, and for which width / scale they were made ready.
    render: Render,
    prepared: Option<(u32, u32)>,
    /// The width its rows need (the longest name, its avatar or icon, `↵` and the check),
    /// measured once at its scale.
    natural: Option<(u32, f32)>,
    /// Suggestions under a text field ([`Picker::open_suggestions`]): the field filters it
    /// (no search of its own), nothing is lit until the arrows move.
    suggest: bool,
    moved: bool,
    /// Its search shown however few items there are ([`Picker::always_search`]).
    search_always: bool,
    /// The search was pressed: a drag selects in it.
    selecting: bool,
    /// What it did last as a control (a press, a key), taken by its view.
    event: Option<PickerEvent>,
    /// Its appearance when it opens (as a menu's: `look::POPOVER`).
    appear: crate::anim::Appear,
}

impl Picker {
    /// Opens it on `items`, `chosen` highlighted and in view, drawn as [`ItemRows`].
    pub fn open(&mut self, items: Vec<PickerItem>, chosen: Option<usize>) {
        self.open_with(items, chosen, Box::new(ItemRows::default()));
    }

    /// [`open`](Self::open), its rows drawn by `rows` (a table…).
    pub fn open_with(
        &mut self,
        items: Vec<PickerItem>,
        chosen: Option<usize>,
        rows: Box<dyn PickerRows>,
    ) {
        self.start((items, rows), (chosen.into_iter().collect(), false));
    }

    /// Opens it to choose several of `items` (`chosen` ticked): a row ticked or not, the
    /// list staying open ([`PickerEvent::Toggled`]).
    pub fn open_many(
        &mut self,
        items: Vec<PickerItem>,
        chosen: Vec<usize>,
        rows: Box<dyn PickerRows>,
    ) {
        self.start((items, rows), (chosen, true));
    }

    /// Opens it as suggestions completing a text field (types as they're typed): `items`
    /// already filtered by the field, which keeps the keys for its text — no search of its
    /// own, opened again as the field changes. `chosen`: the field's value among them
    /// (ticked and lit); `lit_first`: the first one lit (something typed: ↵ takes it).
    /// Otherwise nothing is lit until ↓ / ↑ (↵ stays the form's).
    pub fn open_suggestions(
        &mut self,
        items: Vec<PickerItem>,
        chosen: Option<usize>,
        lit_first: bool,
    ) {
        self.open_suggestions_with(items, (chosen, lit_first), Box::new(ItemRows::default()));
    }

    /// [`Self::open_suggestions`], its rows drawn by `rows` ([`PathRows`] for paths).
    pub fn open_suggestions_with(
        &mut self,
        items: Vec<PickerItem>,
        (chosen, lit_first): (Option<usize>, bool),
        rows: Box<dyn PickerRows>,
    ) {
        let any = !items.is_empty();
        self.start((items, rows), (chosen.into_iter().collect(), false));
        self.suggest = true;
        self.moved = any && (chosen.is_some() || lit_first);
    }

    /// Its search shown however few items there are (a list one types into first).
    pub fn always_search(&mut self) {
        self.search_always = true;
    }

    /// Its rows have a check's place (several to choose, or one chosen): else `↵` takes the
    /// right edge.
    fn checks(&self) -> bool {
        self.many || !self.chosen.is_empty()
    }

    fn start(
        &mut self,
        (items, rows): (Vec<PickerItem>, Box<dyn PickerRows>),
        (chosen, many): (Vec<usize>, bool),
    ) {
        let first = chosen.first().copied();
        *self = Self {
            open: true,
            items,
            chosen,
            many,
            reveal: true,
            render: Render(rows),
            ..Self::default()
        };
        self.appear.start(crate::anim::look::POPOVER.time);
        self.filter();
        self.highlight = first.and_then(|c| self.shown.iter().position(|&i| i == c)).unwrap_or(0);
    }

    /// Item `i` taken: chosen (it closes), or — several to choose — ticked or not.
    fn take(&mut self, i: usize) -> PickerEvent {
        if !self.many {
            self.open = false;
            return PickerEvent::Chosen(i);
        }
        match self.chosen.iter().position(|&c| c == i) {
            Some(at) => {
                self.chosen.remove(at);
            }
            None => self.chosen.push(i),
        }
        PickerEvent::Toggled(i)
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// It has a search field (many items): it takes the text typed.
    pub fn searches(&self) -> bool {
        !self.suggest && (self.search_always || self.items.len() > SEARCH_FROM)
    }

    /// `p` is on it (a click there is its own).
    pub fn contains(&self, p: Point) -> bool {
        self.open && self.area.contains(p)
    }

    /// The items the search keeps, in order.
    pub fn shown(&self) -> Vec<usize> {
        self.shown.clone()
    }

    /// The item under the keys.
    pub fn highlighted(&self) -> Option<usize> {
        if self.suggest && !self.moved {
            return None;
        }
        self.shown.get(self.highlight).copied()
    }

    fn filter(&mut self) {
        let query = self.query.text().trim().to_lowercase();
        self.shown = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                query.is_empty()
                    || item.label.to_lowercase().contains(&query)
                    || item.detail.to_lowercase().contains(&query)
                    || item.cells.iter().any(|c| c.to_lowercase().contains(&query))
            })
            .map(|(i, _)| i)
            .collect();
        self.highlight = 0;
        self.scroll = 0.0;
    }
}

impl Picker {
    /// Where its rows were drawn last (under its search).
    pub fn list_area(&self) -> kernel::Rect {
        self.list
    }

    /// What it did last as a control ([`crate::control::Control`]): chosen, ticked, closed.
    pub fn take_event(&mut self) -> Option<PickerEvent> {
        self.event.take()
    }
}

/// An open list is a control over everything: a press outside it closes it (it's hit
/// anywhere while open), the keys and the text go to it.
impl crate::control::Control for Picker {
    fn tooltip(&self, p: Point) -> Option<crate::Tip> {
        self.tooltip_at(p)
    }

    fn area(&self) -> Option<kernel::Rect> {
        self.open.then_some(self.area)
    }

    fn hit(&self, _p: Point) -> bool {
        self.open
    }

    fn press(&mut self, p: Point, clicks: u32) -> Press {
        let was_held = self.dragging();
        self.event = self.press_with(p, clicks);
        if self.dragging() && !was_held || self.selecting { Press::Held } else { Press::Took }
    }

    fn drag(&mut self, p: Point) -> bool {
        Picker::drag(self, p)
    }

    fn release(&mut self) -> bool {
        Picker::release(self)
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        p.is_some_and(|p| Picker::hover(self, p))
    }

    /// Over its rows a hand, its search the text's; elsewhere while it's open the arrow
    /// (never what's under it).
    fn cursor(&self, p: Point) -> Option<crate::ViewerCursor> {
        self.cursor_at(p).or(self.open.then_some(crate::ViewerCursor::Arrow))
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        Picker::scroll(self, dy)
    }

    fn focusable(&self) -> bool {
        self.open
    }

    /// An open list keeps Tab (it moves in it), the focus doesn't move on.
    fn keeps_tab(&self) -> bool {
        self.open
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        if !self.open {
            return false;
        }
        self.event = Picker::key(self, key, reach);
        true
    }

    fn text(&mut self, typed: &str) -> bool {
        self.text_input(typed)
    }

    /// Pasted into its search on one line (its breaks made spaces).
    fn paste(&mut self, text: &str) -> bool {
        Picker::paste(self, text)
    }

    fn selected_text(&self) -> Option<String> {
        Picker::selected_text(self)
    }

    fn command(&mut self, id: &str) -> bool {
        Picker::command(self, id)
    }

    // Its frames (appearing, its scrollbar fading) it asks for itself while it's drawn
    // (`Scene::want_frame`): its host doesn't ask them again.
}

#[cfg(test)]
#[path = "../tests/unit/picker.rs"]
mod tests;
