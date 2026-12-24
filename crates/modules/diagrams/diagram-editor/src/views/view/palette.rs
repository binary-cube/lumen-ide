//! The shapes palette, on the sheet's left: a search field ("type to search": the shapes of
//! every section whose title holds it), then the sections, each folding, its shapes as
//! thumbnails (made only for the open ones, on a worker). A shape clicked lands in the
//! middle of the view; dragged, where it's let go (its outline shown on the way) — on the
//! grid, chosen, one step of the history.

use i18n::t;
use kernel::{Point, Rect};
use render_api::Quad;
use ui_components::control::{Control, NOWHERE, Press};
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, Ctx};
use ui_components::search_field::SearchField;
use ui_components::tooltip::Tip;
use ui_components::tree;
use ui_components::{EdgeScrollbar, KeyReach, ViewerCursor, ViewerKey};
use ui_kit::draw_text;

use super::DiagramView;
use super::gesture::Gesture;
use super::parts::Asked;
use crate::palette::{SECTIONS, THUMB, Thumbnails};

/// A section's icon in its header, and the room after it (logical pixels).
const SECTION_ICON: f32 = 14.0;
const SECTION_ICON_GAP: f32 = 6.0;

/// The palette's width, a section header's height, a shape's cell (logical pixels).
pub(super) const WIDTH: f32 = 196.0;
const HEADER_H: f32 = 28.0;
const CELL: (f32, f32) = (46.0, 40.0);
const SEARCH_H: f32 = 30.0;

/// What a point of the palette is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Search,
    Section(usize),
    Entry(usize, usize),
}

/// The palette's state.
pub(super) struct Palette {
    /// The sections open (the first, General, at first).
    pub(super) open: Vec<bool>,
    /// The search (the app's search field: ×, ⌘A, a drag selecting).
    pub(super) search: SearchField,
    /// Its field is open for typing (its caret shows while the view's focus is on it).
    pub(super) searching: bool,
    pub(super) scroll: f32,
    content_h: f32,
    /// The sections' scrollbar, along the palette's right edge.
    bar: EdgeScrollbar,
    hits: Vec<(Rect, Hit)>,
    pub(super) thumbs: Thumbnails,
}

impl Default for Palette {
    fn default() -> Self {
        let mut open = vec![false; SECTIONS.len()];
        open[0] = true;
        Self {
            open,
            search: SearchField::new(),
            searching: false,
            scroll: 0.0,
            content_h: 0.0,
            bar: EdgeScrollbar::default(),
            hits: Vec::new(),
            thumbs: Thumbnails::default(),
        }
    }
}

/// A group of the palette's shapes: its section (`None`: what a search found), and its
/// shapes (their section, their place in it).
type Group = (Option<usize>, Vec<(usize, usize)>);

/// A shape's title (as the user reads it).
fn title(id: &str) -> String {
    t(&format!("diagram_shapes.{id}"))
}

impl DiagramView {
    /// The palette's area (the view's left).
    pub(super) fn palette_area(&self) -> Rect {
        let top = self.toolbar_area().max_y();
        let w = (WIDTH * self.scale).min(self.bounds.size.width / 3.0);
        Rect::new((self.bounds.min_x(), top), (w, (self.bounds.max_y() - top).max(0.0)))
    }

    fn palette_hit(&self, p: Point) -> Option<Hit> {
        self.palette.hits.iter().find(|(r, _)| r.contains(p)).map(|(_, h)| *h)
    }

    /// A press on the palette: a section folded, a shape picked up (its search's press is
    /// its part's). `true`: it was on the palette.
    pub(super) fn press_palette(&mut self, p: Point) -> bool {
        if !self.palette_area().contains(p) {
            self.palette.searching = false;
            return false;
        }
        match self.palette_hit(p) {
            // Its field's press is its part's (see [`PalettePart`]).
            Some(Hit::Search) => {}
            Some(Hit::Section(s)) => {
                self.palette.open[s] = !self.palette.open[s];
                self.palette.searching = false;
            }
            Some(Hit::Entry(s, e)) if !self.locked => {
                self.palette.searching = false;
                self.gesture = Some(Gesture::Place { section: s, entry: e, from: p, to: p });
            }
            _ => self.palette.searching = false,
        }
        true
    }

    /// A shape of the palette let go at `to` (from `from`): where it lands — on the sheet
    /// there; a click (not moved): the view's middle; elsewhere, nowhere.
    pub(super) fn finish_place(
        &mut self,
        (section, entry): (usize, usize),
        from: Point,
        to: Point,
    ) -> bool {
        let sheet = self.sheet();
        let clicked = (to.x - from.x).hypot(to.y - from.y) <= 3.0 * self.scale;
        let at = if clicked {
            sheet.center()
        } else if sheet.contains(to) {
            to
        } else {
            return false;
        };
        let at = self.camera.to_diagram(at, sheet, self.scale);
        self.add_entry(section, entry, at)
    }

    /// Shape `entry` of `section` added centered on `at` (diagram units, its corner on the
    /// grid), chosen.
    pub(super) fn add_entry(&mut self, section: usize, entry: usize, at: Point) -> bool {
        let Some(e) = SECTIONS.get(section).and_then(|s| s.entries.get(entry)).copied() else {
            return false;
        };
        let r = Rect::new((at.x - e.size.0 / 2.0, at.y - e.size.1 / 2.0), (e.size.0, e.size.1));
        self.add_entry_in(section, entry, r)
    }

    /// Shape `entry` of `section` added in box `r` (diagram units: its corners on the grid,
    /// at least a grid step each way), chosen.
    pub(super) fn add_entry_in(&mut self, section: usize, entry: usize, r: Rect) -> bool {
        let Some(cell) = self.entry_cell(section, entry, r) else { return false };
        let id = cell.id.clone();
        let page = self.page;
        let Some(d) = self.diagram.as_mut() else { return false };
        let tx = diagram_model::ops::add(&d.doc, page, cell);
        let done = d.edit(tx, None);
        if done {
            self.selection = vec![id];
        }
        done
    }

    /// Shape `entry` of `section` as a new cell in box `r` (its corners on the grid, at
    /// least a grid step each way), on the page's first layer — made, not added.
    pub(super) fn entry_cell(
        &self,
        section: usize,
        entry: usize,
        r: Rect,
    ) -> Option<diagram_model::Cell> {
        let e = SECTIONS.get(section).and_then(|s| s.entries.get(entry)).copied()?;
        let least = self.grid().filter(|g| *g > 0.0).unwrap_or(10.0);
        let (a, b) = (
            self.grid_point(Point::new(r.min_x(), r.min_y())),
            self.grid_point(Point::new(r.max_x(), r.max_y())),
        );
        let (x, y) = (a.x, a.y);
        let (w, h) = ((b.x - x).max(least), (b.y - y).max(least));
        let page = self.diagram.as_ref()?.doc.pages.get(self.page)?;
        let layer = super::clipboard::first_layer(page)?;
        let id = super::clipboard::new_id();
        let mut cell = diagram_model::Cell::new(id, diagram_model::CellKind::Vertex, layer);
        cell.value = e.value.to_owned();
        cell.style = diagram_model::Style::parse(e.style);
        cell.geometry = Some(diagram_model::Geometry {
            x: f64::from(x),
            y: f64::from(y),
            width: f64::from(w),
            height: f64::from(h),
            ..Default::default()
        });
        Some(cell)
    }

    /// The sections' room under the search (physical pixels): what's past it scrolls.
    pub(super) fn palette_room(&self) -> f32 {
        (self.palette_area().size.height - (SEARCH_H + 16.0) * self.scale).max(0.0)
    }

    /// ↵ in the search: the first shape found added in the view's middle.
    pub(super) fn add_found(&mut self) -> bool {
        let found = crate::palette::search(self.palette.search.text(), |_, e| title(e.id));
        let Some(&(section, entry)) = found.first() else { return false };
        let at = self.camera.to_diagram(self.sheet().center(), self.sheet(), self.scale);
        self.add_entry(section, entry, at)
    }

    /// What the palette shows: its sections, or one list of what the search found.
    fn shown_groups(&self) -> Vec<Group> {
        let query = self.palette.search.text();
        if query.trim().is_empty() {
            (0..SECTIONS.len())
                .map(|s| (Some(s), (0..SECTIONS[s].entries.len()).map(|e| (s, e)).collect()))
                .collect()
        } else {
            vec![(None, crate::palette::search(query, |_, e| title(e.id)))]
        }
    }

    /// Section `s`'s header in `header`: its fold's chevron, its name. Whether it's open.
    fn paint_section_header(&mut self, pen: &mut Pen<'_, '_>, (s, header): (usize, Rect)) -> bool {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let font = ds.ui_font(type_scale::SECONDARY).with_weight(text_layout::Font::SEMIBOLD);
        let open = self.palette.open[s];
        let icon = Rect::new(
            (header.min_x() + px(space::SM), header.center().y - px(SECTION_ICON / 2.0)),
            (px(SECTION_ICON), px(SECTION_ICON)),
        );
        tree::chevron((&mut *pen.layer, pen.icons), icon, (open, p.text_muted));
        let label = t(&format!("diagram_editor.section_{}", SECTIONS[s].id));
        let shaped = pen.text.shape_line(&label, &font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (
                    (icon.max_x() + px(SECTION_ICON_GAP)).round(),
                    (header.center().y + font.size * 0.35).round(),
                ),
                p.text,
            ),
        );
        self.palette.hits.push((header, Hit::Section(s)));
        open
    }

    /// A shape dragged from the palette over the sheet: its outline where it would land.
    fn paint_drop_outline(
        &self,
        scene: &mut render_api::Scene,
        (p, scale): (&ui_components::Palette, f32),
    ) {
        if let Some(Gesture::Place { section, entry, to, .. }) = &self.gesture
            && self.sheet().contains(*to)
            && let Some(e) = SECTIONS.get(*section).and_then(|s| s.entries.get(*entry))
        {
            let k = self.camera.k(self.scale);
            let (w, h) = (e.size.0 * k, e.size.1 * k);
            let r = Rect::new((to.x - w / 2.0, to.y - h / 2.0), (w, h));
            let layer = scene.push_layer(Some(self.sheet()));
            super::gesture::paint_outline(layer, r, (scale.max(1.0), p.accent));
        }
    }

    /// The palette drawn.
    pub(super) fn paint_palette(
        &mut self,
        ctx: &mut ui_components::ViewerPaint<'_>,
        theme: &crate::drawing::Theme,
    ) {
        let area = self.palette_area();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let layer = ctx.scene.push_layer(Some(area));
        layer.quad(Quad::filled(area, p.sidebar_background));
        let edge = area.max_x() - ds.line();
        ds::Divider::down(edge, (area.min_y(), area.max_y())).paint((layer, &ds));
        self.palette.hits.clear();
        let field = Rect::new(
            (area.min_x() + px(space::SM), area.min_y() + px(space::SM)),
            (area.size.width - px(space::LG), px(SEARCH_H)),
        );
        // Its caret only while the view's focus is on it (a number typed may have it).
        let focused =
            self.palette.searching && self.controls.focused() == Some(super::parts::PALETTE);
        let placeholder = t("diagram_editor.search_shapes");
        self.palette.search.paint(
            &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
            (field, focused),
            &placeholder,
        );
        self.palette.hits.push((field, Hit::Search));
        let list = Rect::new(
            (area.min_x(), field.max_y() + px(space::SM)),
            (area.size.width, (area.max_y() - field.max_y() - px(space::SM)).max(0.0)),
        );
        let layer = ctx.scene.push_layer(Some(list));
        let cols = ((list.size.width - px(space::LG)) / px(CELL.0)).floor().max(1.0) as usize;
        let mut y = list.min_y() - self.palette.scroll;
        let groups = self.shown_groups();
        let waker = self.waker.is_set().then(|| self.waker.waker());
        for (section, entries) in groups {
            if let Some(s) = section {
                let header = Rect::new((list.min_x(), y), (list.size.width, px(HEADER_H)));
                let pen = &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds };
                let open = self.paint_section_header(pen, (s, header));
                y = header.max_y();
                if !open {
                    continue;
                }
            }
            for (n, (s, e)) in entries.iter().copied().enumerate() {
                let (col, row) = (n % cols, n / cols);
                let cell = Rect::new(
                    (
                        list.min_x() + px(space::SM) + px(CELL.0) * col as f32,
                        y + px(CELL.1) * row as f32,
                    ),
                    (px(CELL.0), px(CELL.1)),
                );
                if cell.max_y() >= list.min_y() && cell.min_y() <= list.max_y() {
                    self.palette.hits.push((cell, Hit::Entry(s, e)));
                    let corner = Point::new(
                        (cell.center().x - px(THUMB.0) / 2.0).round(),
                        (cell.center().y - px(THUMB.1) / 2.0).round(),
                    );
                    if let Some(thumbs) =
                        self.palette.thumbs.section(s, (theme, ctx.scale), waker.as_ref())
                        && let Some(masks) = thumbs.get(e)
                    {
                        for (image, r) in masks.iter() {
                            layer.image(image, crate::palette::place(corner, *r));
                        }
                    }
                }
            }
            y += px(CELL.1) * entries.len().div_ceil(cols) as f32 + px(space::XS);
        }
        self.palette.content_h = y + self.palette.scroll - list.min_y();
        // The sections' bar, inside the palette's edge.
        let lane = Rect::new(
            (list.min_x(), list.min_y()),
            (list.size.width - ds.line(), list.size.height),
        );
        let (content, offset) = (self.palette.content_h, self.palette.scroll);
        self.palette.bar.paint(ctx.scene, (p, ctx.scale), (lane, content, offset));
        // A shape dragged over the sheet: its outline where it would land.
        self.paint_drop_outline(ctx.scene, (p, ctx.scale));
    }
}

#[cfg(test)]
impl DiagramView {
    /// The shapes shown in the palette (their cells, their section and place).
    pub(super) fn palette_hits_for_tests(&self) -> Vec<(Rect, (usize, usize))> {
        self.palette
            .hits
            .iter()
            .filter_map(|(r, h)| match h {
                Hit::Entry(s, e) => Some((*r, (*s, *e))),
                _ => None,
            })
            .collect()
    }

    pub(super) fn palette_hits_for_search(&self) -> Point {
        self.palette
            .hits
            .iter()
            .find(|(_, h)| *h == Hit::Search)
            .map(|(r, _)| r.center())
            .unwrap_or_default()
    }

    pub(super) fn palette_section_for_tests(&self, s: usize) -> Point {
        self.palette
            .hits
            .iter()
            .find(|(_, h)| *h == Hit::Section(s))
            .map(|(r, _)| r.center())
            .unwrap_or_default()
    }
}

/// The palette as a control, where it's shown (`area`): the wheel over it scrolls its
/// sections (never the sheet under it); a shape's title is its tooltip; a press reaches it
/// only on its search (the app's search field: the caret put, a drag selecting, × emptying
/// it), its buttons being the view's. While its search has the keys (Tab included) it takes
/// them, the typing (one line) and the edit commands: Esc empties it, then lets it go; ↵
/// asks the view to add the first shape found.
pub(super) struct PalettePart<'a> {
    pub(super) palette: &'a mut Palette,
    pub(super) area: Option<Rect>,
    /// The sections' room under the search ([`DiagramView::palette_room`]).
    pub(super) room: f32,
    pub(super) asked: &'a mut Option<Asked>,
}

impl PalettePart<'_> {
    /// `p` is on its search's field, shown.
    fn on_search(&self, p: Point) -> bool {
        self.area.is_some() && self.palette.search.area().contains(p)
    }
}

impl Control for PalettePart<'_> {
    fn area(&self) -> Option<Rect> {
        self.area
    }

    /// On its bar: the sections scrolled by its thumb. On its search: the field opened for
    /// typing, its press.
    fn press(&mut self, p: Point, clicks: u32) -> Press {
        if let Some(offset) = self.area.and_then(|_| self.palette.bar.press(p)) {
            self.palette.scroll = offset;
            return Press::Held;
        }
        if !self.on_search(p) {
            return Press::Ignored;
        }
        self.palette.searching = true;
        let press = Control::press(&mut self.palette.search, p, clicks);
        // × emptied it: the sections again, from the top.
        if self.palette.search.take_cleared() {
            self.palette.scroll = 0.0;
        }
        press
    }

    fn drag(&mut self, p: Point) -> bool {
        if !self.palette.bar.is_dragging() {
            return Control::drag(&mut self.palette.search, p);
        }
        let Some(offset) = self.palette.bar.drag(p) else { return false };
        std::mem::replace(&mut self.palette.scroll, offset) != offset
    }

    fn release(&mut self) -> bool {
        self.palette.bar.release()
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        let bar = self.palette.bar.hover(p.unwrap_or(NOWHERE));
        Control::hover(&mut self.palette.search, p) | bar
    }

    /// Its search's (the text's, a hand on ×); elsewhere the view's.
    fn cursor(&self, p: Point) -> Option<ViewerCursor> {
        self.on_search(p).then(|| Control::cursor(&self.palette.search, p)).flatten()
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        let max = (self.palette.content_h - self.room).max(0.0);
        self.palette.scroll = (self.palette.scroll + dy).clamp(0.0, max);
        true
    }

    fn focusable(&self) -> bool {
        self.palette.searching
    }

    fn keeps_tab(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let palette = &mut *self.palette;
        if !palette.searching {
            return false;
        }
        match key {
            ViewerKey::Escape if palette.search.text().is_empty() => palette.searching = false,
            ViewerKey::Escape => palette.search.set_text(""),
            ViewerKey::Enter => *self.asked = Some(Asked::AddFound),
            _ => {
                if !Control::key(&mut palette.search, key, reach) {
                    return false;
                }
            }
        }
        palette.scroll = 0.0;
        true
    }

    fn text(&mut self, typed: &str) -> bool {
        if !self.palette.searching {
            return false;
        }
        self.palette.search.input.insert(typed.lines().next().unwrap_or_default());
        self.palette.scroll = 0.0;
        true
    }

    fn selected_text(&self) -> Option<String> {
        Control::selected_text(&self.palette.search).filter(|_| self.palette.searching)
    }

    fn command(&mut self, id: &str) -> bool {
        let used = self.palette.searching && Control::command(&mut self.palette.search, id);
        if used {
            self.palette.scroll = 0.0;
        }
        used
    }

    fn tooltip(&self, p: Point) -> Option<Tip> {
        self.palette.hits.iter().find_map(|(r, h)| match h {
            Hit::Entry(s, e) if r.contains(p) => {
                Some(Tip::new(*r, title(SECTIONS[*s].entries[*e].id)))
            }
            _ => None,
        })
    }
}
