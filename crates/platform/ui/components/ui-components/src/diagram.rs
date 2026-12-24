//! What a diagram view is made of, whatever its boxes stand for (a type and its relatives, a
//! table and its keys): where its cards and edges go once laid out ([`Layout`], in diagram
//! space: logical pixels before pan and zoom), how it's looked at ([`Viewport`]: pan, zoom,
//! fit, center, a press told from a drag), and how its pieces are drawn — a card's frame,
//! its header with a badge, its rows, the axis-aligned edges with their arrows, a legend's
//! sample. Each view lays out and fills its own cards; drawing is quads and text only.

mod chrome;
pub use chrome::*;
mod edges;
pub use edges::*;
use kernel::{Point, Rect, Rgba};
use render_api::{Layer, Quad};
use text_layout::Font;
use ui_kit::draw_text;

use crate::Palette;
use crate::ds::{self, Ctx, Pen};

pub mod layered;
pub mod tidy;

pub use tidy::{Flow, Gaps, links, tidy};

/// A card's header and its rows, in logical pixels (scaled with the zoom).
pub const HEADER_H: f32 = 46.0;
pub const ROW_H: f32 = 21.0;
/// The space under a card's last row.
pub const PAD: f32 = 8.0;

/// The way an edge ends at its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Right,
    Left,
}

/// A box of the diagram: node `node` of the view's model, at `rect`, listing `shown` of its
/// rows (and saying how many `more` there are).
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub node: usize,
    pub rect: Rect,
    pub shown: usize,
    pub more: usize,
}

/// A line between two cards: axis-aligned, ending at the target's border (where its arrow's
/// tip is), of the view's `kind`.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge<K> {
    pub points: Vec<Point>,
    pub dir: Dir,
    pub kind: K,
}

impl<K> Edge<K> {
    /// The rectangle holding its points.
    pub fn bounds(&self) -> Rect {
        bounds_of(self.points.iter().map(|p| Rect::new((p.x, p.y), (0.0, 0.0))))
    }
}

/// Where a diagram's cards and edges go, and the rectangle holding them all.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout<K> {
    pub cards: Vec<Card>,
    pub edges: Vec<Edge<K>>,
    pub bounds: Rect,
}

impl<K> Default for Layout<K> {
    fn default() -> Self {
        Self { cards: Vec::new(), edges: Vec::new(), bounds: Rect::default() }
    }
}

impl<K> Layout<K> {
    /// `cards` and `edges`, their bounds those of the cards.
    pub fn new(cards: Vec<Card>, edges: Vec<Edge<K>>) -> Self {
        let bounds = bounds_of(cards.iter().map(|c| c.rect));
        Self { cards, edges, bounds }
    }

    /// The card of node `i`.
    pub fn card(&self, i: usize) -> Option<&Card> {
        self.cards.iter().find(|c| c.node == i)
    }
}

/// A card's height: its header, then `shown` rows and one saying how many `more` there are.
pub fn card_height(shown: usize, more: usize) -> f32 {
    if shown == 0 && more == 0 {
        HEADER_H
    } else {
        HEADER_H + (shown + usize::from(more > 0)) as f32 * ROW_H + PAD
    }
}

/// The rectangle holding all of `rects` (empty: the default one).
pub fn bounds_of(rects: impl IntoIterator<Item = Rect>) -> Rect {
    let mut rects = rects.into_iter();
    let Some(first) = rects.next() else { return Rect::default() };
    rects.fold(first, |acc, r| {
        let (x0, y0) = (acc.min_x().min(r.min_x()), acc.min_y().min(r.min_y()));
        let (x1, y1) = (acc.max_x().max(r.max_x()), acc.max_y().max(r.max_y()));
        Rect::new((x0, y0), (x1 - x0, y1 - y0))
    })
}

/// What a release of the mouse was.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Release {
    /// No press began in the view.
    None,
    /// The end of a pan.
    Panned,
    /// A click (where it was pressed).
    Click(Point),
}

/// What covers a diagram's area along its sides (screen pixels): a bar of controls along
/// its bottom, a panel over its right. Fitting and centering use what's left of it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

/// How a diagram is looked at: the diagram-space point at the area's top left (`pan`), the
/// zoom, the screen's scale, where the view is (a toolbar `top` logical pixels high over
/// the diagram's area, what covers its sides), and a press being told from a drag.
#[derive(Debug, Clone, Default)]
pub struct Viewport {
    pub pan: Point,
    pub zoom: f32,
    pub scale: f32,
    pub bounds: Rect,
    /// The toolbar's height (logical pixels).
    pub top: f32,
    /// What the view draws over the area's sides (none by default).
    pub insets: Insets,
    /// Fitted at the next paint (a new layout).
    pub fit_pending: bool,
    pub press: Option<Point>,
    pub moved: bool,
}

impl Viewport {
    /// A viewport under a toolbar `top` logical pixels high.
    pub fn new(top: f32) -> Self {
        Self { top, zoom: 1.0, ..Self::default() }
    }

    /// Diagram → screen pixels.
    pub fn k(&self) -> f32 {
        self.zoom.max(0.05) * self.scale
    }

    /// The area under the toolbar.
    pub fn area(&self) -> Rect {
        let top = (self.top * self.scale).round();
        Rect::new(
            (self.bounds.min_x(), self.bounds.min_y() + top),
            (self.bounds.size.width, (self.bounds.size.height - top).max(0.0)),
        )
    }

    /// The area left in view by its [`Insets`] (the whole area when they'd leave too
    /// little of it).
    pub fn visible(&self) -> Rect {
        let a = self.area();
        let i = self.insets;
        let (w, h) = (a.size.width - i.left - i.right, a.size.height - i.top - i.bottom);
        if w < 120.0 * self.scale || h < 80.0 * self.scale {
            return a;
        }
        Rect::new((a.min_x() + i.left, a.min_y() + i.top), (w, h))
    }

    pub fn to_screen(&self, p: Point) -> Point {
        let a = self.area();
        let k = self.k();
        Point::new(a.min_x() + (p.x - self.pan.x) * k, a.min_y() + (p.y - self.pan.y) * k)
    }

    /// A screen point in diagram space.
    pub fn to_diagram(&self, p: Point) -> Point {
        let a = self.area();
        let k = self.k();
        Point::new(self.pan.x + (p.x - a.min_x()) / k, self.pan.y + (p.y - a.min_y()) / k)
    }

    pub fn rect_to_screen(&self, r: Rect) -> Rect {
        let a = self.to_screen(Point::new(r.min_x(), r.min_y()));
        let k = self.k();
        Rect::new(
            (a.x.round(), a.y.round()),
            ((r.size.width * k).round(), (r.size.height * k).round()),
        )
    }

    /// Fits `bounds` in what's [`visible`](Self::visible), zoomed between `min` and `max`;
    /// when even `min` is too small to keep it readable, it's shown around `focus` instead
    /// (if given).
    pub fn fit(&mut self, bounds: Rect, focus: Option<Rect>, (min, max): (f32, f32)) {
        let b = bounds;
        let (a, v) = (self.area(), self.visible());
        if b.size.width <= 0.0 || v.size.width <= 0.0 || self.scale <= 0.0 {
            return;
        }
        let (view_w, view_h) = (v.size.width / self.scale, v.size.height / self.scale);
        let fit = ((view_w - 80.0) / b.size.width).min((view_h - 60.0) / b.size.height);
        self.zoom = fit.clamp(min, max);
        let center = match focus.filter(|_| fit < min) {
            Some(focus) => focus,
            None => b,
        };
        // How far the visible part starts into the area (diagram pixels at zoom 1).
        let (off_x, off_y) =
            ((v.min_x() - a.min_x()) / self.scale, (v.min_y() - a.min_y()) / self.scale);
        self.pan = Point::new(
            center.min_x() + center.size.width / 2.0 - view_w / self.zoom / 2.0 - off_x / self.zoom,
            center.min_y() + center.size.height / 2.0
                - view_h / self.zoom / 2.0
                - off_y / self.zoom,
        );
        self.fit_pending = false;
    }

    /// Pans so `r` is in the middle of what's [`visible`](Self::visible) (the zoom kept).
    pub fn center_on(&mut self, r: Rect) {
        let (a, v) = (self.area(), self.visible());
        if self.scale <= 0.0 {
            return;
        }
        let k = self.k();
        let (view_w, view_h) = (v.size.width / k, v.size.height / k);
        let (off_x, off_y) = ((v.min_x() - a.min_x()) / k, (v.min_y() - a.min_y()) / k);
        self.pan = Point::new(
            r.min_x() + r.size.width / 2.0 - view_w / 2.0 - off_x,
            r.min_y() + r.size.height / 2.0 - view_h / 2.0 - off_y,
        );
    }

    /// Zooms by `factor` around screen point `at`, within `min`..`max`. `false`: no change.
    pub fn zoom_at(&mut self, factor: f32, at: Point, (min, max): (f32, f32)) -> bool {
        let before = self.zoom;
        let zoom = (self.zoom * factor).clamp(min, max);
        if (zoom - before).abs() < f32::EPSILON {
            return false;
        }
        let a = self.area();
        let (k0, k1) = (before * self.scale, zoom * self.scale);
        let gx = self.pan.x + (at.x - a.min_x()) / k0;
        let gy = self.pan.y + (at.y - a.min_y()) / k0;
        self.pan = Point::new(gx - (at.x - a.min_x()) / k1, gy - (at.y - a.min_y()) / k1);
        self.zoom = zoom;
        true
    }

    /// Back to 100%, around the middle of what's visible.
    pub fn reset_zoom(&mut self, min: f32, max: f32) -> bool {
        let a = self.visible();
        let center = Point::new(a.min_x() + a.size.width / 2.0, a.min_y() + a.size.height / 2.0);
        self.zoom_at(1.0 / self.zoom.max(0.05), center, (min, max))
    }

    /// Scrolled by screen pixels.
    pub fn scroll(&mut self, dx: f32, dy: f32) {
        let k = self.k();
        self.pan = Point::new(self.pan.x + dx / k, self.pan.y + dy / k);
    }

    /// The mouse pressed at `p`: a click at release, unless it moves (a pan).
    pub fn press(&mut self, p: Point) {
        self.press = Some(p);
        self.moved = false;
    }

    /// The mouse dragged to `p`: past a few pixels, the diagram follows it. `true` if it
    /// moved.
    pub fn drag(&mut self, p: Point) -> bool {
        let Some(from) = self.press else { return false };
        if !self.moved && (p.x - from.x).hypot(p.y - from.y) < 4.0 * self.scale {
            return false;
        }
        self.moved = true;
        let k = self.k();
        self.pan = Point::new(self.pan.x - (p.x - from.x) / k, self.pan.y - (p.y - from.y) / k);
        self.press = Some(p);
        true
    }

    /// The mouse released: a click, the end of a pan, or nothing pressed.
    pub fn release(&mut self) -> Release {
        let Some(at) = self.press.take() else { return Release::None };
        if std::mem::take(&mut self.moved) {
            return Release::Panned;
        }
        Release::Click(at)
    }
}

/// What was looked at before (← goes back to it).
#[derive(Debug, Clone)]
pub struct History<T>(Vec<T>);

impl<T> Default for History<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> History<T> {
    pub fn push(&mut self, item: T) {
        self.0.push(item);
    }

    pub fn pop(&mut self) -> Option<T> {
        self.0.pop()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn items(&self) -> &[T] {
        &self.0
    }
}

/// The cards' fonts at scale `k`: the title, the line under it (and "more"), the rows.
#[derive(Debug, Clone)]
pub struct CardFonts {
    pub title: Font,
    pub sub: Font,
    pub row: Font,
}

impl CardFonts {
    pub fn new(p: &Palette, k: f32) -> Self {
        Self {
            title: Font::new(p.ui_font.clone(), (p.ui_font_size * k).round().max(6.0))
                .with_weight(Font::SEMIBOLD),
            sub: Font::new(p.ui_font.clone(), ((p.ui_font_size - 2.5) * k).round().max(5.0)),
            row: Font::new(p.code_font.clone(), ((p.code_font_size - 1.5) * k).round().max(5.0)),
        }
    }
}

/// How a card looks: the one the diagram is about (raised, outlined in the accent),
/// under the mouse, or muted (something the diagram only names: not indexed, not read).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CardLook {
    pub focus: bool,
    pub hovered: bool,
    pub muted: bool,
}

/// A card's frame at screen rectangle `r` (`k`: diagram → screen; `zoom` and `scale` for
/// the focused one's shadow and border).
pub fn card_frame(
    (layer, ds): (&mut Layer, &Ctx<'_>),
    (r, look): (Rect, CardLook),
    ((k, zoom), scale): ((f32, f32), f32),
) {
    let p = ds.palette;
    let rad = (10.0 * k).round();
    if look.focus {
        ds::surface((layer, ds), r, (ds::Elevation::Medium, 10.0 * zoom));
    }
    let fill = if look.muted { p.text.with_alpha(0.025) } else { p.editor_background };
    let border = if look.focus {
        p.accent
    } else if look.hovered {
        p.accent.with_alpha(0.6)
    } else {
        p.card_border
    };
    let bw = if look.focus { (2.0 * scale).round() } else { ds.line() };
    layer.quad(Quad::filled(r, fill).rounded(rad).bordered(bw, border));
}

/// What a card's header shows: a badge (its letter and color), the title, and the line
/// under it (none: the title alone, centered).
#[derive(Debug, Clone, Copy)]
pub struct Header<'a> {
    pub glyph: &'a str,
    pub color: Rgba,
    pub title: &'a str,
    pub subtitle: &'a str,
    /// The title muted (something only named).
    pub muted: bool,
}

/// A card's header at the top of screen rectangle `r`: its badge, title and subtitle.
/// Returns its rectangle.
pub fn card_header(
    pen: Pen<'_, '_>,
    (fonts, header): (&CardFonts, Header<'_>),
    (r, k): (Rect, f32),
) -> Rect {
    let Pen { layer, text, ds, .. } = pen;
    let p = ds.palette;
    let rect = Rect::new((r.min_x(), r.min_y()), (r.size.width, (HEADER_H * k).round()));
    let bs = (20.0 * k).round();
    let badge =
        Rect::new((r.min_x() + 10.0 * k, rect.min_y() + (rect.size.height - bs) / 2.0), (bs, bs));
    layer.quad(Quad::filled(badge, header.color.with_alpha(0.16)).rounded((5.0 * k).round()));
    let glyph_font =
        Font::new(p.ui_font.clone(), (bs * 0.6).round().max(5.0)).with_weight(Font::BOLD);
    let g = text.shape_line(header.glyph, &glyph_font);
    draw_text(
        layer,
        (
            &g,
            (
                (badge.min_x() + (badge.size.width - g.width) / 2.0).round(),
                ds::optical_baseline(badge.min_y(), badge.size.height, &glyph_font),
            ),
            header.color,
        ),
    );
    let tx = badge.max_x() + 8.0 * k;
    let max = r.max_x() - tx - 10.0 * k;
    let name = ds::ellipsize(text, (header.title, &fonts.title), max);
    let shaped = text.shape_line(&name, &fonts.title);
    let (name_y, sub_y) = if header.subtitle.is_empty() {
        (ds::optical_baseline(rect.min_y(), rect.size.height, &fonts.title), 0.0)
    } else {
        (rect.min_y() + rect.size.height * 0.48, rect.min_y() + rect.size.height * 0.82)
    };
    let name_color = if header.muted { p.text_muted } else { p.text };
    draw_text(layer, (&shaped, (tx.round(), name_y.round()), name_color));
    if !header.subtitle.is_empty() {
        let sub = ds::ellipsize_start(text, (header.subtitle, &fonts.sub), max);
        let shaped = text.shape_line(&sub, &fonts.sub);
        draw_text(layer, (&shaped, (tx.round(), sub_y.round()), p.text_muted));
    }
    rect
}

/// The line under a card's header: the cards' border at this alpha.
const HEADER_RULE: f32 = 0.7;

/// The line between a card's header and its rows.
pub fn header_divider((layer, ds): (&mut Layer, &Ctx<'_>), r: Rect, header: Rect) {
    let line = ds.palette.card_border.with_alpha(HEADER_RULE);
    crate::ds::Divider::across((r.min_x(), r.max_x()), header.max_y())
        .color(line)
        .paint((layer, ds));
}

/// What a card's row shows: a mark before it (`+`, a key), its label, and a detail on its
/// right (a type, what a key points to).
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    pub mark: &'a str,
    pub mark_color: Rgba,
    pub label: &'a str,
    pub color: Rgba,
    pub detail: Option<(&'a str, Rgba)>,
    pub hovered: bool,
}

/// A row of the card at screen rectangle `r`, its top at `y`, `row_h` high. Returns its
/// rectangle (where a click on it lands) and where its label starts.
pub fn card_row(
    pen: Pen<'_, '_>,
    (font, row): (&Font, Row<'_>),
    (r, (y, row_h), k): (Rect, (f32, f32), f32),
) -> (Rect, f32) {
    let Pen { layer, text, ds, .. } = pen;
    let p = ds.palette;
    let rect = Rect::new((r.min_x() + ds.line(), y), (r.size.width - 2.0 * ds.line(), row_h));
    if row.hovered {
        layer.quad(Quad::filled(rect, p.text.with_alpha(0.06)));
    }
    let base = ds::optical_baseline(rect.min_y(), rect.size.height, font);
    let mx = r.min_x() + 12.0 * k;
    if !row.mark.is_empty() {
        let mark = text.shape_line(row.mark, font);
        draw_text(layer, (&mark, (mx.round(), base), row.mark_color));
    }
    let lx = mx + 14.0 * k;
    let mut max = r.max_x() - lx - 10.0 * k;
    if let Some((detail, color)) = row.detail {
        // The detail gives way to the label when the card is narrow.
        let cut = ds::ellipsize(text, (detail, font), max * 0.45);
        let shaped = text.shape_line(&cut, font);
        let dx = r.max_x() - 10.0 * k - shaped.width;
        draw_text(layer, (&shaped, (dx.round(), base), color));
        max -= shaped.width + 8.0 * k;
    }
    let label = ds::ellipsize(text, (row.label, font), max);
    let shaped = text.shape_line(&label, font);
    draw_text(layer, (&shaped, (lx.round(), base), row.color));
    (rect, lx)
}

/// The last row of a card listing only some: how many more there are.
pub fn more_row(
    pen: Pen<'_, '_>,
    (font, label): (&Font, &str),
    (r, (y, row_h), k): (Rect, (f32, f32), f32),
) {
    let Pen { layer, text, ds, .. } = pen;
    let shaped = text.shape_line(label, font);
    let base = ds::optical_baseline(y, row_h, font);
    draw_text(layer, (&shaped, ((r.min_x() + 26.0 * k).round(), base), ds.palette.text_muted));
}

/// How an edge ends at its target.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Head {
    /// Nothing: the line meets the card.
    None,
    /// A triangle; hollow (its inside `fill`) or filled.
    Arrow { hollow: Option<Rgba> },
}

impl<K> Edge<K> {
    /// How far `p` is from it (diagram space).
    pub fn distance(&self, p: Point) -> f32 {
        distance_to_polyline(p, &self.points)
    }
}

#[cfg(test)]
#[path = "../tests/unit/diagram.rs"]
mod tests;
