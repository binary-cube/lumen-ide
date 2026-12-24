//! The completion list below the cursor: each suggestion with a kind badge (class,
//! method, property…), the name with matched letters highlighted, and the detail on the right.
//! A longer list scrolls (the wheel, the keys) with a scrollbar hidden at rest.

use crate::ds::space;
use ui_components::ds::Pen;

use code_intelligence::{CompletionItem, CompletionKind, Visibility};
use kernel::{Point, Rect, Rgba};
use text_layout::{Font, TextSystem};
use ui_components::EdgeScrollbar;
use ui_kit::{KeyHint, centered_baseline, draw_text, paint_key_hints};

use crate::ds;
use crate::palette::Palette;

/// How many rows are visible at once.
const VISIBLE: usize = 10;

#[derive(Debug, Default)]
pub struct CompletionPopup {
    open: bool,
    items: Vec<CompletionItem>,
    /// What the user typed (for highlighting the matched letters).
    query: String,
    selected: usize,
    first: usize,
    /// The cursor's bottom-left corner (physical pixels): the list appears below it.
    anchor: Point,
    caret_height: f32,
    viewport: Rect,
    scale: f32,
    rect: Rect,
    row_h: f32,
    /// The list's scrollbar, hidden at rest (over the rows' right edge: the layout stays).
    bar: EdgeScrollbar,
    /// What the wheel scrolled that doesn't make a whole row yet (physical pixels).
    wheel: f32,
    /// Its appearance when it opens (as a menu's: `look::POPOVER`).
    appear: kernel::anim::Appear,
    /// The extension of the file it completes in: a template's preview is colored by it.
    extension: String,
}

impl CompletionPopup {
    /// The suggestions shown, best first.
    pub fn items(&self) -> &[CompletionItem] {
        &self.items
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn show(
        &mut self,
        (items, query): (Vec<CompletionItem>, String),
        (caret, viewport, scale): (Rect, Rect, f32),
    ) {
        if items.is_empty() {
            self.close();
            return;
        }
        // Keep the selection on the same suggestion if the list was only filtered.
        let previous = self.selected().map(|i| i.label.clone());
        if !self.open {
            self.bar = EdgeScrollbar::auto_hiding();
            self.wheel = 0.0;
            self.appear.start(kernel::anim::look::POPOVER.time);
        }
        self.selected = previous.and_then(|l| items.iter().position(|i| i.label == l)).unwrap_or(0);
        self.items = items;
        self.query = query;
        self.first = 0;
        self.anchor = Point::new(caret.min_x(), caret.max_y());
        self.caret_height = caret.size.height;
        self.viewport = viewport;
        self.scale = scale;
        self.open = true;
        self.keep_visible();
    }

    /// The file it completes in (its extension, or its language's name).
    pub fn set_extension(&mut self, extension: &str) {
        if self.extension != extension {
            extension.clone_into(&mut self.extension);
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.items.clear();
    }

    pub fn selected(&self) -> Option<&CompletionItem> {
        self.items.get(self.selected).filter(|_| self.open)
    }

    pub fn move_selection(&mut self, delta: isize) {
        if self.items.is_empty() {
            return;
        }
        self.selected = ui_kit::step_index(self.selected, delta, self.items.len());
        self.keep_visible();
    }

    fn keep_visible(&mut self) {
        if self.selected < self.first {
            self.first = self.selected;
        } else if self.selected >= self.first + VISIBLE {
            self.first = self.selected + 1 - VISIBLE;
        }
    }

    pub fn contains(&self, p: Point) -> bool {
        self.open && self.rect.contains(p)
    }

    /// Where it's drawn, while open.
    pub fn bounds(&self) -> Option<Rect> {
        self.open.then_some(self.rect)
    }

    /// The row under point `p` (also selects it).
    pub fn click(&mut self, p: Point) -> Option<&CompletionItem> {
        if !self.contains(p) || self.row_h <= 0.0 {
            return None;
        }
        let row = ((p.y - self.rect.min_y() - (4.0 * self.scale).round()) / self.row_h)
            .floor()
            .max(0.0) as usize;
        if row >= self.items.len().min(VISIBLE) {
            return None;
        }
        let index = self.first + row;
        (index < self.items.len()).then(|| {
            self.selected = index;
            &self.items[index]
        })
    }

    pub fn scroll(&mut self, rows: isize) {
        let max = self.items.len().saturating_sub(VISIBLE) as isize;
        self.first = (self.first as isize + rows).clamp(0, max) as usize;
    }

    /// The wheel over the list (physical pixels, positive = down): whole rows at a time,
    /// the rest kept for the next turn. `true` if the list moved.
    pub fn scroll_by(&mut self, dy: f32) -> bool {
        if !self.open || self.row_h <= 0.0 {
            return false;
        }
        self.wheel += dy;
        let rows = (self.wheel / self.row_h).trunc();
        if rows == 0.0 {
            return false;
        }
        self.wheel -= rows * self.row_h;
        let before = self.first;
        self.scroll(rows as isize);
        if self.first == before {
            self.wheel = 0.0;
        }
        self.first != before
    }

    /// The list's top at `offset` pixels (from its scrollbar): the nearest row.
    fn scroll_to(&mut self, offset: f32) -> bool {
        let max = self.items.len().saturating_sub(VISIBLE);
        let first = ((offset / self.row_h.max(1.0)).round().max(0.0) as usize).min(max);
        let moved = first != self.first;
        self.first = first;
        moved
    }

    /// The mouse moved (anywhere: leaving it, its scrollbar narrows). `true`: redraw.
    pub fn hover(&mut self, p: Point) -> bool {
        self.open && self.bar.hover(p)
    }

    /// A press on the list's scrollbar: `true` if it took it (a drag follows).
    pub fn scrollbar_press(&mut self, p: Point) -> bool {
        if !self.contains(p) {
            return false;
        }
        let Some(offset) = self.bar.press(p) else { return false };
        self.scroll_to(offset);
        true
    }

    pub fn scrollbar_held(&self) -> bool {
        self.open && self.bar.is_dragging()
    }

    /// The held scrollbar's thumb dragged to `p`: `true` if the list moved.
    pub fn scrollbar_drag(&mut self, p: Point) -> bool {
        let Some(offset) = self.bar.drag(p) else { return false };
        self.scroll_to(offset)
    }

    /// The mouse released: `true` if the scrollbar was held.
    pub fn scrollbar_release(&mut self) -> bool {
        self.bar.release()
    }

    pub fn paint(&mut self, pen: &mut crate::ds::ScenePen<'_, '_>) {
        let crate::ds::ScenePen { scene, text, icons, ds } = pen.lend();
        let palette = ds.palette;
        if !self.open {
            return;
        }
        // Appearing: it asks for its own frames while it's drawn.
        if self.appear.animating() {
            scene.want_frame(kernel::time::now(), "completion");
        }
        let s = self.scale;
        let px = |v: f32| (v * s).round();
        let look = ListLook::new(text, (palette, s));
        self.row_h = px(ROW_H);
        let rows = self.items.len().min(VISIBLE);
        let footer_h = px(FOOTER_H);
        self.rect = self.place(text, &look, (rows, footer_h));
        let r = self.rect;

        let layer = scene.push_layer(None);
        let ctx = crate::ds::Ctx::new(palette, s).with_opacity(self.appear.value());
        crate::ds::surface((layer, &ctx), r, (crate::ds::Elevation::Medium, 8.0));

        let layer = scene.push_layer(Some(r));
        paint_footer((layer, text), (r, footer_h), &ctx);
        for (row, item) in self.items.iter().enumerate().skip(self.first).take(VISIBLE) {
            let top = r.min_y() + look.pad + (row - self.first) as f32 * self.row_h;
            let row_rect =
                Rect::new((r.min_x() + look.pad, top), (r.size.width - 2.0 * look.pad, self.row_h));
            let shown = ShownItem { item, selected: row == self.selected, query: &self.query };
            shown.paint((layer, text, icons), (&ctx, &look), row_rect);
        }
        // The scrollbar along the rows' right edge (nothing when they all fit).
        let list =
            Rect::new((r.min_x(), r.min_y() + look.pad), (r.size.width, rows as f32 * self.row_h));
        let content = self.items.len() as f32 * self.row_h;
        let offset = self.first as f32 * self.row_h;
        self.bar.paint(scene, (palette, s), (list, content, offset));
        // The chosen template's preview, beside the list.
        if let Some(item) =
            self.items.get(self.selected).filter(|i| crate::completion_preview::previewed(i))
        {
            let at = crate::completion_preview::PreviewAt {
                item,
                extension: &self.extension,
                beside: r,
                viewport: self.viewport,
                scale: s,
                opacity: self.appear.value(),
            };
            crate::completion_preview::paint((scene, text), palette, at);
        }
    }

    /// Where the list stands: as wide as its longest label and detail (between 280 and 560
    /// logical pixels), below the cursor, above it when it doesn't fit.
    fn place(
        &self,
        text: &mut TextSystem,
        look: &ListLook,
        (rows, footer_h): (usize, f32),
    ) -> Rect {
        let s = self.scale;
        let px = |v: f32| (v * s).round();
        let (font, small) = (&look.font, &look.small);
        let widest = self.items.iter().take(40).map(|i| {
            let label = text.shape_line(&i.label, font).width;
            let detail = i
                .detail
                .as_deref()
                .map_or(0.0, |d| text.shape_line(d, small).width.min(px(DETAIL_MAX_W)));
            label + detail
        });
        let content = widest.fold(0.0_f32, f32::max);
        let width = (content + px(POPUP_EXTRA))
            .clamp(px(POPUP_MIN_W), px(POPUP_MAX_W))
            .min(self.viewport.size.width - px(space::LG));
        let height = rows as f32 * self.row_h + 2.0 * look.pad + footer_h;
        let mut x = self.anchor.x - px(ANCHOR_LEFT);
        x = x
            .min(self.viewport.max_x() - width - px(space::SM))
            .max(self.viewport.min_x() + px(space::XS));
        let below = self.anchor.y + px(CARET_GAP);
        let y = if below + height > self.viewport.max_y() {
            self.anchor.y - self.caret_height - height - px(CARET_GAP)
        } else {
            below
        };
        Rect::new((x.round(), y.round()), (width.round(), height))
    }
}

/// The list's fonts, their metrics and its padding, at its scale.
struct ListLook {
    font: Font,
    small: Font,
    badge_font: Font,
    metrics: text_layout::FontMetrics,
    small_metrics: text_layout::FontMetrics,
    pad: f32,
}

impl ListLook {
    fn new(text: &mut TextSystem, (palette, s): (&Palette, f32)) -> Self {
        let px = |v: f32| (v * s).round();
        let font = Font::new(palette.code_font.clone(), px(palette.code_font_size));
        let small = Font::new(palette.ui_font.clone(), px(palette.ui_font_size - 1.0));
        let badge_font = Font::new(palette.ui_font.clone(), px(BADGE_FONT)).with_weight(Font::BOLD);
        let metrics = text.metrics(&font);
        let small_metrics = text.metrics(&small);
        Self { font, small, badge_font, metrics, small_metrics, pad: px(space::XS) }
    }
}

/// The footer with the navigation keys, across the list's bottom.
fn paint_footer(
    (layer, text): (&mut render_api::Layer, &mut TextSystem),
    (r, footer_h): (Rect, f32),
    ctx: &crate::ds::Ctx<'_>,
) {
    let (palette, s) = (ctx.palette, ctx.scale);
    let px = |v: f32| (v * s).round();
    let line = s.round().max(1.0);
    let foot = Rect::new((r.min_x(), r.max_y() - footer_h), (r.size.width, footer_h));
    crate::ds::Divider::across((foot.min_x(), foot.max_x()), foot.min_y()).paint((layer, ctx));
    let (choose, insert, close) =
        (i18n::t("keys.choose"), i18n::t("keys.insert"), i18n::t("keys.close"));
    let hints: &[KeyHint<'_>] = &[(&["↑", "↓"], &choose), (&["↵"], &insert), (&["esc"], &close)];
    let row = Rect::new(
        (foot.min_x() + px(FOOTER_INSET), foot.min_y() + line),
        (foot.size.width - px(FOOTER_INSET * 2.0), footer_h - line),
    );
    paint_key_hints((layer, text), (hints, row, &palette.key_hints(s)));
}

/// A suggestion as it's drawn: chosen or not, its matched letters by the query.
struct ShownItem<'a> {
    item: &'a CompletionItem,
    selected: bool,
    query: &'a str,
}

impl ShownItem<'_> {
    /// Its row: the highlight, its kind's badge (a dot for its visibility), its label with
    /// the matched letters accented, its detail on the right.
    fn paint(
        &self,
        (layer, text, icons): (&mut render_api::Layer, &mut TextSystem, &icons::Icons),
        (ctx, look): (&crate::ds::Ctx<'_>, &ListLook),
        row_rect: Rect,
    ) {
        let (palette, s) = (ctx.palette, ctx.scale);
        let px = |v: f32| (v * s).round();
        let (item, top, row_h) = (self.item, row_rect.min_y(), row_rect.size.height);
        ds::RowHighlight::new(self.selected, false)
            .selected_fill(palette.selection)
            .radius(ROW_RADIUS)
            .paint(layer, ctx, row_rect);
        // The kind badge: its letter on a square in its color.
        let (letter, color) = badge(item.kind, palette);
        let badge_rect = ds::Badge::new(letter)
            .color(color)
            .fill_alpha(KIND_FILL)
            .size(ds::BadgeSize::Custom(KIND_SIZE))
            .min_width(KIND_SIZE)
            .pad(0.0)
            .radius(KIND_RADIUS)
            .centered()
            .font(&look.badge_font)
            .baseline(ds::BadgeBaseline::Metrics)
            .paint(
                &mut Pen { layer, text, icons, ds: ctx },
                row_rect.min_x() + px(KIND_X),
                top + row_h / 2.0,
            );
        // Member visibility: a small dot over the badge corner (green public, yellow
        // protected, red private).
        if let Some(visibility) = item.visibility {
            let color = match visibility {
                Visibility::Public => palette.terminal_ansi[10],
                Visibility::Protected => palette.terminal_ansi[11],
                Visibility::Private => palette.terminal_ansi[9],
            };
            // Its center a tenth of it inside the badge's corner.
            let inset = px(VISIBILITY_DOT) * 0.1;
            let center = Point::new(badge_rect.max_x() - inset, badge_rect.max_y() - inset);
            let size = (VISIBILITY_DOT - 2.0 * VISIBILITY_RING, VISIBILITY_RING);
            ds::ringed_dot((layer, ctx), (center, size), (color, &[palette.popup_background]));
        }
        // The label, with the matched letters accented.
        let baseline = centered_baseline(top, row_h, &look.metrics);
        let mut x = badge_rect.max_x() + px(space::SM);
        let matched = matched_chars(self.query, &item.label);
        for (i, ch) in item.label.char_indices() {
            let glyph = &item.label[i..i + ch.len_utf8()];
            let shaped = text.shape_line(glyph, &look.font);
            let color = if matched.contains(&i) { palette.accent } else { palette.text };
            draw_text(layer, (&shaped, (x.round(), baseline), color));
            x += shaped.width;
        }
        // The detail, right-aligned inside the row: cut with "…" where it doesn't fit.
        let room = row_rect.max_x() - px(space::SM) - (x + px(space::LG));
        if let Some(detail) = item.detail.as_deref().filter(|_| room > px(DETAIL_LEAST)) {
            let detail = crate::ds::ellipsize(text, (detail, &look.small), room);
            let shaped = text.shape_line(&detail, &look.small);
            let dx = row_rect.max_x() - px(space::SM) - shaped.width;
            let sb = centered_baseline(top, row_h, &look.small_metrics);
            draw_text(layer, (&shaped, (dx.round(), sb), palette.text_muted));
        }
    }
}

/// The badge letter and color for a suggestion kind.
pub(crate) fn badge(kind: CompletionKind, p: &Palette) -> (&'static str, Rgba) {
    match kind {
        CompletionKind::Class => ("C", p.terminal_ansi[12]),
        CompletionKind::Interface => ("I", p.terminal_ansi[14]),
        CompletionKind::Method => ("m", p.terminal_ansi[13]),
        CompletionKind::Function => ("f", p.terminal_ansi[13]),
        CompletionKind::Property => ("p", p.terminal_ansi[11]),
        CompletionKind::Constant => ("K", p.terminal_ansi[9]),
        CompletionKind::Variable => ("$", p.terminal_ansi[10]),
        CompletionKind::Keyword => ("k", p.text_muted),
        CompletionKind::Tag => ("<>", p.terminal_ansi[12]),
        CompletionKind::Attribute => ("a", p.terminal_ansi[11]),
        CompletionKind::Value => ("v", p.terminal_ansi[10]),
        CompletionKind::Selector => (".", p.terminal_ansi[14]),
        CompletionKind::Table => ("T", p.terminal_ansi[12]),
        CompletionKind::View => ("V", p.terminal_ansi[14]),
        CompletionKind::Column => ("c", p.terminal_ansi[11]),
        CompletionKind::Schema => ("S", p.terminal_ansi[13]),
        CompletionKind::Snippet => ("s", p.accent),
        CompletionKind::Namespace => ("N", p.terminal_ansi[14]),
    }
}

/// Positions (bytes) in `label` matching `query` as a subsequence (for highlighting).
fn matched_chars(query: &str, label: &str) -> Vec<usize> {
    let mut out = Vec::new();
    let mut chars = label.char_indices();
    for q in query.chars().flat_map(char::to_lowercase) {
        for (i, c) in chars.by_ref() {
            if c.to_lowercase().next() == Some(q) {
                out.push(i);
                break;
            }
        }
    }
    out
}

/// The chosen row's corners (logical pixels).
const ROW_RADIUS: f32 = 5.0;
/// A kind's badge: its side, its corners (logical pixels) and its fill (its color's alpha).
const KIND_SIZE: f32 = 16.0;
const KIND_RADIUS: f32 = 4.0;
const KIND_FILL: f32 = 0.22;
/// A member's visibility: a dot on its badge's corner and its ring (logical pixels).
const VISIBILITY_DOT: f32 = 7.0;
const VISIBILITY_RING: f32 = 1.0;
/// The completion list (logical pixels): a row, its footer (and its text's inset), its width
/// (its limits, what it takes besides the content, a detail's most), how far it starts left
/// of the caret, its gap from the caret's line; a row's kind badge (its place, its font), the
/// least room a detail is shown in.
const ROW_H: f32 = 26.0;
const FOOTER_H: f32 = 28.0;
const FOOTER_INSET: f32 = 10.0;
const POPUP_MIN_W: f32 = 280.0;
const POPUP_MAX_W: f32 = 560.0;
const POPUP_EXTRA: f32 = 70.0;
const DETAIL_MAX_W: f32 = 220.0;
const ANCHOR_LEFT: f32 = 30.0;
const CARET_GAP: f32 = 2.0;
const KIND_X: f32 = 6.0;
const BADGE_FONT: f32 = 10.0;
const DETAIL_LEAST: f32 = 24.0;

#[cfg(test)]
#[path = "../tests/unit/completion_popup.rs"]
mod tests;
