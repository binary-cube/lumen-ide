//! The Markdown view's state: what it shows and holds, its selection, its corner buttons, the links and the task boxes it acts on.

use super::*;
use crate::application::layout_build::LayoutBuild;

pub(crate) struct MarkdownViewer {
    /// The file (a task ticked writes its text) and its directory (images, relative links).
    pub(crate) path: PathBuf,
    pub(crate) dir: PathBuf,
    pub(crate) source: String,
    pub(crate) version: u64,
    /// The text's words, counted for its version (the status bar's).
    pub(crate) words: std::cell::Cell<Option<(u64, usize)>>,
    pub(crate) layout: Option<Layout>,
    pub(crate) scroll: f32,
    pub(crate) bounds: Rect,
    /// The layout's caches and its builds (its model), and the layout built taken once.
    pub(crate) layout_model: reactive::Store<LayoutBuild>,
    pub(crate) built_seen: reactive::Seen,
    /// What painting looks up (the pictures' pixels, the diagrams' tiles).
    pub(crate) drawn: layout::Drawn,
    /// Something the layout depends on changed (a size, a highlight, a fold): built again.
    pub(crate) dirty: bool,
    /// The palette the layout was built with (its colors are in the layout): another theme
    /// builds it again.
    pub(crate) built_with: Option<ui_components::Palette>,
    /// The folds (`<details>`, folding callouts) turned the other way than written.
    pub(crate) toggled: HashSet<usize>,
    /// The mouse, in document coordinates (a code block's copy button shows under it).
    pub(crate) hover: Option<Point>,
    pub(crate) notifications: Vec<workbench_model::Notification>,
    /// A diagram's copy or save being made (from its menu), and the diagram right-clicked.
    pub(crate) export: Option<view::DiagramView>,
    pub(crate) waker: Option<Arc<dyn Fn() + Send + Sync>>,
    pub(crate) menu_diagram: Option<usize>,
    pub(crate) action: Option<ViewerAction>,
    /// Each code block's scroll across (by its place among those that scroll).
    pub(crate) code_scroll: std::collections::HashMap<usize, f32>,
    /// The bar across of the code block under the mouse, and which block it's for.
    pub(crate) hbar: Option<ui_components::Scrollbar>,
    pub(crate) hbar_block: Option<usize>,
    /// The text selected (offsets among the layout's runs), and the drag selecting it.
    pub(crate) selection: Option<Selection>,
    pub(crate) selecting: Option<Selecting>,
    /// When the last frame scrolled while a drag held the mouse near an edge.
    pub(crate) edge_tick: Option<std::time::Instant>,
    /// The document's scrollbar (hidden at rest, as the app's lists').
    pub(crate) vbar: ui_components::EdgeScrollbar,
    /// Its controls' state of use (see [`MarkdownViewer::with_controls`]).
    pub(crate) controls: Controls,
    /// A source line its text asked to be brought to the top, before it was laid out.
    pub(crate) sync_to: Option<f32>,
}

/// A drag selecting text: by what it grows, the press on a link or a diagram (followed
/// if the mouse doesn't move), where the mouse is (window coordinates).
pub(crate) struct Selecting {
    pub(crate) grain: Grain,
    pub(crate) pending: Option<(Point, Hit)>,
    pub(crate) last: Point,
}

/// What a drag selects by: characters, words (a double click's), blocks (a triple's);
/// with the first word or block.
#[derive(Clone, Copy)]
pub(crate) enum Grain {
    Char,
    Word(usize, usize),
    Block(usize, usize),
}

/// How close to the top or bottom a drag scrolls (logical pixels).
pub(crate) const EDGE: f32 = 28.0;

/// The place of the document's scrollbar among its controls (see
/// [`MarkdownViewer::with_controls`]).
pub(crate) const DOCUMENT_BAR: usize = 0;

impl MarkdownViewer {
    pub(crate) fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            dir: path.parent().map(Path::to_path_buf).unwrap_or_default(),
            source: String::new(),
            version: 0,
            words: std::cell::Cell::new(None),
            layout: None,
            scroll: 0.0,
            bounds: Rect::default(),
            layout_model: reactive::Store::default(),
            built_seen: reactive::Seen::new(),
            drawn: layout::Drawn::default(),
            dirty: false,
            built_with: None,
            toggled: HashSet::new(),
            hover: None,
            notifications: Vec::new(),
            export: None,
            waker: None,
            menu_diagram: None,
            action: None,
            code_scroll: std::collections::HashMap::new(),
            hbar: None,
            hbar_block: None,
            selection: None,
            selecting: None,
            edge_tick: None,
            vbar: ui_components::EdgeScrollbar::auto_hiding(),
            controls: Controls::default(),
            sync_to: None,
        }
    }

    pub(crate) fn max_scroll(&self) -> f32 {
        self.layout.as_ref().map_or(0.0, |l| (l.height - self.bounds.size.height).max(0.0))
    }

    /// An image about to be shown is lost (its pixels were only on the GPU, and the
    /// renderer freed the texture while it was out of sight): the layout is built again,
    /// which decodes it again.
    pub(crate) fn shows_lost_image(&self, layout: &Layout, b: Rect) -> bool {
        let dy = b.min_y() - self.scroll.round();
        layout.items.iter().any(|item| match item {
            Item::Image { rect, image } => {
                rect.max_y() + dy >= b.min_y() && rect.min_y() + dy <= b.max_y() && image.is_lost()
            }
            _ => false,
        })
    }

    /// `p` (window coordinates) in document coordinates.
    pub(crate) fn local(&self, p: Point) -> Point {
        let b = self.bounds;
        Point::new(p.x - b.min_x(), p.y - b.min_y() + self.scroll.round())
    }

    /// The copy button of the code block under the mouse: the block's index and the
    /// button (document coordinates).
    pub(crate) fn copy_button(&self) -> Option<(usize, Rect)> {
        let layout = self.layout.as_ref()?;
        let at = self.hover?;
        layout
            .code_blocks
            .iter()
            .position(|(r, _)| r.contains(at))
            .map(|i| (i, corner(layout.code_blocks[i].0, layout.scale)))
    }

    /// The "open larger" button of the diagram under the mouse.
    pub(crate) fn zoom_button(&self) -> Option<(usize, Rect)> {
        let layout = self.layout.as_ref()?;
        let at = self.hover?;
        layout
            .diagrams
            .iter()
            .position(|d| d.rect.contains(at))
            .map(|i| (i, corner(layout.diagrams[i].rect, layout.scale)))
    }

    /// What the menu and the modal of diagram `index` work on.
    pub(crate) fn diagram_request(&self, index: usize) -> Option<view::DiagramRequest> {
        let d = self.layout.as_ref()?.diagrams.get(index)?;
        Some(view::DiagramRequest {
            scene: Arc::clone(d.scene.as_ref()?),
            source: d.source.clone(),
            title: d.title.clone(),
            dir: self.dir.clone(),
        })
    }

    /// Diagram `index` opened larger, in the module's modal.
    pub(crate) fn open_diagram(&mut self, index: usize) -> Option<ViewerAction> {
        let request = self.diagram_request(index)?;
        let title = request.title.clone().unwrap_or_else(|| i18n::t("markdown.diagram_title"));
        Some(ViewerAction::OpenView(ui_components::OpenView::modal(
            title,
            view::EXTENSION,
            request,
        )))
    }
}

/// A floating button's room from its block's corner, and its icon (logical pixels).
pub(crate) const CORNER_INSET: f32 = 6.0;
pub(crate) const FLOATING_ICON: f32 = 14.0;

/// A block's corner button (document coordinates).
pub(crate) fn corner(r: Rect, s: f32) -> Rect {
    let side = (ds::button_size::MEDIUM * s).round();
    let inset = (CORNER_INSET * s).round();
    Rect::new((r.max_x() - side - inset, r.min_y() + inset), (side, side))
}

impl MarkdownViewer {
    /// Code block `block` that scrolls across: its view (document coordinates) and its
    /// scroll's measures.
    /// Its controls (the document's scrollbar, the bar across of the code block under the
    /// mouse or dragged), the topmost first.
    pub(crate) fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let block = self.hscroll_block().map(|(block, _, m)| (block, m));
        let mut document = Thumb { bar: &mut self.vbar, offset: &mut self.scroll };
        // Made once a block scrolling across was under the mouse; its scroll kept by block.
        let mut code = match (self.hbar.as_mut(), block) {
            (Some(bar), Some((block, metrics))) => Some(BarThumb {
                bar,
                metrics,
                offset: self.code_scroll.entry(block).or_insert(0.0),
            }),
            _ => None,
        };
        let mut parts: [&mut dyn Control; 2] = [&mut document, &mut code];
        f(&mut self.controls, &mut parts)
    }

    pub(crate) fn scroll_block(
        &self,
        block: usize,
    ) -> Option<(usize, Rect, ui_components::ScrollMetrics)> {
        let layout = self.layout.as_ref()?;
        layout.items.iter().find_map(|item| match item {
            Item::Scroll { view, block: b, content, room, .. } if *b == block => {
                let offset = self
                    .code_scroll
                    .get(b)
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, (content - room).max(0.0));
                Some((
                    *b,
                    *view,
                    ui_components::ScrollMetrics { content: *content, viewport: *room, offset },
                ))
            }
            _ => None,
        })
    }

    /// The code block that scrolls across under the mouse (or whose bar is being dragged).
    pub(crate) fn hscroll_block(&self) -> Option<(usize, Rect, ui_components::ScrollMetrics)> {
        if self.hbar.as_ref().is_some_and(ui_components::Scrollbar::is_dragging)
            && let Some(block) = self.hbar_block
        {
            return self.scroll_block(block);
        }
        let at = self.hover?;
        let layout = self.layout.as_ref()?;
        let block = layout.items.iter().find_map(|item| match item {
            Item::Scroll { view, block, .. } if view.contains(at) => Some(*block),
            _ => None,
        })?;
        self.scroll_block(block)
    }

    /// A diagram's copy or save from the menu: what it asks for, once made.
    pub(crate) fn settle(&mut self) {
        let Some(export) = &mut self.export else { return };
        let (action, notes) = export.settle();
        self.notifications.extend(notes);
        if action.is_some() {
            self.action = action;
        }
    }

    pub(crate) fn hit_at(&self, local: Point) -> Option<Hit> {
        let layout = self.layout.as_ref()?;
        layout.hits.iter().rev().find(|(r, _)| r.contains(local)).map(|(_, hit)| hit.clone())
    }

    /// A link clicked: an anchor of the document scrolls to it; relative links become
    /// absolute paths (opened in the editor).
    pub(crate) fn open_link(&mut self, url: &str) -> Option<ViewerAction> {
        if let Some(anchor) = url.strip_prefix('#') {
            let y = self.layout.as_ref()?.anchor(anchor)?;
            let margin = (12.0 * self.layout.as_ref().map_or(1.0, |l| l.scale)).round();
            self.scroll = (y - margin).clamp(0.0, self.max_scroll());
            return None;
        }
        if url.contains("://") || url.starts_with("mailto:") {
            return Some(ViewerAction::OpenLink(url.to_owned()));
        }
        let path = url.split('#').next().unwrap_or(url);
        let path = percent_decode(path);
        Some(ViewerAction::OpenLink(self.dir.join(path).to_string_lossy().into_owned()))
    }
}

/// `%20` and the like decoded (a link to `My%20File.md`).
pub(crate) fn percent_decode(s: &str) -> String {
    if !s.contains('%') {
        return s.to_owned();
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

/// The source with the task at `range` (its `[ ]` / `[x]`) ticked or unticked.
pub(crate) fn toggle_task(source: &str, range: std::ops::Range<usize>) -> Option<String> {
    let marker = source.get(range.clone())?;
    let open = marker.find('[')?;
    let at = range.start + open + 1;
    let current = source.get(at..at + 1)?;
    let new = if current == " " { "x" } else { " " };
    let mut text = String::with_capacity(source.len());
    text.push_str(&source[..at]);
    text.push_str(new);
    text.push_str(&source[at + 1..]);
    Some(text)
}
