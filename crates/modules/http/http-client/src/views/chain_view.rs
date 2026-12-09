//! A `.http` file's requests as a graph (plan 77g): a card per request (its method, its
//! name, its latest run: the status and the time, a pulse while it runs), an edge from a
//! request to each one using its response (the variable it goes by on it), laid out in
//! levels left to right (the shared layered layout). Play runs the whole file in the order
//! its chain allows; Stop stops it; while a request runs, a dot flows along the edges into
//! it. A card clicked: its request in the file. Pan, zoom, fit as the other diagrams.
//!
//! The file is read and laid out on a worker ([`THREAD`]), never on the UI thread; the
//! requests' states are read once per change of the runs, not per frame.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use http_requests::HttpFile;
use kernel::{Point, Rect, Rgba};
use render_api::Quad;
use ui_components::diagram::{
    self, CardFonts, CardLook, Dir, EdgeStyle, Head, Header, Release, Viewport,
    layered::{self, Direction, EdgeSpec, Options},
};
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Pen, button_size};
use ui_components::{
    Viewer, ViewerAction, ViewerCursor, ViewerKind, ViewerPaint, ViewerProvider, WithHost,
};
use ui_kit::draw_text;

use crate::application::layout::{Layout, LayoutMessage};
use crate::runs::{RunState, Runs};
use reactive::{Seen, Store};

/// The extension its tab is opened by.
pub const EXTENSION: &str = "view-http-chain";
/// The toolbar's height (logical pixels).
const BAR: f32 = 40.0;
/// A card's size in the diagram (logical pixels).
const CARD: (f32, f32) = (240.0, diagram::HEADER_H + diagram::ROW_H + diagram::PAD);
/// The worker the file is read and laid out on.
pub use crate::application::layout::POOL as THREAD;

/// What the tab is opened with.
#[derive(Debug, Clone)]
pub struct ChainData {
    pub runs: Arc<Runs>,
    pub file: PathBuf,
    pub text: Arc<str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    Play,
    Stop,
    Fit,
}

/// The graph laid out.
#[derive(Debug, Default)]
struct Laid {
    cards: Vec<Rect>,
    /// From, to, its points (diagram space), its label and where it goes.
    edges: Vec<(usize, usize, Vec<Point>, String, Point)>,
    bounds: Rect,
}

/// A file read and laid out (on [`THREAD`]).
#[derive(Debug, Default)]
struct Graph {
    parsed: HttpFile,
    laid: Laid,
    /// Each request's label, as its runs go by.
    labels: Vec<String>,
    /// What each card writes that its runs don't change: its title, its method's letter,
    /// its request line.
    texts: Vec<CardText>,
}

#[derive(Debug, Default)]
struct CardText {
    title: String,
    glyph: String,
    line: String,
}

/// A card's state as it's written: its words and their tone.
#[derive(Debug, Clone, PartialEq)]
struct Status {
    words: String,
    tone: Tone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    Muted,
    Running,
    Good,
    Bad,
}

impl Status {
    fn of(state: Option<&RunState>) -> Self {
        let (words, tone) = match state {
            None => (i18n::t("http.not_run_yet"), Tone::Muted),
            Some(RunState::Running) => (i18n::t("http.running"), Tone::Running),
            Some(RunState::Failed(why)) => (why.clone(), Tone::Bad),
            Some(RunState::Done(o)) => {
                let r = &o.response;
                let tone = if r.status < 400 { Tone::Good } else { Tone::Bad };
                (format!("{} · {} ms", r.status, r.timings.total.as_millis()), tone)
            }
        };
        Self { words, tone }
    }

    fn color(&self, p: &ui_components::Palette) -> Rgba {
        match self.tone {
            Tone::Muted => p.text_muted,
            Tone::Running => p.accent,
            Tone::Good => p.vcs_added,
            Tone::Bad => p.danger,
        }
    }
}

impl Graph {
    fn of(text: &str) -> Self {
        let parsed = http_requests::parse(text);
        let laid = lay_out(&parsed);
        let labels = parsed.requests.iter().map(|r| r.label()).collect();
        let texts = parsed
            .requests
            .iter()
            .map(|r| CardText {
                title: r.name.clone().unwrap_or_else(|| r.url.clone()),
                glyph: r.method.chars().take(1).collect(),
                line: format!("{} {}", r.method, r.url),
            })
            .collect();
        Self { parsed, laid, labels, texts }
    }
}

#[derive(Default)]
pub struct ChainView {
    data: Option<ChainData>,
    /// The file's text and its graph ([`Layout`]: the one shown stays until the new one is
    /// ready), and the graph last taken.
    layout: Store<Layout<Graph>>,
    graph: Arc<Graph>,
    seen: Seen,
    /// Each request's latest run, read when the runs change, and how its card says it.
    states: Vec<Option<RunState>>,
    statuses: Vec<Status>,
    /// Its runs and its layouts wake the app (its paint's waker given them).
    followed: bool,
    viewport: Viewport,
    hits: Vec<(Rect, Tool)>,
    hover_tool: Option<Tool>,
    hover_card: Option<usize>,
    action: Option<ViewerAction>,
    opened: Option<Instant>,
    /// The runs' generation last drawn.
    generation: u64,
}

impl std::fmt::Debug for ChainView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChainView")
            .field("requests", &self.graph.parsed.requests.len())
            .finish_non_exhaustive()
    }
}

/// A variable's label on its edge: what of the response it takes.
fn edge_label(variable: &str) -> String {
    variable.split_once(".response.").map_or(variable, |(_, rest)| rest).to_owned()
}

/// `parsed` laid out: levels left to right, the edges routed square from a card's right side
/// to the next one's left (the shared lines are axis-aligned).
fn lay_out(parsed: &HttpFile) -> Laid {
    let edges = http_requests::chain::edges(parsed);
    let sizes = vec![CARD; parsed.requests.len()];
    let specs: Vec<EdgeSpec> = edges
        .iter()
        .map(|(from, to, _)| EdgeSpec { from: *from, to: *to, min_len: 1, label: None })
        .collect();
    let placed = layered::layout(
        &sizes,
        &specs,
        Options { direction: Direction::Right, node_gap: 36.0, rank_gap: 90.0 },
    );
    let cards = placed.nodes.clone();
    let (outs, ins) = ports(&cards, &edges);
    let mut routed = Vec::new();
    for (((from, to, variable), edge), (out_y, in_y)) in
        edges.into_iter().zip(&placed.edges).zip(outs.into_iter().zip(ins))
    {
        let (a, b) = (cards[from], cards[to]);
        let start = Point::new(a.max_x(), out_y);
        let end = Point::new(b.min_x(), in_y);
        // Through the layout's hidden points (in the gaps between the cards), square: each
        // step across at its middle, so a long edge goes around the cards between.
        let mut through = vec![start];
        through
            .extend(edge.points.iter().skip(1).take(edge.points.len().saturating_sub(2)).copied());
        through.push(end);
        let mut points = vec![start];
        for pair in through.windows(2) {
            let (p, q) = (pair[0], pair[1]);
            if (p.y - q.y).abs() > 0.5 {
                let mid = (p.x + q.x) / 2.0;
                points.push(Point::new(mid, p.y));
                points.push(Point::new(mid, q.y));
            }
            points.push(q);
        }
        points.dedup_by(|a, b| (a.x - b.x).abs() < 0.5 && (a.y - b.y).abs() < 0.5);
        // Its label just before its arrow, above the line.
        let label = Point::new(end.x - 8.0, end.y - 12.0);
        routed.push((from, to, points, edge_label(&variable), label));
    }
    let bounds = diagram::bounds_of(cards.iter().copied());
    Laid { cards, edges: routed, bounds }
}

/// Where each edge leaves its card and reaches the other (their heights): a card's edges
/// spread along its side, ordered by the other end's height, so none share a point (nor their
/// labels, just before the arrow).
fn ports(cards: &[Rect], edges: &[(usize, usize, String)]) -> (Vec<f32>, Vec<f32>) {
    let centre = |i: usize| cards[i].min_y() + cards[i].size.height / 2.0;
    let spread = |card: usize, mine: &[usize], other: &dyn Fn(usize) -> usize| {
        let mut order = mine.to_vec();
        order.sort_by(|a, b| centre(other(*a)).total_cmp(&centre(other(*b))));
        let r = cards[card];
        let n = order.len() as f32;
        order
            .into_iter()
            .enumerate()
            .map(|(k, e)| (e, r.min_y() + r.size.height * (k as f32 + 1.0) / (n + 1.0)))
            .collect::<Vec<_>>()
    };
    let mut outs = vec![0.0; edges.len()];
    let mut ins = vec![0.0; edges.len()];
    for card in 0..cards.len() {
        let leaving: Vec<usize> = (0..edges.len()).filter(|e| edges[*e].0 == card).collect();
        for (e, y) in spread(card, &leaving, &|e| edges[e].1) {
            outs[e] = y;
        }
        let arriving: Vec<usize> = (0..edges.len()).filter(|e| edges[*e].1 == card).collect();
        for (e, y) in spread(card, &arriving, &|e| edges[e].0) {
            ins[e] = y;
        }
    }
    (outs, ins)
}

/// Where along `points` (a polyline) a fraction `t` (0–1) of its length is.
fn along(points: &[Point], t: f32) -> Point {
    let lengths: Vec<f32> =
        points.windows(2).map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y)).collect();
    let total: f32 = lengths.iter().sum();
    let mut left = total * t.clamp(0.0, 1.0);
    for (pair, len) in points.windows(2).zip(&lengths) {
        if left <= *len && *len > 0.0 {
            let f = left / len;
            return Point::new(
                pair[0].x + (pair[1].x - pair[0].x) * f,
                pair[0].y + (pair[1].y - pair[0].y) * f,
            );
        }
        left -= len;
    }
    points.last().copied().unwrap_or(Point::new(0.0, 0.0))
}

impl ChainView {
    /// The latest run's state of request `i` of the file.
    fn state_of(&self, i: usize) -> Option<&RunState> {
        self.states.get(i)?.as_ref()
    }

    fn running(&self) -> bool {
        self.states.iter().any(|s| matches!(s, Some(RunState::Running)))
    }

    /// The requests' states read again (the runs changed, or the graph did).
    fn read_states(&mut self) {
        self.states = match &self.data {
            Some(data) => {
                let (file, labels) = (&data.file, &self.graph.labels);
                data.runs.with_shown(|s| {
                    crate::application::runs_query::states(s.runs.get(), (file, labels))
                })
            }
            None => Vec::new(),
        };
        self.statuses = self.states.iter().map(|s| Status::of(s.as_ref())).collect();
    }

    /// The graph laid out, if it's ready: shown, fitted the first time.
    fn take_built(&mut self) -> bool {
        self.layout.drain();
        if !self.seen.changed(self.layout.model().laid.stamp()) {
            return false;
        }
        let Some(graph) = self.layout.model().laid.get().clone() else { return false };
        self.graph = graph;
        self.viewport.fit_pending = true;
        self.read_states();
        true
    }

    /// `text` laid out on [`THREAD`]: the graph arrives by a poll (the one shown till then).
    fn build(&mut self, text: Arc<str>) {
        self.layout.send(LayoutMessage::Lay(text, Graph::of));
        self.layout.drain();
    }

    fn press_tool(&mut self, tool: Tool) {
        let Some(data) = self.data.clone() else { return };
        match tool {
            // The file as the editor has it now (edited since the tab opened, perhaps): run,
            // and the graph laid out again from it if it changed.
            Tool::Play => {
                // The text a Play finds changed: laid out again (the same: nothing).
                let layout = self.layout.inbox();
                let shown = self.layout.model().text.get().clone();
                self.action = Some(ViewerAction::WithHost(WithHost::once(move |host| {
                    let text: Arc<str> = match host.file_text(&data.file) {
                        Some(text) => text.into(),
                        None => shown.unwrap_or_else(|| Arc::clone(&data.text)),
                    };
                    crate::job::run_graph(&data.runs, &data.file, &text);
                    layout.send(LayoutMessage::Lay(text, Graph::of));
                })));
            }
            Tool::Stop => {
                data.runs.stop(&data.file);
            }
            Tool::Fit => self.viewport.fit_pending = true,
        }
    }
}

impl Viewer for ChainView {
    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<ChainData>() else { return };
        self.data = Some(data.clone());
        self.viewport = Viewport::new(BAR);
        self.build(Arc::clone(&data.text));
    }

    fn paint(&mut self, mut ctx: ViewerPaint<'_>) {
        self.paint_view(ctx.lend());
        self.frames().ask(ctx.scene, "http-chain");
    }

    /// Its graph got laid out, or its runs changed (a request started or ended).
    fn poll(&mut self) -> bool {
        let built = self.take_built();
        let generation = self.data.as_ref().map_or(0, |d| d.runs.with_shown(|s| s.generation()));
        let changed = generation != self.generation;
        self.generation = generation;
        if changed {
            self.read_states();
        }
        built || changed
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        self.viewport.scroll(dx, dy);
        true
    }

    fn drag(&mut self, p: Point) -> bool {
        self.viewport.drag(p)
    }

    fn click(&mut self, _p: Point) -> Option<ViewerAction> {
        let Release::Click(at) = self.viewport.release() else { return None };
        let point = self.viewport.to_diagram(at);
        let i = self.graph.laid.cards.iter().position(|r| r.contains(point))?;
        let data = self.data.as_ref()?;
        let line = self.graph.parsed.requests.get(i)?.line;
        Some(ViewerAction::Open(workbench_model::FileOpening::of(data.file.clone()).at(line, None)))
    }

    fn hover(&mut self, p: Point) -> bool {
        let tool = self.hits.iter().find(|(r, _)| r.contains(p)).map(|(_, t)| *t);
        let point = self.viewport.to_diagram(p);
        let card = self.graph.laid.cards.iter().position(|r| r.contains(point));
        let changed = tool != self.hover_tool || card != self.hover_card;
        self.hover_tool = tool;
        self.hover_card = card;
        changed
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.action.take()
    }

    fn upkeep(&self) -> Option<&dyn ui_components::Upkeep> {
        Some(self)
    }

    fn upkeep_mut(&mut self) -> Option<&mut dyn ui_components::Upkeep> {
        Some(self)
    }

    fn zoomable(&self) -> Option<&dyn ui_components::Zoomable> {
        Some(self)
    }

    fn zoomable_mut(&mut self) -> Option<&mut dyn ui_components::Zoomable> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }
}

fn data_title(data: Option<&ChainData>) -> String {
    let name = data
        .and_then(|d| d.file.file_name())
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    i18n::tr!("http.chain_title", file = name.as_str())
}

/// The graph's tab.
#[derive(Debug, Default)]
pub struct ChainProvider;

impl ViewerProvider for ChainProvider {
    fn id(&self) -> &'static str {
        "http-chain"
    }

    fn kind(&self, path: &std::path::Path) -> Option<ViewerKind> {
        path.extension().is_some_and(|e| e == EXTENSION).then_some(ViewerKind::Replace)
    }

    fn open(&self, _path: &std::path::Path) -> std::io::Result<Box<dyn Viewer>> {
        Ok(Box::new(ChainView::default()))
    }
}

mod capabilities;
mod paint;
#[cfg(test)]
#[path = "../../tests/unit/views/chain_view.rs"]
mod tests;
