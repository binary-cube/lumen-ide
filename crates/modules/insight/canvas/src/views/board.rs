//! The canvas' state: its cards and code lines, its hits, its navigation, the dots along its edges.

use crate::*;

/// What is under the mouse.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Hit {
    Mode(Mode),
    ZoomOut,
    ZoomIn,
    Fit,
    /// Any card: moved by dragging it (a simple click does nothing else).
    Card(CardKind),
    /// The ↗ button of a file card (not the center one): centers the canvas on it.
    File(usize),
    /// The ↗ button of the center file: opens it.
    FocusHeader,
    /// A declaration (row in the center file or its code card).
    Symbol(usize),
    /// The ↗ button of the selected declaration: opens it in the editor.
    Open {
        line: u32,
    },
    /// Code of the selected declaration: editing on the canvas.
    Edit,
    /// The "Jump to file or function" field (⌘K; its × is the field's own).
    SearchField,
    /// A search result (index in the list).
    SearchResult(usize),
}

/// Where a file card's rows go: the card, their left edge and height, the code's font.
pub(crate) struct CardLines {
    pub(crate) r: Rect,
    pub(crate) x0: f32,
    pub(crate) row_h: f32,
    pub(crate) code_font: Font,
}

/// Where a function card's code was drawn: its top, left edge and bottom, the rows' height
/// and font, whether it's the text being edited.
pub(crate) struct CodeLines {
    pub(crate) top: f32,
    pub(crate) x: f32,
    pub(crate) bottom: f32,
    pub(crate) row_h: f32,
    pub(crate) font: Font,
    pub(crate) editing: bool,
}

/// Side length of the ↗ button in card headers (at zoom 1).
pub(crate) const NAV: f32 = 26.0;

#[derive(Debug)]
pub(crate) struct Canvas {
    pub(crate) graph: Option<Arc<DepGraph>>,
    pub(crate) mode: Mode,
    pub(crate) selected: Option<usize>,
    pub(crate) layout: Option<Layout>,
    /// Top-left corner of the view, in canvas coordinates.
    pub(crate) pan: Point,
    pub(crate) zoom: f32,
    pub(crate) fit_pending: bool,
    pub(crate) bounds: Rect,
    pub(crate) scale: f32,
    pub(crate) hits: Vec<(Rect, Hit)>,
    pub(crate) hover: Option<Hit>,
    pub(crate) press: Option<Point>,
    /// How many clicks in a row the last press was (two select a word in the search).
    pub(crate) clicks: u32,
    /// The card being dragged: last point and whether it moved (else, on release, a click).
    pub(crate) moving: Option<(CardKind, Point, bool)>,
    /// Each edge's dots and bounding box, kept under its shape (its ends, width and dashes
    /// at the zoom drawn): dragging a card makes again only the dots of its own edges.
    pub(crate) edge_dots: Vec<(EdgeShape, EdgeDots)>,
    /// How far the user moved each card (canvas coordinates).
    pub(crate) offsets: HashMap<CardKind, Point>,
    pub(crate) search: Option<search::Search>,
    pub(crate) editing: Option<edit::CodeEdit>,
    /// What the keys asked (see [`keys`]): a search result to jump to, the cards laid out
    /// again, the edit ended.
    pub(crate) search_chosen: Option<Option<usize>>,
    pub(crate) edit_relaid: bool,
    pub(crate) edit_finished: bool,
    /// Its controls' state of use (see [`Canvas::with_controls`]).
    pub(crate) controls: ui_components::control::Controls,
    /// Action produced by keys, picked up by the app.
    pub(crate) pending: Option<ViewerAction>,
    /// Builds its graphs.
    pub(crate) builder: graph::Builder,
    /// An edit was sent to the app: the graph is built again once it's applied (the next
    /// look), centered there.
    pub(crate) rebuild: Option<(PathBuf, Option<u32>)>,
}

impl Canvas {
    /// A canvas whose graph reads the project's sources through `sources` (the module's
    /// infrastructure).
    pub fn new(sources: std::sync::Arc<dyn canvas_domain::Sources>) -> Self {
        Self { builder: graph::Builder::new(sources), ..Self::default() }
    }
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            graph: None,
            mode: Mode::Functions,
            selected: None,
            layout: None,
            pan: Point::new(0.0, 0.0),
            zoom: 1.0,
            fit_pending: true,
            bounds: Rect::default(),
            scale: 1.0,
            hits: Vec::new(),
            hover: None,
            press: None,
            clicks: 1,
            moving: None,
            edge_dots: Vec::new(),
            offsets: HashMap::new(),
            search: None,
            editing: None,
            search_chosen: None,
            edit_relaid: false,
            edit_finished: false,
            controls: ui_components::control::Controls::default(),
            pending: None,
            builder: graph::Builder::default(),
            rebuild: None,
        }
    }
}

impl Canvas {
    /// Canvas point → screen (physical pixels).
    pub(crate) fn to_screen(&self, p: Point) -> Point {
        let k = self.zoom * self.scale;
        Point::new(
            self.bounds.min_x() + (p.x - self.pan.x) * k,
            self.bounds.min_y() + (p.y - self.pan.y) * k,
        )
    }

    pub(crate) fn rect_to_screen(&self, r: Rect) -> Rect {
        let a = self.to_screen(Point::new(r.min_x(), r.min_y()));
        let k = self.zoom * self.scale;
        Rect::new(
            (a.x.round(), a.y.round()),
            ((r.size.width * k).round(), (r.size.height * k).round()),
        )
    }

    pub(crate) fn relayout(&mut self) {
        let lines = self.editing.as_ref().map(edit::CodeEdit::line_count);
        self.layout = self.graph.as_ref().map(|g| {
            let mut layout = Layout::new(g, self.mode, (self.selected, lines));
            layout.shift(&self.offsets);
            layout
        });
    }

    /// Fits the graph in the view (zoom between 0.35 and 1).
    pub(crate) fn fit(&mut self) {
        let Some(layout) = &self.layout else { return };
        let b = layout.bounds;
        let view_w = self.bounds.size.width / self.scale;
        let view_h = (self.bounds.size.height / self.scale - 80.0).max(100.0);
        let zoom =
            ((view_w - 80.0) / b.size.width).min((view_h - 40.0) / b.size.height).clamp(0.35, 1.0);
        self.zoom = zoom;
        self.pan = Point::new(
            b.min_x() + b.size.width / 2.0 - view_w / zoom / 2.0,
            b.min_y() + b.size.height / 2.0 - (view_h / zoom) / 2.0 - 10.0 / zoom,
        );
        self.fit_pending = false;
    }

    /// Zoom around screen point `at`.
    pub(crate) fn zoom_at(&mut self, factor: f32, at: Point) -> bool {
        let before = self.zoom;
        let zoom = (self.zoom * factor).clamp(0.25, 2.0);
        if (zoom - before).abs() < f32::EPSILON {
            return false;
        }
        let k0 = before * self.scale;
        let k1 = zoom * self.scale;
        let gx = self.pan.x + (at.x - self.bounds.min_x()) / k0;
        let gy = self.pan.y + (at.y - self.bounds.min_y()) / k0;
        self.pan = Point::new(
            gx - (at.x - self.bounds.min_x()) / k1,
            gy - (at.y - self.bounds.min_y()) / k1,
        );
        self.zoom = zoom;
        true
    }

    pub(crate) fn center(&self) -> Point {
        Point::new(
            self.bounds.min_x() + self.bounds.size.width / 2.0,
            self.bounds.min_y() + self.bounds.size.height / 2.0,
        )
    }

    /// Jump to entry `i` in the catalog: the canvas centers on its file.
    pub(crate) fn jump(&mut self, i: usize) -> Option<ViewerAction> {
        let entry = self.graph.as_ref()?.catalog.get(i)?;
        let (path, line) = (entry.path.clone(), entry.line);
        self.builder.request(path, line);
        None
    }

    /// Shows `graph`: the declaration at the cursor (or the first method) selected.
    pub(crate) fn show(&mut self, graph: Arc<DepGraph>) {
        let graph = &graph;
        let focus = &graph.files[graph.focus];
        self.selected = graph
            .cursor_line
            .and_then(|line| {
                focus
                    .symbols
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| {
                        s.line <= line
                            && line <= s.end_line
                            && matches!(
                                s.kind,
                                code_intelligence::SymbolKind::Method
                                    | code_intelligence::SymbolKind::Function
                            )
                    })
                    .min_by_key(|(_, s)| s.end_line - s.line)
                    .map(|(i, _)| i)
            })
            .or_else(|| {
                focus.symbols.iter().position(|s| {
                    matches!(
                        s.kind,
                        code_intelligence::SymbolKind::Method
                            | code_intelligence::SymbolKind::Function
                    )
                })
            });
        self.editing = None;
        self.offsets.clear();
        self.graph = Some(Arc::clone(graph));
        self.relayout();
        self.fit_pending = true;
    }

    /// What takes its keys (the search while open, else the code being edited), the first
    /// open one with the focus.
    pub(crate) fn with_controls<R>(
        &mut self,
        f: impl FnOnce(
            &mut ui_components::control::Controls,
            &mut [&mut dyn ui_components::control::Control],
        ) -> R,
    ) -> R {
        let catalog = self.graph.as_ref().map(|g| g.catalog.as_slice()).unwrap_or(&[]);
        let mut search =
            keys::SearchPart { search: &mut self.search, catalog, chosen: &mut self.search_chosen };
        let mut code = keys::EditPart {
            editing: &mut self.editing,
            relaid: &mut self.edit_relaid,
            finished: &mut self.edit_finished,
        };
        let mut parts: [&mut dyn ui_components::control::Control; 2] = [&mut search, &mut code];
        let open = parts.iter().position(|c| c.focusable());
        if self.controls.focused() != open {
            self.controls.focus(&mut parts, open);
        }
        f(&mut self.controls, &mut parts)
    }

    /// What a key or a text asked: the search's result jumped to (the search closed), the
    /// cards laid out again, the edit ended.
    pub(crate) fn follow_keys(&mut self) {
        if let Some(chosen) = self.search_chosen.take() {
            self.pending = chosen.and_then(|i| self.jump(i));
            self.search = None;
        }
        if std::mem::take(&mut self.edit_relaid) {
            self.relayout();
        }
        if std::mem::take(&mut self.edit_finished) {
            self.finish_edit();
        }
    }

    /// Ends editing: the new text (if changed) becomes an action for the app.
    pub(crate) fn finish_edit(&mut self) {
        if let Some(edit) = self.editing.take() {
            self.pending = edit.finish();
            self.relayout();
        }
    }

    pub(crate) fn hit(&self, p: Point) -> Option<Hit> {
        // The most recently added are on top (bottom bar, front cards).
        self.hits.iter().rev().find(|(r, _)| r.contains(p)).map(|(_, h)| h.clone())
    }
}

/// An edge's dots (zoomed canvas space) and their bounding box.
pub(crate) type EdgeDots = (Rect, Vec<Point>);

/// What an edge's dots are made from, in zoomed canvas space: its two ends, its width and
/// whether it's dashed (as bits: compared exactly).
pub(crate) type EdgeShape = [u32; 6];

/// The dots of edges `shapes`, those of `kept` reused where an edge's shape is the same at
/// the same place (a drag moves a few edges; the rest stay).
pub(crate) fn update_dots(kept: &mut Vec<(EdgeShape, EdgeDots)>, shapes: &[EdgeShape]) {
    kept.truncate(shapes.len());
    for (i, shape) in shapes.iter().enumerate() {
        if kept.get(i).is_some_and(|(s, _)| s == shape) {
            continue;
        }
        let f = |i: usize| f32::from_bits(shape[i]);
        let dots = paint::curve_dots(
            (Point::new(f(0), f(1)), Point::new(f(2), f(3))),
            (f(4), shape[5] != 0),
        );
        match kept.get_mut(i) {
            Some(slot) => *slot = (*shape, dots),
            None => kept.push((*shape, dots)),
        }
    }
}
