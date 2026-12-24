//! An icicle (a flame graph drawn top down: [`Icicle`]): a tree's nodes as bars, a level a
//! row, each as wide as its value in all (a profile's step: its time with its children's)
//! within its parent, its children under it from the left — so what's left of a parent
//! uncovered is its own part. Its color is the caller's (a heat), a node may be outlined (a
//! problem) and carry a sign. Children worth more than their parent (rounding, parallel
//! workers) are scaled into it, marked approximate; bars under [`MIN_PX`] next to one
//! another are joined into one "…".
//!
//! A click chooses a node and zooms into it (its subtree the whole width); its band on top
//! says the way down (each step clickable, ← back) and what width and color mean; a time
//! axis says where the values fall. Keys: ↑ the parent, ↓ the widest child, ← → its
//! siblings, ↵ zooms in, ⌫ / Esc back, Home all. The bars are laid out once per width,
//! nodes and zoom ([`kernel::Memo`]); a frame draws only the rows in view.

mod input;
mod paint;
use icons::Icons;
use kernel::{Memo, Point, Rect, Rgba};
use render_api::{Quad, Scene};
use text_layout::{Font, TextSystem};
use ui_kit::{draw_icon, draw_text};

use crate::ds::{self, Ctx};
use crate::palette::Palette;
use crate::severity::contrast;
use crate::tooltip::Tip;
use crate::tree_table::Ink;
use crate::viewer::ViewerKey;

/// Bars narrower than this (logical pixels) are joined with their narrow neighbours.
pub const MIN_PX: f32 = 2.0;
/// A level's row and the band on top (logical pixels).
pub const ROW_H: f32 = 24.0;
pub const BAND_H: f32 = crate::tree_table::HEADER_H;
/// The time axis under the band (logical pixels).
pub const AXIS_H: f32 = 20.0;
/// The height of the band's buttons (back, the crumbs), and the back's width (logical
/// pixels).
const BAND_BUTTON_H: f32 = 22.0;
const BACK_W: f32 = crate::ds::button_size::COMPACT;
/// A bar's words on its heat's fill, whatever the theme (the fills are the heat's own): a
/// warm near-black and a warm near-white, the one that reads better taken.
const INKS: (Rgba, Rgba) = (Rgba::rgb(0x1c1b1a), Rgba::rgb(0xf4f2ee));

/// A node: its parent, its value in all and its own, what it says (its label, a detail
/// after it), its fill, an outline and a sign (a problem), its tooltip.
#[derive(Debug, Clone, PartialEq)]
pub struct IcicleNode {
    pub parent: Option<usize>,
    pub value: f64,
    pub self_value: f64,
    pub label: String,
    pub detail: String,
    pub tone: Ink,
    pub mark: Option<Ink>,
    pub sign: Option<&'static str>,
    pub tip: String,
}

/// A bar laid out: its node (`None`: `merged` narrow ones joined), its level under the one
/// zoomed into, where it starts and its width (pixels), its value, scaled into its parent.
#[derive(Debug, Clone, PartialEq)]
pub struct IcicleCell {
    pub node: Option<usize>,
    pub merged: Vec<usize>,
    pub depth: usize,
    pub x: f32,
    pub w: f32,
    pub value: f64,
    pub approx: bool,
}

/// What the band and the merged bars say (the caller's words).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct IcicleLabels {
    /// The first crumb (the whole tree).
    pub all: String,
    pub back: String,
    /// What width and color mean.
    pub legend: String,
    /// A merged bar's tooltip, `{count}` its nodes.
    pub merged: String,
    /// Said when nothing has a value.
    pub empty: String,
    /// Added to the tooltip of a bar scaled into its parent.
    pub approx: String,
}

/// Rows of siblings laid out one after another: the bars found, and the nodes still to follow
/// down (a node, its left, its width, its depth).
struct Placing<'a> {
    nodes: &'a [IcicleNode],
    /// Narrower than this (pixels), a bar joins its narrow neighbours.
    min: f32,
    out: Vec<IcicleCell>,
    stack: Vec<(usize, f32, f32, usize)>,
}

impl Placing<'_> {
    /// A row of siblings placed from `x0` with `k` pixels per unit, at `depth` (`approx`:
    /// scaled into their parent).
    fn place(&mut self, row: &[usize], (x0, k): (f32, f64), (depth, approx): (usize, bool)) {
        let mut x = x0;
        let mut narrow: Vec<usize> = Vec::new();
        let mut narrow_x = x;
        for &i in row {
            let w = (self.nodes[i].value.max(0.0) * k) as f32;
            if w < self.min {
                if narrow.is_empty() {
                    narrow_x = x;
                }
                narrow.push(i);
                x += w;
                continue;
            }
            self.join(&mut narrow, (narrow_x, x), (depth, approx));
            self.out.push(IcicleCell {
                node: Some(i),
                merged: Vec::new(),
                depth,
                x,
                w,
                value: self.nodes[i].value,
                approx,
            });
            self.stack.push((i, x, w, depth));
            x += w;
        }
        self.join(&mut narrow, (narrow_x, x), (depth, approx));
    }

    /// The narrow ones next to one another from `from` to `to`, as one bar (one alone: its
    /// own), not followed down.
    fn join(
        &mut self,
        narrow: &mut Vec<usize>,
        (from, to): (f32, f32),
        (depth, approx): (usize, bool),
    ) {
        if narrow.is_empty() {
            return;
        }
        let value = narrow.iter().map(|&i| self.nodes[i].value.max(0.0)).sum();
        let one = narrow.len() == 1;
        self.out.push(IcicleCell {
            node: one.then(|| narrow[0]),
            merged: if one { Vec::new() } else { std::mem::take(narrow) },
            depth,
            x: from,
            w: to - from,
            value,
            approx,
        });
        narrow.clear();
    }
}

/// The bars of `nodes` in `width` pixels: from `focus` (the whole width) or every root (by
/// their values), each node's children under it from its left, as wide as their values —
/// scaled into it when they're worth more (`approx`) —, the narrow ones (under `min`) next
/// to one another joined into one bar and not followed down.
pub fn layout(
    (nodes, children, roots): (&[IcicleNode], &[Vec<usize>], &[usize]),
    focus: Option<usize>,
    (width, min): (f32, f32),
) -> Vec<IcicleCell> {
    let tops: Vec<usize> = match focus {
        Some(f) if f < nodes.len() => vec![f],
        _ => roots.iter().copied().filter(|&r| r < nodes.len()).collect(),
    };
    let total: f64 = tops.iter().map(|&r| nodes[r].value.max(0.0)).sum();
    if total <= 0.0 || width <= 0.0 {
        return Vec::new();
    }
    let mut placing = Placing { nodes, min, out: Vec::new(), stack: Vec::new() };
    placing.place(&tops, (0.0, f64::from(width) / total), (0, false));
    while let Some((i, x, w, depth)) = placing.stack.pop() {
        let kids = &children[i];
        if kids.is_empty() {
            continue;
        }
        let sum: f64 = kids.iter().map(|&c| nodes[c].value.max(0.0)).sum();
        let own = nodes[i].value.max(0.0);
        // Worth more than their parent: scaled into it.
        let approx = sum > own * (1.0 + 1e-9) && sum > 0.0;
        let basis = if approx { sum } else { own };
        if basis <= 0.0 {
            continue;
        }
        placing.place(kids, (x, f64::from(w) / basis), (depth + 1, approx));
    }
    let mut out = placing.out;
    out.sort_by(|a, b| a.depth.cmp(&b.depth).then(a.x.total_cmp(&b.x)));
    out
}

/// What a click on the icicle meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IcicleEvent {
    /// A node chosen (and zoomed into when it has children).
    Selected(usize),
    /// The zoom changed (a crumb, back).
    Zoomed,
}

/// A part of it under the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hit {
    Cell(usize),
    Back,
    Crumb(Option<usize>),
}

/// An icicle (see the module's doc).
#[derive(Debug, Default)]
pub struct Icicle {
    nodes: Vec<IcicleNode>,
    children: Vec<Vec<usize>>,
    roots: Vec<usize>,
    generation: u64,
    focus: Option<usize>,
    history: Vec<Option<usize>>,
    selected: Option<usize>,
    hover: Option<Hit>,
    cells: Memo<(u64, u32, Option<usize>), Vec<IcicleCell>>,
    labels: IcicleLabels,
    format: Option<fn(f64) -> String>,
    // The geometry last drawn (physical pixels).
    scale: f32,
    bounds: Rect,
    chart: Rect,
    row_h: f32,
    scroll: f32,
    crumbs: Vec<(Rect, Hit)>,
    /// The crumbs' nodes (`None`: all), a buffer kept from frame to frame.
    crumb_path: Vec<Option<usize>>,
    /// What it did last as a control (a press), taken by its view.
    event: Option<IcicleEvent>,
}

impl Icicle {
    pub fn new() -> Self {
        Self { scale: 1.0, ..Self::default() }
    }

    /// Its nodes replaced (each one's parent before it or not: any order), the zoom and the
    /// choice kept when they're still nodes.
    pub fn set_nodes(&mut self, nodes: Vec<IcicleNode>) {
        let n = nodes.len();
        let mut children = vec![Vec::new(); n];
        let mut roots = Vec::new();
        for (i, node) in nodes.iter().enumerate() {
            match node.parent.filter(|&p| p < n && p != i) {
                Some(p) => children[p].push(i),
                None => roots.push(i),
            }
        }
        self.nodes = nodes;
        self.children = children;
        self.roots = roots;
        self.generation += 1;
        if self.focus.is_some_and(|f| f >= n) {
            self.focus = None;
            self.history.clear();
        }
        if self.selected.is_some_and(|s| s >= n) {
            self.selected = None;
        }
    }

    pub fn set_labels(&mut self, labels: IcicleLabels) {
        self.labels = labels;
    }

    /// How values are written (the axis, the tooltips of merged bars).
    pub fn set_format(&mut self, format: fn(f64) -> String) {
        self.format = Some(format);
    }

    pub fn nodes(&self) -> &[IcicleNode] {
        &self.nodes
    }

    /// The node zoomed into (`None`: the whole tree).
    pub fn focus(&self) -> Option<usize> {
        self.focus
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    /// The way from the top to the node zoomed into.
    pub fn path(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = self.focus;
        while let Some(i) = at {
            out.push(i);
            at = self.nodes.get(i).and_then(|n| n.parent);
        }
        out.reverse();
        out
    }

    /// Zoomed into `node` (`None`: all); `true` if it changed.
    pub fn zoom_to(&mut self, node: Option<usize>) -> bool {
        let node = node.filter(|&n| n < self.nodes.len());
        if node == self.focus {
            return false;
        }
        self.history.push(self.focus);
        self.focus = node;
        self.scroll = 0.0;
        true
    }

    /// Back to the zoom before; `false`: none.
    pub fn back(&mut self) -> bool {
        match self.history.pop() {
            Some(focus) => {
                self.focus = focus;
                self.scroll = 0.0;
                true
            }
            None if self.focus.is_some() => {
                self.focus = None;
                true
            }
            None => false,
        }
    }

    /// `node` is `ancestor` or under it.
    fn is_under(&self, node: usize, ancestor: usize) -> bool {
        let mut at = Some(node);
        while let Some(i) = at {
            if i == ancestor {
                return true;
            }
            at = self.nodes.get(i).and_then(|n| n.parent);
        }
        false
    }

    /// `node` chosen (from another view too): out of the zoom, the zoom goes back to the
    /// whole tree.
    pub fn select(&mut self, node: Option<usize>) {
        let node = node.filter(|&n| n < self.nodes.len());
        if let (Some(n), Some(f)) = (node, self.focus)
            && !self.is_under(n, f)
        {
            self.history.push(self.focus);
            self.focus = None;
        }
        self.selected = node;
    }

    /// The bars for `width` pixels (worked out once per nodes, width and zoom).
    pub fn cells(&mut self, width: f32) -> &[IcicleCell] {
        let key = (self.generation, width.to_bits(), self.focus);
        let (nodes, children, roots, focus) =
            (&self.nodes, &self.children, &self.roots, self.focus);
        let min = MIN_PX * self.scale;
        self.cells.get_or_update(key, || layout((nodes, children, roots), focus, (width, min)))
    }

    fn cells_cached(&self) -> &[IcicleCell] {
        self.cells.value().map_or(&[], Vec::as_slice)
    }

    /// A bar's rectangle on screen.
    fn cell_rect(&self, c: &IcicleCell) -> Rect {
        let y = self.chart.min_y() + c.depth as f32 * self.row_h - self.scroll;
        Rect::new((self.chart.min_x() + c.x, y), (c.w, self.row_h))
    }

    fn hit(&self, p: Point) -> Option<Hit> {
        if let Some((_, h)) = self.crumbs.iter().find(|(r, _)| r.contains(p)) {
            return Some(*h);
        }
        if !self.chart.contains(p) {
            return None;
        }
        let cells = self.cells_cached();
        cells.iter().position(|c| self.cell_rect(c).contains(p)).map(Hit::Cell)
    }

    /// The node whose bar is at `p` (a merged one: none).
    pub fn node_at(&self, p: Point) -> Option<usize> {
        match self.hit(p)? {
            Hit::Cell(i) => self.cells_cached().get(i)?.node,
            _ => None,
        }
    }

    // ─── Input ───

    // ─── Drawing ───
}

/// `r` grown by `by` on every side.
fn diagram_inflate(r: Rect, by: f32) -> Rect {
    crate::diagram::inflate(r, by)
}

/// A step of 1, 2 or 5 times a power of ten, at least `raw`.
pub fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let power = 10f64.powf(raw.log10().floor());
    let f = raw / power;
    let nice = if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * power
}

/// What an icicle is drawn with.
pub struct IciclePaint<'a> {
    pub bounds: Rect,
    pub scale: f32,
    pub text: &'a mut TextSystem,
    pub scene: &'a mut Scene,
    pub palette: &'a Palette,
    pub icons: &'a Icons,
    /// What of it shows (a page scrolled under it): what's outside is cut off. `None`: all
    /// of `bounds`.
    pub clip: Option<Rect>,
}

/// `r` cut to `clip` (nothing of it when they don't meet).
fn cut(r: Rect, clip: Option<Rect>) -> Rect {
    match clip {
        None => r,
        Some(c) => r.intersect(&c).unwrap_or(Rect::new((r.min_x(), r.min_y()), (0.0, 0.0))),
    }
}

impl std::fmt::Debug for IciclePaint<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IciclePaint").field("bounds", &self.bounds).finish_non_exhaustive()
    }
}

impl Icicle {
    /// What it did last as a control ([`crate::control::Control`]): a node chosen, a zoom.
    pub fn take_event(&mut self) -> Option<IcicleEvent> {
        self.event.take()
    }
}

/// A flame graph as a form's control: a press chooses a bar (or a crumb, back), the wheel
/// goes down its levels, with the focus the keys walk it; its tooltip says a bar's time.
impl crate::control::Control for Icicle {
    fn area(&self) -> Option<Rect> {
        Some(self.bounds).filter(|b| b.size.width > 0.0)
    }

    fn press(&mut self, p: Point, _clicks: u32) -> crate::control::Press {
        self.event = Icicle::press(self, p);
        crate::control::Press::Took
    }

    fn hover(&mut self, p: Option<Point>) -> bool {
        match p {
            Some(p) => Icicle::hover(self, p),
            None => self.leave(),
        }
    }

    fn cursor(&self, p: Point) -> Option<crate::ViewerCursor> {
        self.node_at(p).map(|_| crate::ViewerCursor::Pointer)
    }

    fn scroll(&mut self, _dx: f32, dy: f32) -> bool {
        Icicle::scroll(self, dy)
    }

    fn focusable(&self) -> bool {
        true
    }

    fn key(&mut self, key: ViewerKey, _reach: crate::tools::panel::KeyReach) -> bool {
        Icicle::key(self, key)
    }

    fn tooltip(&self, p: Point) -> Option<Tip> {
        self.tooltip_at(p)
    }
}

#[cfg(test)]
#[path = "../tests/unit/icicle.rs"]
mod tests;
