//! The Structure panel: the file's outline at the cursor, its usages, its rows' labels kept, how it's drawn and what it answers.

use crate::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;
use ui_components::list_view::ListEvent;

/// How many usages are shown (the rest: "N more places").
pub(crate) const MAX_USAGES: usize = 8;
/// The declaration's block under the mouse: its fill's alpha of the text.
pub(crate) const DECLARATION_HOVER: f32 = 0.035;

/// The declaration at the cursor.
#[derive(Debug, Default)]
pub(crate) struct AtCursor {
    /// The header, in colored pieces (`None` = the text color).
    pub(crate) runs: Vec<(String, Option<Rgba>)>,
    pub(crate) meta: String,
    pub(crate) offset: usize,
}

#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) label: String,
    pub(crate) glyph: &'static str,
    pub(crate) depth: usize,
    pub(crate) offset: usize,
    /// The symbol's index in the file (to mark the one at the cursor).
    pub(crate) symbol: usize,
    pub(crate) active: bool,
    pub(crate) private: bool,
    /// What's written on the declaration (PHP's attributes), dimmed after its name.
    pub(crate) note: Option<String>,
}

#[derive(Default)]
pub struct StructurePanel {
    pub(crate) at_cursor: Option<AtCursor>,
    /// `None`: still searching (or nothing to search for, see `at_cursor`).
    pub(crate) usages: Option<Vec<Usage>>,
    pub(crate) problems: Vec<Problem>,
    pub(crate) nodes: Vec<Node>,
    /// What the nodes were built from (the file's path and symbols, hashed): moving the
    /// cursor only moves the active row, the outline isn't rebuilt.
    pub(crate) outline_key: Option<u64>,
    pub(crate) active: Option<usize>,
    pub(crate) scroll_to_active: bool,
    pub(crate) scroll: f32,
    pub(crate) content_h: f32,
    pub(crate) bounds: Rect,
    /// Its scrollbar, hidden at rest (over its right padding).
    pub(crate) bar: ui_components::EdgeScrollbar,
    /// Its controls' state of use (see [`StructurePanel::with_controls`]).
    pub(crate) controls: Controls,
    pub(crate) targets: Vec<(Rect, ToolPanelAction)>,
    pub(crate) hover: Option<usize>,
    /// Bumped by every `update()`: what the header's wrapped lines were made from.
    pub(crate) header_generation: u64,
    /// The header's lines, for (`header_generation`, how many characters fit on a line).
    pub(crate) header_lines: Memo<(u64, usize), Vec<Line>>,
    /// The section titles in capitals, per interface language.
    pub(crate) titles: Memo<String, Titles>,
    /// The project's queries (its files, where a declaration is used).
    pub(crate) queries: Option<Arc<dyn workbench_model::ProjectQueries>>,
    /// The project's root, kept with its queries: a usage's path (relative) made whole.
    pub(crate) root: std::path::PathBuf,
    /// The usages of the declaration at the cursor, searched in the background.
    pub(crate) finder: usages::Usages,
    pub(crate) waker: Option<Arc<dyn Fn() + Send + Sync>>,
    /// What a key asked for (taken by the app).
    pub(crate) action: Option<ToolPanelAction>,
    /// The outline's rows as the shared tree shows them (chosen, hovered, the keys).
    pub(crate) outline: crate::views::outline::Outline,
    /// The row the keys or a click chose last, kept while the keyboard is elsewhere (the tree
    /// then shows the one at the cursor): the keys come back to it.
    pub(crate) kept: Option<usize>,
    /// The declarations folded, by name and level (found again when the outline is made anew).
    pub(crate) folded: std::collections::HashSet<(String, usize)>,
    /// One more each time the outline is made anew (what the tree's work is kept by).
    pub(crate) outline_generation: u64,
    /// Where the outline's rows start, from the content's top (physical pixels), and the
    /// area they were drawn in last.
    pub(crate) outline_at: f32,
    pub(crate) outline_area: Rect,
}

/// A header line: its colored pieces (`None` = the text color).
pub(crate) type Line = Vec<(String, Option<Rgba>)>;

/// The section titles, in capitals: at the cursor, used in, problems, the file's structure.
pub(crate) type Titles = [String; 4];

pub(crate) fn section_titles() -> Titles {
    ["structure.at_cursor", "structure.used_in", "structure.problems", "structure.outline"]
        .map(|key| t(key).to_uppercase())
}

/// What the outline depends on: the file and its symbols (names, kinds, positions).
pub(crate) fn outline_key(
    path: Option<&std::path::Path>,
    file: &code_intelligence::FileSymbols,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut hasher);
    for s in &file.symbols {
        (s.offset, s.range.end, s.name.as_ref(), s.detail.as_deref(), s.note.as_deref())
            .hash(&mut hasher);
        (std::mem::discriminant(&s.kind), std::mem::discriminant(&s.visibility)).hash(&mut hasher);
    }
    hasher.finish()
}

pub(crate) fn glyph(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Class => "C",
        SymbolKind::Interface => "I",
        SymbolKind::Trait => "T",
        SymbolKind::Enum => "E",
        SymbolKind::Function | SymbolKind::Method => "ƒ",
        SymbolKind::Property => "p",
        SymbolKind::Constant | SymbolKind::ClassConstant => "k",
        SymbolKind::EnumCase => "e",
        SymbolKind::CssClass => ".",
        SymbolKind::CssId => "#",
        SymbolKind::CssVariable => "–",
        SymbolKind::Mixin => "@",
        SymbolKind::Variable => "v",
        SymbolKind::Section => "§",
    }
}

/// Meta rows: `public · Car · lines 11–13`.
pub(crate) fn meta(s: &Symbol, line_of: &dyn Fn(usize) -> u32) -> String {
    let mut parts = Vec::new();
    if s.kind.is_member() {
        parts.push(
            match s.visibility {
                Visibility::Public => "public",
                Visibility::Protected => "protected",
                Visibility::Private => "private",
            }
            .to_owned(),
        );
        if s.is_static {
            parts.push("static".to_owned());
        }
    }
    if let Some(container) = &s.container {
        parts.push(code_intelligence::short_name(container).to_owned());
    }
    let start = line_of(s.range.start) + 1;
    let end = line_of(s.range.end.saturating_sub(1).max(s.range.start)) + 1;
    let count = (end - start + 1) as i64;
    parts.push(tr!("structure.lines", count = count, start = start as i64, end = end as i64));
    parts.join(" · ")
}

impl std::fmt::Debug for StructurePanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StructurePanel").field("nodes", &self.nodes.len()).finish_non_exhaustive()
    }
}

impl StructurePanel {
    /// The usages of the declaration at the cursor: searched when it's another one; none
    /// outside declarations.
    pub(crate) fn search_usages(&mut self, ctx: &PanelContext<'_>) {
        let Some(queries) = self.queries.clone() else {
            self.usages = None;
            return;
        };
        let root = queries.root();
        let current = ctx.file.and_then(|f| {
            let i = *code_intelligence::scope_at(f, ctx.cursor).last()?;
            Some((&f.symbols[i], f))
        });
        let query = current.map(|(s, f)| code_intelligence::usages::UsageQuery {
            name: s.name.to_string(),
            kind: s.kind,
            language: f.language.to_string(),
            declared_in: ctx.path.and_then(|p| p.strip_prefix(&root).ok()).map(Into::into),
            declared_line: s.line,
        });
        let outside = query.is_none();
        self.finder.request(&queries, query, self.waker.clone());
        self.usages =
            if outside { Some(Vec::new()) } else { self.finder.result().map(<[Usage]>::to_vec) };
    }
}

impl ToolPanel for StructurePanel {
    fn update(&mut self, ctx: &PanelContext<'_>) {
        let previous = self.active;
        self.header_generation = self.header_generation.wrapping_add(1);
        self.at_cursor = None;
        self.active = None;
        self.search_usages(ctx);
        let Some(file) = ctx.file else {
            self.nodes.clear();
            self.outline_generation = self.outline_generation.wrapping_add(1);
            self.outline_key = None;
            self.problems = ctx.problems.to_vec();
            return;
        };
        let chain = code_intelligence::scope_at(file, ctx.cursor);
        let current = chain.last().copied();
        if let Some(i) = current {
            let s = &file.symbols[i];
            let runs = match ctx.header {
                Some((header, colors)) => runs(header, colors),
                None => vec![(code_intelligence::label(s, ctx.sigil), None)],
            };
            self.at_cursor = Some(AtCursor { runs, meta: meta(s, ctx.line_of), offset: s.offset });
        }
        // Problems of the declaration at the cursor (or of the file, outside declarations).
        let scope = current.map(|i| file.symbols[i].range.clone());
        self.problems = ctx
            .problems
            .iter()
            .filter(|p| {
                scope.as_ref().is_none_or(|r| r.start <= p.range.start && p.range.start <= r.end)
            })
            .cloned()
            .collect();
        let key = outline_key(ctx.path, file);
        if self.outline_key != Some(key) {
            self.outline_key = Some(key);
            // The row chosen is a declaration, not a place: found again once the outline is
            // made anew.
            let chosen = self.chosen_declaration();
            self.nodes.clear();
            self.outline_generation = self.outline_generation.wrapping_add(1);
            for item in code_intelligence::outline(file) {
                let s = &file.symbols[item.index];
                self.nodes.push(Node {
                    label: code_intelligence::label(s, ctx.sigil),
                    glyph: glyph(s.kind),
                    depth: item.depth,
                    offset: s.offset,
                    symbol: item.index,
                    active: false,
                    private: s.visibility == Visibility::Private && s.kind.is_member(),
                    note: s.note.clone().map(String::from),
                });
            }
            self.choose_again(chosen);
            self.fold_again();
        }
        // The cursor only moves the active row.
        for (row, node) in self.nodes.iter_mut().enumerate() {
            node.active = Some(node.symbol) == current;
            if node.active {
                self.active = Some(row);
            }
        }
        if self.active != previous
            && let Some(active) = self.active
        {
            // The cursor moved into another declaration: shown, its classes opened.
            self.open_to(active);
            self.scroll_to_active = true;
        }
    }

    fn set_data(&mut self, data: &dyn std::any::Any) {
        if let Some(view) = data.downcast_ref::<workbench_model::ProjectView>() {
            self.queries.clone_from(&view.queries);
            self.root = self.queries.as_ref().map(|q| q.root()).unwrap_or_default();
        }
    }

    /// The usages found in the background.
    fn poll(&mut self) -> bool {
        if !self.finder.poll() {
            return false;
        }
        self.usages = self.finder.result().map(<[Usage]>::to_vec);
        true
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        // Whether it has the keyboard: the app's word (the row lit).
        self.outline.0.list_mut().cursor_mut().follow_focus(ctx.focused);
        self.follow_lit();
        if ctx.waker.is_some() {
            self.waker.clone_from(&ctx.waker);
        }
        self.bounds = ctx.bounds;
        let ds = Ctx::new(ctx.palette, ctx.scale);
        // The active structure row must be visible: a "dry" pass finds where it
        // lands, then it is drawn with the corrected scroll.
        if self.scroll_to_active {
            self.scroll_to_active = false;
            let mut dry = Scene::default();
            let active = self.layout(&mut ScenePen {
                scene: &mut dry,
                text: ctx.text,
                icons: ctx.icons,
                ds: &ds,
            });
            if let Some(r) = active {
                let view = ctx.bounds;
                let margin = ds.px(40.0);
                if r.min_y() < view.min_y() + margin || r.max_y() > view.max_y() - margin {
                    self.scroll += r.min_y() - (view.min_y() + view.size.height / 3.0);
                }
                self.clamp_scroll();
            }
        }
        self.layout(&mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds });
        self.bar.set_auto_hiding(true);
        let (b, content) = (self.bounds, self.content_h);
        self.bar.paint(ctx.scene, (ctx.palette, ctx.scale), (b, content, self.scroll.round()));
        // What the scrollbar wants of the frames (its fade), for the questions before the next.
        self.with_controls(|c, parts| c.settle(parts));
    }

    /// Its scrollbar fading, and the outline's next frame (a fold's slide wants every one).
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        let outline = self.outline.0.next_frame();
        match (self.controls.next_frame(), outline) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// A folder of the outline sliding open or shut: a frame each screen's refresh.
    fn is_animating(&self) -> bool {
        self.outline.0.is_animating()
    }

    fn drag(&mut self, p: Point) -> bool {
        self.with_controls(|c, parts| c.drag(parts, p)).is_some()
    }

    fn release(&mut self) -> bool {
        self.with_controls(|c, parts| c.release(parts)).is_some_and(|(_, changed)| changed)
    }

    fn scroll(&mut self, dy: f32) -> bool {
        let before = self.scroll;
        self.scroll += dy;
        self.clamp_scroll();
        self.scroll != before
    }

    fn click(&mut self, p: Point) -> Option<ToolPanelAction> {
        // Its scrollbar (when shown): scrolled there.
        if self.with_controls(|c, parts| c.press(parts, p, 1)).is_some() {
            return None;
        }
        if self.outline_area.contains(p) {
            let Self { outline, nodes, outline_generation, .. } = self;
            let source = crate::views::outline::OutlineRows {
                nodes,
                generation: *outline_generation,
                colors: (Rgba::TRANSPARENT, Rgba::TRANSPARENT),
            };
            return match outline.0.click(p, &source)? {
                ListEvent::Chosen(i) | ListEvent::Opened(i) => {
                    self.kept = Some(i);
                    self.nodes.get(i).map(|n| ToolPanelAction::Reveal(n.offset))
                }
                ListEvent::Toggled(i) => {
                    self.note_fold(i);
                    None
                }
                _ => None,
            };
        }
        let action = self.targets.iter().find(|(r, _)| r.contains(p)).map(|(_, a)| a.clone());
        if action.is_some() {
            self.choose_at();
        }
        action
    }

    /// Clicked into, it takes the keys (its rows move with the arrows).
    fn takes_keys(&self) -> bool {
        true
    }

    fn edit_key_with(
        &mut self,
        key: ui_components::ViewerKey,
        _reach: ui_components::KeyReach,
    ) -> bool {
        self.row_key(key)
    }

    fn focus_lost(&mut self) {
        self.outline.0.list_mut().focus_lost();
    }

    /// Letters typed on the outline: the next declaration whose name starts with them.
    fn text_on_rows(&mut self, text: &str) -> bool {
        self.type_ahead(text)
    }

    fn take_action(&mut self) -> Option<ToolPanelAction> {
        self.action.take()
    }

    /// A row revealed from the keys: the editor takes the keyboard.
    fn keeps_keyboard(&mut self) -> bool {
        self.outline.0.list_mut().keeps_keyboard()
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.targets.iter().position(|(r, _)| r.contains(p));
        let changed = hover != self.hover;
        self.hover = hover;
        let rows = match self.outline_area.contains(p) {
            true => self.outline.0.hover(p),
            false => self.outline.0.hover_out(),
        };
        self.with_controls(|c, parts| c.hover(parts, Some(p))) | changed | rows
    }

    fn clickable(&self, p: Point) -> bool {
        self.targets.iter().any(|(r, _)| r.contains(p))
            || (self.outline_area.contains(p)
                && self.outline.0.list().drawn().iter().any(|(r, _)| r.contains(p)))
    }
}

/// The header in colored pieces (the colors cover only part of the text).
pub(crate) fn runs(header: &str, colors: &[(Range<usize>, Rgba)]) -> Vec<(String, Option<Rgba>)> {
    let mut out = Vec::new();
    let mut at = 0;
    for (range, color) in colors {
        let (start, end) = (range.start.max(at), range.end.min(header.len()));
        if start >= end || !header.is_char_boundary(start) || !header.is_char_boundary(end) {
            continue;
        }
        if start > at {
            out.push((header[at..start].to_owned(), None));
        }
        out.push((header[start..end].to_owned(), Some(*color)));
        at = end;
    }
    if at < header.len() {
        out.push((header[at..].to_owned(), None));
    }
    out
}

impl StructurePanel {
    /// Its controls (the scrollbar with the scroll it moves), the topmost first.
    pub(crate) fn with_controls<R>(
        &mut self,
        f: impl FnOnce(&mut Controls, &mut [&mut dyn Control]) -> R,
    ) -> R {
        let mut outline = Thumb { bar: &mut self.bar, offset: &mut self.scroll };
        let mut parts: [&mut dyn Control; 1] = [&mut outline];
        f(&mut self.controls, &mut parts)
    }

    pub(crate) fn clamp_scroll(&mut self) {
        let max = (self.content_h - self.bounds.size.height).max(0.0);
        self.scroll = self.scroll.clamp(0.0, max);
    }

    pub(crate) fn target(&mut self, r: Rect, action: ToolPanelAction) -> bool {
        self.targets.push((r, action));
        self.hover == Some(self.targets.len() - 1)
    }

    /// Lays out and draws the content; returns the rect of the active structure row.
    pub(crate) fn layout(&mut self, pen: &mut ScenePen<'_, '_>) -> Option<Rect> {
        let ScenePen { scene, text, icons, ds: ctx } = pen.lend();
        self.targets.clear();
        let b = self.bounds;
        let px = |v: f32| ctx.px(v);
        let layer = scene.push_layer(Some(b));
        let pad = px(16.0);
        // Whole pixels, so text and boxes scroll in step (no jitter).
        let top = b.min_y() + px(14.0) - self.scroll.round();
        // Lent to the sections while they draw (they need `&mut self`), then put back.
        let mut titles = std::mem::take(&mut self.titles);
        let s = Sheet {
            ctx: *ctx,
            x0: b.min_x() + pad,
            width: (b.size.width - 2.0 * pad).max(0.0),
            body: ctx.ui_font(-0.5),
            small: ctx.ui_font(-1.5),
            code: ctx.code_font(-0.5),
            titles: titles.get_or_update(i18n::locale(), section_titles),
        };
        let mut pen = Pen { layer, text, icons, ds: ctx };
        let mut y = self.paint_at_cursor(&mut pen, &s, top);
        if self.at_cursor.is_some() {
            y = self.paint_used_in(&mut pen, &s, y);
        }
        if !self.problems.is_empty() {
            y = self.paint_problems(&mut pen, &s, y);
        }
        let (y, active) =
            self.paint_outline(&mut ScenePen { scene, text, icons, ds: ctx }, (&s, top), y);
        self.titles = titles;
        // The rows end the content (the tree's offset must reach their last one exactly); a
        // panel without them keeps a margin under its last section.
        let bottom = if self.nodes.is_empty() { px(16.0) } else { 0.0 };
        self.content_h = y - top + bottom;
        active
    }

    /// "Used in": a card per usage (file, folder, line), at most `MAX_USAGES`, or that the
    /// search runs / found none; returns the `y` below it.
    pub(crate) fn paint_used_in(
        &mut self,
        pen: &mut Pen<'_, '_>,
        s: &Sheet<'_>,
        mut y: f32,
    ) -> f32 {
        let Pen { layer, text, icons, .. } = pen.lend();
        let (ctx, x0) = (&s.ctx, s.x0);
        y += ctx.px(18.0);
        y = section(&mut Pen { layer, text, icons, ds: ctx }, (x0, y), &s.titles[1]);
        // Lent while the cards draw (they need `&mut self`), then put back.
        let usages = self.usages.take();
        let y = match &usages {
            None => muted_line(
                &mut Pen { layer, text, icons, ds: ctx },
                (x0, y),
                &t("structure.searching"),
            ),
            Some(usages) if usages.is_empty() => muted_line(
                &mut Pen { layer, text, icons, ds: ctx },
                (x0, y),
                &t("structure.no_usages"),
            ),
            Some(usages) => {
                for usage in usages.iter().take(MAX_USAGES) {
                    y = self.paint_usage((layer, text), (s, y), usage);
                }
                let total = usages.len();
                if total > MAX_USAGES {
                    let more = tr!("structure.more", count = (total - MAX_USAGES) as i64);
                    y = muted_line(&mut Pen { layer, text, icons, ds: ctx }, (x0, y), &more);
                }
                y
            }
        };
        self.usages = usages;
        y
    }
}

/// What the panel's sections draw with: the column (its left edge and width) and the fonts.
pub(crate) struct Sheet<'a> {
    pub(crate) ctx: Ctx<'a>,
    pub(crate) x0: f32,
    pub(crate) width: f32,
    pub(crate) body: Font,
    pub(crate) small: Font,
    pub(crate) code: Font,
    pub(crate) titles: &'a Titles,
}

/// A section title (already in capitals; small, dimmed); returns the `y` below it.
pub(crate) fn section(pen: &mut Pen<'_, '_>, (x, y): (f32, f32), title: &str) -> f32 {
    let Pen { layer, text, ds: ctx, .. } = pen.lend();
    let font = ctx.ui_font(-2.5).with_weight(Font::SEMIBOLD);
    let shaped = text.shape_line(title, &font);
    let h = ctx.px(22.0);
    draw_text(layer, (&shaped, (x, ds::optical_baseline(y, h, &font)), ctx.palette.text_muted));
    y + h + ctx.px(4.0)
}

pub(crate) fn muted_line(pen: &mut Pen<'_, '_>, (x, y): (f32, f32), s: &str) -> f32 {
    let Pen { layer, text, ds: ctx, .. } = pen.lend();
    let font = ctx.ui_font(-1.5);
    let shaped = text.shape_line(s, &font);
    let h = ctx.px(22.0);
    draw_text(layer, (&shaped, (x, ds::optical_baseline(y, h, &font)), ctx.palette.text_muted));
    y + h
}

/// How many characters of the (monospace) `font` fit on a line of `width` (at least 8).
pub(crate) fn line_chars(text: &mut TextSystem, font: &Font, width: f32) -> usize {
    let cell = text.shape_line("M", font).width.max(1.0);
    ((width / cell).floor() as usize).max(8)
}

/// Splits colored pieces into lines of at most `max` characters (the code font is
/// monospace: breaks by character count, preferably after `, ` or a space). At most 4 lines.
pub(crate) fn wrap(runs: &[(String, Option<Rgba>)], max: usize) -> Vec<Line> {
    let chars: Vec<(char, Option<Rgba>)> =
        runs.iter().flat_map(|(s, c)| s.chars().map(move |ch| (ch, *c))).collect();
    let mut lines = Vec::new();
    let mut start = 0;
    while start < chars.len() && lines.len() < 4 {
        let mut end = (start + max).min(chars.len());
        if end < chars.len()
            && let Some(space) = (start + 1..end).rev().find(|&i| chars[i].0 == ' ')
            && space > start + max / 3
        {
            end = space + 1;
        }
        let mut line: Line = Vec::new();
        for &(ch, color) in &chars[start..end] {
            match line.last_mut() {
                Some((s, c)) if *c == color => s.push(ch),
                _ => line.push((ch.to_string(), color)),
            }
        }
        lines.push(line);
        start = end;
    }
    lines
}
