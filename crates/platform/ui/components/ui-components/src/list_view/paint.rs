//! A list drawn: only the rows in view, each from its parts (see the module's doc) — its
//! highlights (chosen, under the mouse, a drop target), a tree's guides (its chosen row's
//! folder's stronger), chevron and icon, its label and detail, its decorations in aligned
//! columns, a title between rows — told to a screen reader as a tree's items; the rows pinned
//! at its top over the rest; a new row being named, the rows after it moved down by one; then
//! the line where a row dragged would go between two, its scrollbar, the row dragged. Nothing
//! is allocated for a frame drawn again.

use std::hash::Hash;
use std::ops::Range;
use std::time::Instant;

use kernel::Rect;
use render_api::Quad;

use super::{
    ActiveGuide, Decoration, DropInto, Lead, ListSource, ListView, MOST_INDENT, Row, RowIcon,
    RowKind, Shape,
};
use crate::drag_card;
use crate::ds::{self, Pen, ScenePen};
use crate::tree::{self, EntryIcon, EntryLayout, Unfold, entry_icon};

mod parts;
mod titles;
#[cfg(test)]
pub(super) use parts::count_text;
use parts::{Labelled, columns, decorate, label, tags};
use titles::{TitleAt, header};

/// The most decorations a row shows (columns kept for them).
const DECORATIONS: usize = super::MOST_DECORATIONS;
/// Room between a label and its detail, and between decoration columns (logical pixels).
const GAP: f32 = 8.0;
/// Room right of the last column, clear of the scrollbar (logical pixels).
const RIGHT_PAD: f32 = 12.0;
/// A drop target's accent fill and edge (alphas).
const TARGET_FILL: f32 = 0.12;
const TARGET_EDGE: f32 = 0.6;
/// The label's room past which a detail isn't shown (logical pixels).
const DETAIL_MIN: f32 = 40.0;
/// The digits a count is written with at most (`usize::MAX` has 20).
const COUNT_DIGITS: usize = 20;
/// A title's icon size, and its chevron on its right (logical pixels).
const HEADER_ICON: f32 = 14.0;
const HEADER_CHEVRON: f32 = 12.0;
/// The narrowest a level's indentation gets (logical pixels).
const LEAST_INDENT: f32 = 4.0;
/// The line showing where a row dragged would go between two (logical pixels).
const DROP_LINE: f32 = 2.0;
/// A flag's dot after a label, and the room before it (logical pixels).
const FLAG_DOT: f32 = 6.0;
const FLAG_GAP: f32 = 6.0;
/// A row lit for what's in force (`Row::lit`): the accent's alpha.
const LIT_ALPHA: f32 = 0.16;
/// The dot on a row's icon, and its ring (logical pixels).
const ICON_DOT: f32 = 7.0;
const ICON_RING: f32 = 1.5;
/// A word in an icon's place (`RowIcon::Word`): its font's size against the label's, and
/// the least room it takes (logical pixels: `DELETE`'s, so the labels line up).
const WORD_FONT: f32 = -1.5;
const WORD_ROOM: f32 = 39.0;
/// A dot before a row's icon: its diameter, and its center's distance from the icon's start
/// (logical pixels).
const LEAD_DOT: f32 = 6.0;
const LEAD_DOT_BEFORE: f32 = 6.0;
/// A swatch before a row's icon: its side, its corners, its center's distance from the
/// icon's start (logical pixels).
const LEAD_SWATCH: f32 = 10.0;
const LEAD_SWATCH_RADIUS: f32 = 3.0;
const LEAD_SWATCH_BEFORE: f32 = 13.0;
/// The room a detail needs in its siblings' column, else it follows its own label (logical
/// pixels).
const DETAIL_COLUMN_ROOM: f32 = 48.0;
/// An icon dimmed (`Row::dimmed`): its alpha's share.
const DIMMED: f32 = 0.5;
/// The room after a row's checkbox, and around it for a click (logical pixels).
const CHECK_GAP: f32 = 6.0;
/// The size of a row's small texts (its detail, a decoration, a title) below the UI's font.
const SMALL_FONT: f32 = -1.5;
/// The field naming a row, inset in it: from the label's start and from the row's top and
/// bottom (logical pixels).
const FIELD_INSET_X: f32 = 4.0;
const FIELD_INSET_Y: f32 = 3.0;
/// The room after a title's icon (logical pixels).
const HEADER_ICON_GAP: f32 = 6.0;
/// A field naming a row fitted to it (`ListLook::snug_field`): its corners, the room before
/// its text (logical pixels).
const SNUG_RADIUS: f32 = 5.0;
const SNUG_PADDING: f32 = 6.0;
/// A row's colored mark: how far from its start, how far from its top and bottom (logical
/// pixels).
const MARK: ds::SideMark = ds::SideMark { left: 3.0, inset: 8.0 };

/// The rows drawn by one pass: which (their places among those shown) but those in `skip`,
/// where (row `n`'s top is `origin` + `n` rows, slid by a folder opening or closing when
/// `slides`), clipped to `clip`.
struct Pass {
    shown: Range<usize>,
    skip: Range<usize>,
    origin: f32,
    slides: bool,
    clip: Rect,
}

/// Which row is drawn, as its key is asked: compared in place for every row (chosen, a drop's
/// target, renamed), made only when other rows are chosen besides the keys' one.
#[derive(Clone, Copy)]
struct Which<'a, K> {
    is: &'a dyn Fn(&K) -> bool,
    key: &'a dyn Fn() -> K,
}

/// Where a row is: its place among those shown (`None`: a row gone, drawn while it slides
/// back under its folder), its depth, its fold.
#[derive(Debug, Clone, Copy)]
struct Place {
    n: Option<usize>,
    depth: usize,
    folder: Option<bool>,
}

/// What every row of a frame is drawn with, found once for it.
struct Frame {
    layout: EntryLayout,
    columns: [f32; DECORATIONS],
    active: Option<ActiveGuide>,
    /// A folder sliding open or shut now, and the moment.
    unfold: Option<(Unfold, Instant)>,
    /// A new row being named: its place among the rows shown (those from it on drawn a row
    /// lower) and its depth.
    slot: Option<(usize, usize)>,
}

impl<K: Clone + Eq + Hash> ListView<K> {
    /// Drawn in `bounds`: `source`'s rows as `shape` shows them.
    pub(crate) fn paint_in<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (bounds, source, shape): (Rect, &S, &dyn Shape),
    ) {
        let ctx = pen.ds;
        let mark = pen.scene.mark();
        self.drawn_stamp = Some(shape.stamp());
        self.bounds = bounds;
        self.scale = ctx.scale;
        let row_h = self.row_h();
        self.measure((source, shape));
        // The rows pinned at the top (as many as fit), the rest scrolling below them.
        let wanted = source.pinned().min(shape.len());
        self.pinned =
            (0..=wanted).rev().find(|&p| self.top_of(p) <= bounds.size.height).unwrap_or(0);
        let pinned_h = self.top_of(self.pinned);
        self.scrolled = Rect::new(
            (bounds.min_x(), bounds.min_y() + pinned_h),
            (bounds.size.width, (bounds.size.height - pinned_h).max(0.0)),
        );
        let slot = self.new_slot((source, shape));
        let extra = usize::from(slot.is_some());
        self.content_h = self.top_of(shape.len()) - pinned_h + extra as f32 * row_h;
        if let Some((at, _)) = slot.filter(|_| std::mem::take(&mut self.revealing_new)) {
            self.reveal(at);
        }
        if let Some(n) = self.revealing_row.take() {
            self.reveal(n);
        }
        let now = kernel::time::now();
        // A drag held near an edge scrolls the rows under it.
        self.edge_step(now);
        self.scroll = self.scroll.clamp(0.0, self.most());
        self.drawn.clear();
        self.icons_drawn.clear();
        self.decorations_drawn.clear();
        self.cut_drawn.clear();
        self.afters_drawn.clear();
        self.checks_drawn.clear();
        self.editing_at = None;
        if let Some(drag) = self.dragging.as_mut() {
            drag.line = None;
        }
        // A folder sliding: the rows it moves past the bottom are drawn too.
        self.unfold = self.unfold.filter(|u| u.animating(now));
        if self.unfold.is_none() && !self.ghosts.is_empty() {
            self.ghosts = Vec::new();
        }
        let more = self.unfold.map_or(0, |u| u.rows());
        let first = self.row_at(pinned_h + self.scroll).max(self.pinned);
        // Under a new row, the row above the first in view is drawn there.
        let first = first.saturating_sub(extra).max(self.pinned);
        let last = self.row_at(pinned_h + self.scroll + self.scrolled.size.height) + 1;
        let origin = self.scrolled.min_y() - pinned_h - self.scroll;
        let shown = first.min(shape.len())..(last + more).min(shape.len());
        // The rows coming out from under their folder: shown only below where they start.
        let emerging = self.unfold.and_then(|u| u.emerging()).unwrap_or(0..0);
        let from = (origin + self.top_of(emerging.start)).max(self.scrolled.min_y());
        let block =
            Rect::new((bounds.min_x(), from), (bounds.size.width, self.scrolled.max_y() - from));
        let passes = [
            Pass {
                shown: shown.clone(),
                skip: emerging.clone(),
                origin,
                slides: true,
                clip: self.scrolled,
            },
            Pass {
                shown: emerging.start.max(shown.start)..emerging.end.min(shown.end),
                skip: 0..0,
                origin,
                slides: true,
                clip: block.intersect(&self.scrolled).unwrap_or_default(),
            },
            Pass {
                shown: 0..self.pinned,
                skip: 0..0,
                origin: bounds.min_y(),
                slides: false,
                clip: Rect::new((bounds.min_x(), bounds.min_y()), (bounds.size.width, pinned_h)),
            },
        ];
        self.align_details(pen, (source, shape), &shown);
        let frame = Frame {
            layout: self.layout(ctx, (shape, &shown)),
            columns: columns(pen, (source, shape), [&passes[2].shown, &shown]),
            active: self.active_guide((source, shape)),
            unfold: self.unfold.map(|u| (u, now)),
            slot,
        };
        self.layout = Some(frame.layout);
        for pass in passes {
            if pass.shown.is_empty() {
                continue;
            }
            let ScenePen { scene, text, icons, .. } = pen.lend();
            let layer = scene.push_layer(Some(pass.clip));
            self.paint_rows(Pen { layer, text, icons, ds: ctx }, (source, shape), (&frame, pass));
        }
        self.paint_gone(pen, (&frame, origin));
        if let Some((at, depth)) = slot {
            let ScenePen { scene, text, icons, .. } = pen.lend();
            let layer = scene.push_layer(Some(self.scrolled));
            let top = (origin + self.top_of(at)).round();
            self.paint_new(&mut Pen { layer, text, icons, ds: ctx }, &frame.layout, (top, depth));
        }
        if let Some(line) = self.dragging.as_ref().and_then(|d| d.line) {
            let layer = pen.scene.push_layer(Some(bounds));
            layer.quad(Quad::filled(line, ctx.palette.accent).rounded(line.size.height / 2.0));
        }
        // Its scrollbar along the scrolling part's right edge, over the rows or beside them.
        let (content, scroll, rows) = (self.content_h, self.scroll, self.scrolled);
        let lane = self.look.bar_beside.map_or(0.0, |w| ctx.px(w));
        let area =
            Rect::new((rows.min_x(), rows.min_y()), (rows.size.width + lane, rows.size.height));
        if !self.look.bar_by_owner {
            self.bar.paint(pen.scene, (ctx.palette, ctx.scale), (area, content, scroll));
        }
        self.paint_dragged(pen, source);
        self.fade(pen.scene, mark);
        // Moving (a fold, a drag at an edge) or due later: it asks for its own frames while
        // it's drawn, whoever holds it.
        if let Some(at) = self.own_frame() {
            pen.scene.want_frame(at, "list");
        }
    }

    /// The row being dragged, by the mouse, over everything.
    fn paint_dragged<S: ListSource<Key = K> + ?Sized>(
        &self,
        pen: &mut ScenePen<'_, '_>,
        source: &S,
    ) {
        let Some(drag) = &self.dragging else { return };
        let (i, generation) = drag.row;
        if generation != source.generation() {
            return;
        }
        let row = source.row(i);
        let lead = match row.icon {
            RowIcon::Icon { id, color } => drag_card::Lead::Icon(id, color),
            RowIcon::Folder { name, color } => {
                drag_card::Lead::Icon(pen.icons.folder(name, false).0, color)
            }
            RowIcon::Sign(sign) => drag_card::Lead::Icon(sign.icon, sign.fill),
            RowIcon::Word { text, color } => drag_card::Lead::Tag(text, color),
            // The name says it: the avatar's letters aren't repeated.
            RowIcon::None | RowIcon::Avatar { .. } | RowIcon::Glyph { .. } => {
                drag_card::Lead::Nothing
            }
        };
        let ScenePen { scene, text, icons, ds: ctx } = pen.lend();
        let layer = scene.push_layer(Some(self.bounds));
        drag_card::paint(&mut Pen { layer, text, icons, ds: ctx }, (lead, row.label), drag.at);
    }

    /// The tree's places for this frame: its indentation narrowed when the deepest row in view
    /// would leave its name too little room ([`MOST_INDENT`]).
    fn layout(
        &self,
        ctx: &ds::Ctx<'_>,
        (shape, shown): (&dyn Shape, &Range<usize>),
    ) -> EntryLayout {
        let mut layout = EntryLayout::new(ctx.scale, self.look.row_height, self.look.indent);
        layout.pill_inset = ctx.px(self.look.row_inset);
        layout.pill_gap = self.look.row_gap.map(|gap| ctx.px(gap));
        let deepest = shown.clone().map(|n| shape.depth(n)).max().unwrap_or(0);
        if deepest > 0 {
            let most = (self.bounds.size.width * MOST_INDENT / deepest as f32).floor();
            layout.indent = layout.indent.min(most.max(ctx.px(LEAST_INDENT)));
        }
        layout
    }

    /// The rows of `pass` drawn on `pen`'s layer.
    fn paint_rows<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        mut pen: Pen<'_, '_>,
        (source, shape): (&S, &dyn Shape),
        (frame, pass): (&Frame, Pass),
    ) {
        let row_h = self.row_h();
        let bounds = self.bounds;
        let block = frame.unfold.map_or(0.0, |(unfold, _)| self.block_h(&unfold));
        for n in pass.shown.clone().filter(|n| !pass.skip.contains(n)) {
            let slid = match frame.unfold {
                Some((unfold, now)) if pass.slides => unfold.shift_by(n, block, now),
                _ => 0.0,
            };
            let below_new = frame.slot.is_some_and(|(at, _)| n >= at);
            let below = if below_new { row_h } else { 0.0 };
            let top = (pass.origin + self.top_of(n) + below + slid).round();
            let rect = Rect::new((bounds.min_x(), top), (bounds.size.width, self.height_of(n)));
            // A row wholly outside its part (the one past the bottom when they fit exactly).
            let Some(seen) = rect.intersect(&pass.clip).filter(|r| r.size.height > 0.0) else {
                continue;
            };
            self.drawn.push((seen, n));
            let i = shape.source(n);
            let row = source.row(i);
            if row.kind != RowKind::Item {
                let is = |k: &K| source.is_key(i, k);
                let chosen = self.look.headers.chosen.then(|| self.cursor.highlight_where(is));
                let at = TitleAt {
                    n,
                    rect,
                    depth: shape.depth(n),
                    folder: shape.folder(n),
                    chosen: chosen.flatten(),
                    target: self.drop_target.as_ref().is_some_and(is),
                };
                self.paint_title(&mut pen, (&row, at), frame);
                continue;
            }
            let place = Place { n: Some(n), depth: shape.depth(n), folder: shape.folder(n) };
            let which = Which { is: &|k| source.is_key(i, k), key: &|| source.key(i) };
            self.paint_row(&mut pen, (which, &row, place), (frame, (top, rect.size.height)));
        }
    }

    /// The rows a closing folder held, sliding back under it (rows `origin` from the
    /// first's top): below the folder, just above the rows that came after them.
    fn paint_gone(&mut self, pen: &mut ScenePen<'_, '_>, (frame, origin): (&Frame, f32)) {
        let Some((unfold, now)) = frame.unfold.filter(|(u, _)| u.closing()) else { return };
        if self.ghosts.is_empty() {
            return;
        }
        let start = (origin + self.top_of(unfold.at())).round();
        let below = Rect::new(
            (self.bounds.min_x(), start),
            (self.bounds.size.width, (self.scrolled.max_y() - start).max(0.0)),
        );
        let Some(clip) = below.intersect(&self.scrolled).filter(|r| r.size.height > 0.0) else {
            return;
        };
        let gone = self.block_h(&unfold);
        let first = start + unfold.shift_by(unfold.at(), gone, now) - gone;
        let ctx = pen.ds;
        let ScenePen { scene, text, icons, .. } = pen.lend();
        let layer = scene.push_layer(Some(clip));
        let mut pen = Pen { layer, text, icons, ds: ctx };
        let ghosts = std::mem::take(&mut self.ghosts);
        let mut at = first;
        for ghost in &ghosts {
            let row_h = self.ghost_h(ghost);
            let top = at.round();
            at += row_h;
            if top + row_h <= clip.min_y() || top >= clip.max_y() {
                continue;
            }
            let row = ghost.row();
            if row.kind != RowKind::Item {
                let rect = Rect::new((self.bounds.min_x(), top), (self.bounds.size.width, row_h));
                header(&mut pen, (&row, &self.look.headers), (rect, ghost.depth));
                continue;
            }
            let place = Place { n: None, depth: ghost.depth, folder: ghost.folder };
            let which = Which { is: &|k| *k == ghost.key, key: &|| ghost.key.clone() };
            self.paint_row(&mut pen, (which, &row, place), (frame, (top, row_h)));
        }
        self.ghosts = ghosts;
    }

    /// Row `n` (`which`, showing `row`) drawn at `top`.
    fn paint_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (which, row, place): (Which<'_, K>, &Row<'_>, Place),
        (frame, (top, row_h)): (&Frame, (f32, f32)),
    ) {
        let ctx = pen.ds;
        let p = ctx.palette;
        // Laid out for its own height: its chevron, icon, guides and highlight follow it.
        let own = EntryLayout { row_height: row_h, ..frame.layout };
        let (bounds, layout) = (self.bounds, &own);
        let rect = Rect::new((bounds.min_x(), top), (bounds.size.width, row_h));
        let Place { n, depth, folder } = place;
        let chosen = self.cursor.highlight_where(which.is).or_else(|| {
            // The other rows chosen: a key made only when there are some.
            (!self.select.also.is_empty() && self.select.also.contains(&(which.key)()))
                .then(|| ds::RowHighlight::new(true, false).inactive(!self.cursor.keyed()))
        });
        let _told = tree::item(tree::Item {
            name: row.label,
            bounds: rect,
            level: depth,
            expanded: folder,
            selected: chosen.is_some(),
        });
        let pill = layout.pill(bounds, top);
        let radius = layout.pill_radius() / ctx.scale;
        if let Some(rest) = self.look.rest_fill.filter(|_| chosen.is_none()) {
            let card = ds::RowHighlight::new(false, true).hover(ds::HoverFill::Faint(rest));
            card.radius(radius).paint(pen.layer, ctx, pill);
        }
        if let Some(lit) = chosen {
            let keyed = self.edged(which.is);
            lit.radius(radius).keyed(keyed).paint(pen.layer, ctx, pill);
        } else if let Some(tint) = row.tint {
            let tinted = ds::RowHighlight::new(true, false).selected_fill(tint);
            tinted.radius(radius).paint(pen.layer, ctx, pill);
        } else if row.lit {
            let lit = ds::RowHighlight::new(true, false).selected_alpha(LIT_ALPHA);
            lit.radius(radius).paint(pen.layer, ctx, pill);
        }
        if self.drop_target.as_ref().is_some_and(which.is) {
            target(ctx).radius(radius).paint(pen.layer, ctx, pill);
        } else if n.is_some() && self.hovered == n && self.drop_target.is_none() {
            ds::RowHighlight::new(false, true)
                .radius(radius)
                .hover(ds::HoverFill::Tree)
                .paint(pen.layer, ctx, pill);
        }
        layout.guides(pen.layer, (bounds.min_x(), depth), (top, p.indent_guide));
        // The chosen row's folder's guide, stronger over the rows it holds.
        if let Some(active) =
            frame.active.filter(|a| n.is_some_and(|n| a.holds(n)) && a.level < depth)
        {
            let x = layout.guide_x(bounds.min_x(), active.level);
            tree::guides(
                pen.layer,
                (active.level..active.level + 1, |_| x),
                ((top, row_h), layout.line, p.indent_guide_active),
            );
        }
        let x = layout.x(bounds.min_x(), depth);
        if let Some(mark) = row.mark {
            let at = Rect::new((x - layout.padding / 2.0, top), (bounds.max_x() - x, row_h));
            ds::side_mark((&mut *pen.layer, ctx), at, (mark, MARK));
        }
        // Its checkbox first: in the chevron's place on a leaf, before it on a folder.
        let x = match row.check {
            Some(on) => {
                let state = if on { ds::Check::On } else { ds::Check::Off };
                let mid = top + row_h / 2.0;
                let boxed =
                    ds::Checkbox::new(state).enabled(!row.check_locked).paint(pen, (x, mid));
                if let Some(n) = n {
                    // A little room around it, the row's height.
                    let (from, gap) = (x - ctx.px(CHECK_GAP), ctx.px(CHECK_GAP));
                    let hit = Rect::new((from, top), (boxed.max_x() + gap - from, row_h));
                    self.checks_drawn.push((hit, n));
                }
                let past = if folder.is_some() { boxed.max_x() - x } else { 0.0 };
                x + past + ctx.px(CHECK_GAP)
            }
            None => x,
        };
        self.line_at(which.is, (x, top, row_h));
        let icon = draw_icon(pen, (layout, (x, top)), ((row.icon, row.dimmed), folder));
        if let Some(n) = n.filter(|_| icon.size.width > 0.0) {
            self.icons_drawn.push((icon, n));
        }
        match row.lead {
            Some(Lead::Dot(dot)) => {
                let center =
                    kernel::Point::new(icon.min_x() - ctx.px(LEAD_DOT_BEFORE), top + row_h / 2.0);
                ds::dot((&mut *pen.layer, ctx), (center, LEAD_DOT), dot);
            }
            Some(Lead::Swatch(color)) => {
                let side = ctx.px(LEAD_SWATCH);
                let x = icon.min_x() - ctx.px(LEAD_SWATCH_BEFORE) - side / 2.0;
                let at = Rect::new((x.round(), (top + (row_h - side) / 2.0).round()), (side, side));
                let swatch =
                    render_api::Quad::filled(at, color).rounded(ctx.px(LEAD_SWATCH_RADIUS));
                pen.layer.quad(swatch);
            }
            None => {}
        }
        if let Some(dot) = row.icon_dot {
            // Ringed in what's under it: the list's ground, the row's fill.
            let fill = match chosen {
                Some(lit) => lit.fill(p),
                None => (n.is_some() && self.hovered == n).then_some(p.tree_hover),
            };
            let behind = [p.sidebar_background, fill.unwrap_or(kernel::Rgba::TRANSPARENT)];
            let half = ctx.px(ICON_DOT) / 2.0;
            let center = kernel::Point::new(
                icon.max_x() - half + ctx.px(1.0),
                icon.max_y() - half + ctx.px(1.0),
            );
            ds::ringed_dot((&mut *pen.layer, ctx), (center, (ICON_DOT, ICON_RING)), (dot, &behind));
        }
        let label_x = self.label_start(layout, (x, icon));
        // The decorations, right to left; the label and its detail before them.
        // A column empty on every row takes no room; the label reaches up to its own last
        // decoration (a row with none, to the end). One that would leave the label less than
        // its least room isn't shown, nor those after it.
        let least = self.look.label_room.map(|r| ctx.px(r));
        let mut right = bounds.max_x() - ctx.px(RIGHT_PAD);
        let mut end = right;
        for (k, d) in row.decorations.iter().enumerate() {
            let column = frame.columns[k];
            if least
                .is_some_and(|least| *d != Decoration::Empty && right - column - label_x < least)
            {
                break;
            }
            let drawn = decorate(pen, d, (right, top + row_h / 2.0));
            if let Some(n) = n.filter(|_| drawn.size.width > 0.0) {
                let span = Rect::new((drawn.min_x(), top), (drawn.size.width, row_h));
                self.decorations_drawn.push((span, n, k));
            }
            right -= if column > 0.0 { column + ctx.px(GAP) } else { 0.0 };
            if *d != Decoration::Empty {
                end = right;
            }
        }
        let room = (end - label_x).max(0.0);
        if self.renaming(which.is) {
            let font = parts::label_font(pen.ds, row);
            self.paint_field(pen, ((label_x, room), (top, row_h)), font);
            return;
        }
        let column = n.and_then(|n| self.detail_column(n));
        let fit = ((room, column), self.marked.as_str(), chosen.is_some());
        let Labelled { cut, after, end: drawn, mid, tags_from } =
            label(pen, (row, (label_x, top, row_h)), fit);
        let mut tagged = |at: Rect, k: usize| {
            if let Some(n) = n.filter(|_| at.size.width > 0.0) {
                let span = Rect::new((at.min_x(), top), (at.size.width, row_h));
                self.decorations_drawn.push((span, n, super::MOST_DECORATIONS + k));
            }
        };
        tags(pen, &row.tags, (((tags_from.unwrap_or(drawn), end), mid), &mut tagged));
        let Some(n) = n else { return };
        if cut {
            self.cut_drawn.push((Rect::new((label_x, top), (room, row_h)), n));
        }
        if let Some(after) = after {
            self.afters_drawn.push((after, n));
        }
    }

    /// Where row `n`'s detail starts from its label, when details line up (`None`: right
    /// after it).
    pub(crate) fn detail_column(&self, n: usize) -> Option<f32> {
        let (from, columns) = (self.details.from, &self.details.columns);
        n.checked_sub(from).and_then(|k| columns.get(k)).copied().filter(|c| *c > 0.0)
    }

    /// The details' columns for the rows `shown` (`ListLook::aligned_details`): each run of
    /// siblings (rows at one level under the same row, an opened one's rows between them
    /// leaving the run whole), after the widest label among those with a detail. Kept in
    /// lists reused from frame to frame.
    fn align_details<S: ListSource<Key = K> + ?Sized>(
        &mut self,
        pen: &mut ScenePen<'_, '_>,
        (source, shape): (&S, &dyn Shape),
        shown: &Range<usize>,
    ) {
        let Details { from, columns, runs, widest, open } = &mut self.details;
        *from = shown.start;
        columns.clear();
        if !self.look.aligned_details {
            return;
        }
        runs.clear();
        widest.clear();
        open.clear();
        for n in shown.clone() {
            // The runs open at deeper levels end here; this level's goes on, or starts.
            let depth = shape.depth(n);
            open.retain(|(d, _)| *d <= depth);
            let run = match open.last() {
                Some((d, run)) if *d == depth => *run,
                _ => {
                    widest.push(0.0);
                    open.push((depth, widest.len() - 1));
                    widest.len() - 1
                }
            };
            runs.push(run);
            let row = source.row(shape.source(n));
            if row.detail.is_some() {
                let font = parts::label_font(pen.ds, &row);
                widest[run] = widest[run].max(pen.text.shape_line(row.label, &font).width);
            }
        }
        // Never nearer than asked (the gap after the label counted in it).
        let least = self.look.detail_from.map_or(0.0, |f| pen.ds.px(f) - pen.ds.px(GAP));
        columns.extend(runs.iter().map(|run| widest[*run].max(least)));
    }

    /// Where a row's label starts: after its icon, or where the icon would be when the list
    /// keeps no room for icons (`ListLook::icon_room`) and the row has none.
    fn label_start(&self, layout: &EntryLayout, (x, icon): (f32, Rect)) -> f32 {
        if self.look.icon_room || icon.size.width > 0.0 { layout.label_x(icon) } else { x }
    }

    /// The field being edited, in a label's place: from `x`, `room` wide, over the row at
    /// `top`, `row_h` high (the shared field's look), in the label's `font`.
    fn paint_field(
        &mut self,
        pen: &mut Pen<'_, '_>,
        ((x, room), (top, row_h)): ((f32, f32), (f32, f32)),
        font: text_layout::Font,
    ) {
        let ctx = pen.ds;
        let at = Rect::new(
            (x - ctx.px(FIELD_INSET_X), top + ctx.px(FIELD_INSET_Y)),
            (room + ctx.px(FIELD_INSET_X), row_h - 2.0 * ctx.px(FIELD_INSET_Y)),
        );
        self.editing_at = Some(at);
        if let Some(field) = &self.field {
            let style = ds::field_style(ctx, font, self.edit_error);
            // Fitted to a row: smaller corners, less room before its text.
            let style = match self.look.snug_field {
                true => ui_kit::TextInputStyle {
                    radius: ctx.px(SNUG_RADIUS),
                    padding: ctx.px(SNUG_PADDING),
                    ..style
                },
                false => style,
            };
            let hint = self.new_item().map_or("", |item| item.hint.as_str());
            field.paint((pen.layer, pen.text), (at, true), (hint, &style));
        }
    }

    /// The new row being named, at `top` and `depth`: its icon, its field.
    fn paint_new(
        &mut self,
        pen: &mut Pen<'_, '_>,
        layout: &EntryLayout,
        (top, depth): (f32, usize),
    ) {
        let Some(item) = self.new_item() else { return };
        let (icon, folder) = (item.icon, item.folder.then_some(false));
        let bounds = self.bounds;
        let x = layout.x(bounds.min_x(), depth);
        let icon = draw_icon(pen, (layout, (x, top)), ((icon, false), folder));
        let label_x = self.label_start(layout, (x, icon));
        let room = (bounds.max_x() - pen.ds.px(RIGHT_PAD) - label_x).max(0.0);
        let font = pen.ds.ui_font(0.0);
        self.paint_field(pen, ((label_x, room), (top, self.row_h())), font);
    }

    /// Where the line goes if a row dragged would go just before or after the row `is` says (its
    /// content from `x`, at `top`, `row_h` high).
    fn line_at(&mut self, is: &dyn Fn(&K) -> bool, (x, top, row_h): (f32, f32, f32)) {
        let (scale, right) = (self.scale, self.bounds.max_x());
        let Some(drag) = self.dragging.as_mut() else { return };
        let y = match &drag.into {
            Some(DropInto::Before(k)) if is(k) => top,
            Some(DropInto::After(k)) if is(k) => top + row_h,
            _ => return,
        };
        let h = (DROP_LINE * scale).round().max(1.0);
        let width = (right - RIGHT_PAD * scale - x).max(0.0);
        drag.line = Some(Rect::new((x, (y - h / 2.0).round()), (width, h)));
    }
}

/// Where a row dragged would go: the accent's faint fill, outlined.
fn target(ctx: &ds::Ctx<'_>) -> ds::RowHighlight {
    ds::RowHighlight::new(true, false)
        .selected_alpha(TARGET_FILL)
        .outline(ctx.palette.accent.with_alpha(TARGET_EDGE))
}

/// A row's chevron (a folder's) and icon from `x` at `top`; returns where the icon is.
fn draw_icon(
    pen: &mut Pen<'_, '_>,
    (layout, (x, top)): (&EntryLayout, (f32, f32)),
    ((icon, dimmed), folder): ((RowIcon<'_>, bool), Option<bool>),
) -> Rect {
    let p = pen.ds.palette;
    let dim = |c: kernel::Rgba| if dimmed { c.with_alpha(c.a * DIMMED) } else { c };
    let place = (layout, (x, top));
    if let RowIcon::Folder { name, color } = icon {
        let entry = EntryIcon::Folder { name, expanded: folder.unwrap_or(false), color };
        return entry_icon((pen.layer, pen.icons), place, (entry, (p.text_muted, &dim)));
    }
    if let Some(open) = folder {
        tree::chevron((pen.layer, pen.icons), layout.chevron_rect(x, top), (open, p.text_muted));
    }
    match icon {
        RowIcon::Icon { id, color } => {
            let entry = EntryIcon::File { icon: id, color };
            entry_icon((pen.layer, pen.icons), place, (entry, (p.text_muted, &dim)))
        }
        RowIcon::Sign(sign) => {
            let at = layout.icon_rect(x, top);
            ds::sign_badge((&mut *pen.layer, pen.icons, pen.ds), at, sign);
            at
        }
        RowIcon::Glyph { text, color } => {
            let at = layout.icon_rect(x, top);
            let font = pen.ds.code_font(parts::CODE_FONT);
            let shaped = pen.text.shape_line(text, &font);
            let left = (at.min_x() + (at.size.width - shaped.width) / 2.0).round();
            let base = ds::optical_baseline(top, layout.row_height, &font);
            // A letter for its kind, not a word of the row's name: never read.
            let layer = &mut *pen.layer;
            ui_kit::access::silent(|| {
                ui_kit::draw_text(layer, (&shaped, (left, base), dim(color)))
            });
            at
        }
        RowIcon::Word { text, color } => {
            let at = layout.icon_rect(x, top);
            let font = pen.ds.code_font(WORD_FONT).with_weight(text_layout::Font::SEMIBOLD);
            let shaped = pen.text.shape_line(text, &font);
            let base = ds::optical_baseline(top, layout.row_height, &font);
            ui_kit::draw_text(&mut *pen.layer, (&shaped, (at.min_x().round(), base), dim(color)));
            let room = pen.ds.px(WORD_ROOM).max(shaped.width + pen.ds.px(1.0));
            Rect::new((at.min_x(), at.min_y()), (room, at.size.height))
        }
        RowIcon::Avatar { name, color, size, mark } => {
            // In the icon's place, as large as it says, centered on the row.
            let side = pen.ds.px(size);
            let from = layout.icon_rect(x, top).min_x();
            let y = (top + (layout.row_height - side) / 2.0).round();
            let at = Rect::new((from, y), (side, side));
            ds::Avatar::new(name, color).solid().mark(mark).paint(pen, at);
            at
        }
        // No icon: the label where the icon would start.
        RowIcon::None | RowIcon::Folder { .. } => {
            let r = layout.icon_rect(x, top);
            Rect::new((r.min_x(), r.min_y()), (0.0, r.size.height))
        }
    }
}

/// The details' columns (`ListLook::aligned_details`) and what works them out, kept from
/// frame to frame.
#[derive(Debug, Default)]
pub(crate) struct Details {
    /// The first row in view: `columns`' first.
    pub(crate) from: usize,
    /// Each row in view's detail column, from its label.
    pub(crate) columns: Vec<f32>,
    /// Each row in view's run of siblings.
    runs: Vec<usize>,
    /// Each run's widest label.
    widest: Vec<f32>,
    /// The runs still open, by level (the deepest last).
    open: Vec<(usize, usize)>,
}
