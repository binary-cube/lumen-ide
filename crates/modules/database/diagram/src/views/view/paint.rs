//! The diagram drawn: the toolbar (←, the title, the source, the filter, the neighbors'
//! depth, the legend), then the lines in view, the cards in view over them, the labels of
//! the lines lit (the selected table's, the hovered one's, the line selected or under the
//! mouse) placed where they cover no card, and a line's popover over everything.

mod relations;
mod toolbar;
use database::TableKind;
use database::diagram::{Cardinality, GraphTable, Link, Origin, SchemaGraph};
use database::relations::{Confidence, RelationKinds, VirtualKey};
use kernel::Rgba;
use render_api::Quad;
use text_layout::{Font, TextSystem};
use ui_components::diagram::{
    self, CardFonts, CardLook, Dir, EdgeStyle, Head, Header, ROW_H, Row, clamp_into, clear_of,
    contains_rect,
};
use ui_components::ds::ScenePen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, ButtonKind, ButtonSpec, Ctx, Pen, Tone, button_size, radius};
use ui_components::{Palette, ViewerPaint};
use ui_kit::{draw_icon, draw_text};

use super::*;

/// Below this zoom the cards show their headers only (their rows wouldn't be read).
const ROWS_FROM: f32 = 0.32;
/// The labels drawn at most (the lines of one table).
const LABELS: usize = 40;
/// Below this zoom only the label of the line under the mouse or selected is drawn.
const LABEL_ZOOM: f32 = 0.45;
/// The labels' text at 100% (logical pixels below the interface's), and the smallest it
/// gets as the diagram zooms out (logical pixels).
const LABEL_FONT: f32 = 2.5;
const LABEL_MIN: f32 = 9.0;
/// A relation's row under the mouse: the text's alpha over it.
const ROW_HOVER: f32 = 0.05;
/// A relation not hovered (of the muted color).
const EDGE_INK: f32 = 0.75;
/// The controls at the bottom (logical pixels): their middle above the area's bottom, their
/// band's room around them and its height.
const CONTROLS_UP: f32 = 36.0;
const CONTROLS_PAD: f32 = 28.0;
const CONTROLS_H: f32 = 48.0;
/// The tables' list (logical pixels): its head, the room it leaves above and below together,
/// below its rows, a row and its inset, a section's title; a found row's text and its button.
const LIST_HEAD_H: f32 = 48.0;
const LIST_MARGINS: f32 = 32.0;
const LIST_BOTTOM: f32 = 6.0;
const LIST_ROW_H: f32 = 52.0;
const LIST_ROW_INSET: f32 = 6.0;
const LIST_SECTION_H: f32 = 30.0;
const FOUND_TEXT_X: f32 = 10.0;
const FOUND_BUTTON_GAP: f32 = 6.0;
/// A table's popover (logical pixels): its inset, between its parts, its least width, its
/// title's and note's lines, above its buttons.
const POPOVER_PAD: f32 = 14.0;
const POPOVER_PART_GAP: f32 = 6.0;
const POPOVER_LEAST: f32 = 240.0;
const POPOVER_TITLE_H: f32 = 22.0;
const POPOVER_NOTE_H: f32 = 18.0;
const POPOVER_BUTTONS_GAP: f32 = 10.0;

/// The labels placed for the lines lit, and what they were placed for: found again only
/// when the layout, the lines lit or the zoom change (never each frame).
#[derive(Debug, Default)]
pub(crate) struct Labels {
    key: Option<LabelKey>,
    items: Vec<Label>,
    /// The cards (diagram space, with a margin): what a label mustn't cover.
    cards: Vec<Rect>,
}

#[derive(Debug, Clone, PartialEq)]
struct LabelKey {
    /// The layout's generation.
    layout: u64,
    /// The lines labelled (their place in the layout's edges), each whole or short.
    lines: Vec<(usize, bool)>,
    font: u32,
    k: u32,
}

/// A line's label: its text, where it may go (diagram space, best first), which of those
/// cover no card, the one chosen (none: shown only when its line is asked for).
#[derive(Debug, Clone)]
struct Label {
    edge: usize,
    link: usize,
    text: String,
    whole: bool,
    spots: Vec<Rect>,
    clear: Vec<bool>,
    chosen: Option<usize>,
}

impl RelationsView {
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.view.bounds = ctx.bounds;
        self.view.scale = ctx.scale;
        if self.view.zoom == 0.0 {
            self.view.zoom = 1.0;
        }
        self.update_insets();
        if self.view.fit_pending && !self.layout.layout.cards.is_empty() {
            let focus = self
                .selected
                .or(self.focus)
                .and_then(|t| self.layout.card_of(t))
                .map(|c| self.layout.layout.cards[c].rect);
            self.view.fit(self.layout.layout.bounds, focus, (FIT_MIN, FIT_MAX));
        }
        self.hits.clear();
        self.tips.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let b = ctx.bounds;
        let base = ctx.scene.push_layer(Some(b));
        base.quad(Quad::filled(b, p.editor_background).rounded(ds.px(radius::CARD)));
        let area = self.view.area();
        let message = match (&self.graph, &self.error) {
            (_, Some(error)) => Some((t("relations.failed_title"), Some(failed(error)))),
            (None, None) => {
                let progress = self.schema.model().progress();
                let detail = progress.filter(|(_, total)| *total > 0).map(|(done, total)| {
                    tr!("relations.read_progress", done = done, total = total)
                });
                Some((t("relations.reading"), detail))
            }
            (Some(graph), None) if graph.tables.is_empty() => {
                Some((t("relations.no_tables"), None))
            }
            (Some(_), None)
                if self.shown.tables.is_empty() && self.schema.model().laying.is_none() =>
            {
                Some((t("relations.no_match"), None))
            }
            _ => None,
        };
        if let Some((title, detail)) = message {
            let layer = ctx.scene.push_layer(Some(b));
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                area,
                (&title, detail.as_deref()),
            );
        } else if self.graph.is_some() {
            // The graph the layout was made from (a decision's new one is laid out next).
            let graph = Arc::clone(&self.drawn);
            self.paint_diagram((&graph, area), &ds, (ctx.text, ctx.scene, ctx.icons));
            self.paint_controls(
                &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
                area,
            );
            if self.list_open {
                self.paint_list(
                    &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
                    area,
                );
            }
            self.paint_popover(
                &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
                area,
            );
        }
        self.paint_toolbar(
            &mut ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds },
            b,
            ctx.focused,
        );
    }
}

/// How a link is drawn: the engine's keys plain (in the accent when lit), the accepted ones
/// in their own color with a hollow arrow, those found from names dashed, as strong as
/// they're sure.
fn edge_style(origin: Origin, hot: bool, p: &Palette) -> EdgeStyle {
    match origin {
        Origin::Real => EdgeStyle {
            color: if hot { p.accent } else { p.text_muted.with_alpha(EDGE_INK) },
            dashed: false,
            head: Head::Arrow { hollow: None },
            width: EdgeStyle::LINE,
        },
        Origin::Virtual => EdgeStyle {
            color: p.terminal_ansi[2].with_alpha(if hot { 1.0 } else { 0.8 }),
            dashed: false,
            head: Head::Arrow { hollow: Some(p.editor_background) },
            width: EdgeStyle::LINE,
        },
        Origin::Inferred(sure) => {
            let alpha = match (hot, sure) {
                (true, _) => 1.0,
                (_, Confidence::High) => 0.85,
                (_, Confidence::Medium) => 0.65,
                (_, Confidence::Low) => 0.45,
            };
            EdgeStyle {
                color: p.terminal_ansi[3].with_alpha(alpha),
                dashed: true,
                head: Head::Arrow { hollow: None },
                width: EdgeStyle::LINE,
            }
        }
    }
}

/// How sure a relation found from names is, in words.
fn confidence_word(confidence: Confidence) -> String {
    t(match confidence {
        Confidence::High => "relations.sure_high",
        Confidence::Medium => "relations.sure_medium",
        Confidence::Low => "relations.sure_low",
    })
}

/// A key as read in the list: `reviews.productId → products.id`.
fn key_label(key: &VirtualKey) -> String {
    let side = |table: &database::TableRef, columns: &[String]| match columns {
        [one] => format!("{}.{one}", table.name),
        many => format!("{}.({})", table.name, many.join(", ")),
    };
    format!("{} → {}", side(&key.table, &key.columns), side(&key.target, &key.references))
}

/// A soft button's rect for `spec`, ending at `right`, centered on `mid` (as tall as the
/// diagram's small buttons).
fn soft_rect(
    (text, ds): (&mut TextSystem, &Ctx<'_>),
    spec: &ButtonSpec<'_>,
    (right, mid): (f32, f32),
) -> Rect {
    let h = ds.px(button_size::MEDIUM);
    let w = ds::button_width((text, ds), spec, h);
    Rect::new(((right - w).round(), (mid - h / 2.0).round()), (w, h))
}

impl RelationsView {
    /// Under the diagram, on its left: which relations are shown, and the list of those
    /// found from names (how many wait for a decision).
    fn paint_controls(&mut self, pen: &mut ScenePen<'_, '_>, area: Rect) {
        let (icons, ds) = (pen.icons, pen.ds);
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let layer = pen.scene.push_layer(Some(area));
        let kinds = [RelationKinds::Real, RelationKinds::Inferred, RelationKinds::Both];
        let labels =
            [t("relations.kind_real"), t("relations.kind_inferred"), t("relations.kind_both")];
        let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
        let width = ds::segmented_width(pen.text, ds, &labels);
        let waiting = self.undecided().len();
        let found = tr!("relations.found_button", count = waiting);
        let tone = if waiting > 0 { Tone::Warning } else { Tone::Neutral };
        let found_spec = ButtonSpec::new(ButtonKind::Soft)
            .label(&found)
            .tone(tone)
            .on(self.list_open)
            .hovered(self.hover == Some(Hit::Found));
        let found_w = ds::button_width((pen.text, ds), &found_spec, px(button_size::MEDIUM));
        let mid = area.max_y() - px(CONTROLS_UP);
        let left = area.min_x() + px(space::LG);
        let back = Rect::new(
            (left, mid - px(space::XL)),
            (width + found_w + px(CONTROLS_PAD), px(CONTROLS_H)),
        );
        ds::surface_with(
            (layer, ds),
            back,
            ((ds::Elevation::Low, radius::LG), p.editor_background),
        );
        self.hits.push((back, Hit::Bar));
        self.bar = back;
        let x = left + px(space::SM);
        let hovered = match self.hover {
            Some(Hit::Kinds(k)) => kinds.iter().position(|&x| x == k),
            _ => None,
        };
        let selected = kinds.iter().position(|&k| k == self.notes.show).unwrap_or(2);
        let spec = ds::SegmentedSpec { right: x + width, mid, labels: &labels, selected, hovered };
        let kind_tips =
            ["relations.tip_kind_real", "relations.tip_kind_inferred", "relations.tip_kind_both"];
        for ((seg, kind), tip) in ds::segmented(&mut Pen { layer, text: pen.text, icons, ds }, spec)
            .into_iter()
            .zip(kinds)
            .zip(kind_tips)
        {
            self.hits.push((seg, Hit::Kinds(kind)));
            self.tip(Hit::Kinds(kind), seg, (tip, None));
        }
        let r = soft_rect((pen.text, ds), &found_spec, (back.max_x() - px(space::SM), mid));
        ds::button(&mut Pen { layer, text: pen.text, icons, ds }, r, found_spec);
        self.hits.push((r, Hit::Found));
        self.tip(Hit::Found, r, ("relations.tip_found", None));
    }

    /// The list's head in `panel`: its title, × closing it (`pad` in from the sides), a line
    /// under it. The head's rectangle.
    fn paint_list_head(&mut self, pen: &mut Pen<'_, '_>, (panel, pad): (Rect, f32)) -> Rect {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let title_font = ds.ui_font(type_scale::HEADING_XS).with_weight(Font::SEMIBOLD);
        let head = Rect::new((panel.min_x(), panel.min_y()), (panel.size.width, px(LIST_HEAD_H)));
        let title = pen.text.shape_line(&t("relations.found_title"), &title_font);
        draw_text(
            pen.layer,
            (
                &title,
                (
                    head.min_x() + pad,
                    ds::optical_baseline(head.min_y(), head.size.height, &title_font),
                ),
                p.text,
            ),
        );
        let close = ds::square_button(
            ds,
            (head.max_x() - pad - px(button_size::MEDIUM), head.min_y() + head.size.height / 2.0),
            button_size::MEDIUM,
        );
        let spec =
            ButtonSpec::new(ButtonKind::Ghost).icon("x").hovered(self.hover == Some(Hit::Found));
        ds::button(pen, close, spec);
        self.hits.push((close, Hit::Found));
        self.tip(Hit::Found, close, ("relations.tip_close_list", None));
        ds::Divider::across((panel.min_x(), panel.max_x()), head.max_y())
            .paint((&mut *pen.layer, ds));

        head
    }

    /// A relation's row in `r`: its buttons first (accept, set aside; or undo — the label
    /// gives way to them), its key, under it how it was found (in a color when sure, or
    /// accepted). Its table's hit (`row_hit`) when it's in the diagram.
    fn paint_found_row(
        &mut self,
        pen: &mut Pen<'_, '_>,
        (key, kind, confidence): (&VirtualKey, Kind, Option<Confidence>),
        (r, row_hit): (Rect, Option<Hit>),
    ) {
        let ds = pen.ds;
        let (p, px) = (ds.palette, |v: f32| ds.px(v));
        let label_font = ds.code_font(-1.5);
        let small = ds.ui_font(type_scale::SMALL);
        ds::RowHighlight::new(false, row_hit.is_some() && self.hover == row_hit)
            .hover(ds::HoverFill::Faint(ROW_HOVER))
            .radius(radius::SM)
            .paint(&mut *pen.layer, ds, r);
        // Its buttons first (the label gives way to them).
        let mid = r.min_y() + r.size.height / 2.0;
        let mut right = r.max_x() - px(space::SM);
        let buttons: Vec<(String, Tone, Hit)> = match kind {
            Kind::Waiting(i) => vec![
                (t("relations.ignore"), Tone::Neutral, Hit::Ignore(i)),
                (t("relations.accept"), Tone::Accent, Hit::Accept(i)),
            ],
            Kind::Accepted(i) => {
                vec![(t("relations.undo_accept"), Tone::Neutral, Hit::Unaccept(i))]
            }
            Kind::Ignored(i) => {
                vec![(t("relations.undo_ignore"), Tone::Neutral, Hit::Unignore(i))]
            }
        };
        let mut button_hits = Vec::new();
        for (label, tone, hit) in buttons {
            let spec = ButtonSpec::new(ButtonKind::Soft)
                .label(&label)
                .tone(tone)
                .hovered(self.hover == Some(hit));
            let b = soft_rect((&mut *pen.text, ds), &spec, (right, mid));
            ds::button(pen, b, spec);
            right = b.min_x() - px(FOUND_BUTTON_GAP);
            button_hits.push((b, hit));
        }
        let lx = r.min_x() + px(FOUND_TEXT_X);
        let max = (right - lx - px(space::SM)).max(0.0);
        let label = ds::ellipsize(pen.text, (&key_label(key), &label_font), max);
        let shaped = pen.text.shape_line(&label, &label_font);
        draw_text(pen.layer, (&shaped, (lx, (r.min_y() + r.size.height * 0.45).round()), p.text));
        let note = match (&kind, confidence) {
            (Kind::Waiting(_), Some(c)) => {
                format!("{} · {}", t("relations.inferred"), confidence_word(c))
            }
            (Kind::Accepted(_), _) => t("relations.virtual_key"),
            _ => t("relations.ignored"),
        };
        let note_color = match (&kind, confidence) {
            (Kind::Waiting(_), Some(Confidence::High)) => p.terminal_ansi[3],
            (Kind::Accepted(_), _) => p.terminal_ansi[2],
            _ => p.text_muted,
        };
        let note = ds::ellipsize(pen.text, (&note, &small), max);
        let shaped = pen.text.shape_line(&note, &small);
        draw_text(
            pen.layer,
            (&shaped, (lx, (r.min_y() + r.size.height * 0.80).round()), note_color),
        );
        if let Some(hit) = row_hit {
            self.hits.push((r, hit));
        }
        self.hits.extend(button_hits);
    }

    /// The list of the relations found from names, over the diagram's right side: those
    /// waiting (accept, set aside), those accepted and those set aside (each undone).
    fn paint_list(&mut self, pen: &mut ScenePen<'_, '_>, area: Rect) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let w = super::list_width(area.size.width, ds.scale);
        let panel = Rect::new(
            (area.max_x() - w - px(space::LG), area.min_y() + px(space::LG)),
            (w, area.size.height - px(LIST_MARGINS)),
        );
        let layer = scene.push_layer(Some(area));
        ds::surface((layer, ds), panel, (ds::Elevation::Medium, radius::LG));
        self.hits.push((panel, Hit::List));
        let pad = px(space::LG);
        let head = self.paint_list_head(&mut Pen { layer, text, icons, ds }, (panel, pad));
        // The rows, scrolled, clipped to the panel.
        let body = Rect::new(
            (panel.min_x(), head.max_y() + ds.line()),
            (panel.size.width, panel.max_y() - head.max_y() - px(LIST_BOTTOM)),
        );
        let rows = scene.push_layer(Some(body));
        let row_h = px(LIST_ROW_H);
        let section_h = px(LIST_SECTION_H);
        let small = ds.ui_font(type_scale::SMALL);
        let mut y = body.min_y() + px(space::XS) - (self.list_scroll * ds.scale).round();
        let graph = self.graph.clone();
        let undecided = self.undecided().to_vec();
        let accepted = self.notes.virtual_keys.clone();
        let ignored = self.notes.ignored.clone();
        if undecided.is_empty() && accepted.is_empty() && ignored.is_empty() {
            ds::empty_state(
                &mut Pen { layer: rows, text, icons, ds },
                body,
                (&t("relations.found_none"), Some(&t("relations.found_none_detail"))),
            );
            return;
        }
        let section =
            |rows: &mut render_api::Layer, text: &mut TextSystem, y: &mut f32, title: String| {
                let shaped = text.shape_line(&title, &small);
                draw_text(
                    rows,
                    (
                        &shaped,
                        (body.min_x() + pad, ds::optical_baseline(*y, section_h, &small)),
                        p.text_muted,
                    ),
                );
                *y += section_h;
            };
        let items = list_items(&undecided, (accepted.len(), ignored.len()));
        for (title, kind) in items {
            if let Some(title) = title {
                section(rows, text, &mut y, title);
            }
            let r = Rect::new(
                (body.min_x() + px(LIST_ROW_INSET), y),
                (body.size.width - px(space::MD), row_h),
            );
            y += row_h;
            if r.max_y() < body.min_y() || r.min_y() > body.max_y() {
                continue;
            }
            let (key, confidence) = match &kind {
                Kind::Waiting(i) => (self.found[*i].key.clone(), Some(self.found[*i].confidence)),
                Kind::Accepted(i) => (accepted[*i].clone(), None),
                Kind::Ignored(i) => (ignored[*i].clone(), None),
            };
            let table = graph.as_ref().and_then(|g| g.find(&key.table));
            let pen = &mut Pen { layer: rows, text, icons, ds };
            self.paint_found_row(pen, (&key, kind, confidence), (r, table.map(Hit::ListRow)));
        }
    }
}

/// The list's rows in order, each group's first with its title: those waiting (their places
/// among those found), the `accepted`, the `ignored`.
fn list_items(
    undecided: &[usize],
    (accepted, ignored): (usize, usize),
) -> Vec<(Option<String>, Kind)> {
    let mut items: Vec<(Option<String>, Kind)> = Vec::new();
    for (n, &i) in undecided.iter().enumerate() {
        let title = (n == 0).then(|| tr!("relations.found_waiting", count = undecided.len()));
        items.push((title, Kind::Waiting(i)));
    }
    for i in 0..accepted {
        let title = (i == 0).then(|| tr!("relations.found_accepted", count = accepted));
        items.push((title, Kind::Accepted(i)));
    }
    for i in 0..ignored {
        let title = (i == 0).then(|| tr!("relations.found_ignored", count = ignored));
        items.push((title, Kind::Ignored(i)));
    }
    items
}

/// A relation in the list of those found from names: waiting (its place among those found),
/// accepted or set aside (its place among those).
#[derive(Clone, Copy)]
enum Kind {
    Waiting(usize),
    Accepted(usize),
    Ignored(usize),
}

/// A table card's header: `T` (a view: `V`), its name, its schema when the source has
/// several (else its rows, as the engine estimates them; a table only named: why).
fn card_header(
    pen: Pen<'_, '_>,
    (fonts, several_schemas, table): (&CardFonts, bool, &GraphTable),
    (r, k): (Rect, f32),
) -> Rect {
    let p: &Palette = pen.ds.palette;
    let (glyph, color) = match (table.external, table.kind) {
        (true, _) => ("T", p.text_muted),
        (false, TableKind::View) => ("V", p.terminal_ansi[5]),
        (false, TableKind::Table) => ("T", p.accent),
    };
    let subtitle = if table.external {
        t("relations.external")
    } else if several_schemas {
        table.table().schema.clone().unwrap_or_default()
    } else {
        table.rows.map(|n| tr!("relations.rows", count = n)).unwrap_or_default()
    };
    let header = Header {
        glyph,
        color,
        title: &table.table().name,
        subtitle: &subtitle,
        muted: table.external,
    };
    diagram::card_header(pen, (fonts, header), (r, k))
}

/// How many rows meet at each end of a line through screen `points`: `1` where it ends
/// (the table pointed to), `n` (or `1`) where it starts.
fn cardinality(
    pen: Pen<'_, '_>,
    (points, dir, k): (&[Point], Dir, f32),
    (cardinality, color): (Cardinality, Rgba),
) {
    let Pen { layer, text, ds, .. } = pen;
    let (Some(&start), Some(&next), Some(&tip)) = (points.first(), points.get(1), points.last())
    else {
        return;
    };
    let font = Font::new(ds.palette.ui_font.clone(), (10.0 * k).round().max(7.0))
        .with_weight(Font::SEMIBOLD);
    let many = match cardinality {
        Cardinality::OneToMany => "n",
        Cardinality::OneToOne => "1",
    };
    let shaped = text.shape_line(many, &font);
    let x = if next.x < start.x { start.x - 5.0 * k - shaped.width } else { start.x + 5.0 * k };
    draw_text(layer, (&shaped, (x.round(), (start.y + 13.0 * k).round()), color));
    let one = text.shape_line("1", &font);
    let head = (10.0 * k).max(5.0);
    let x = match dir {
        Dir::Left => tip.x + head + 3.0 * k,
        _ => tip.x - head - 3.0 * k - one.width,
    };
    draw_text(layer, (&one, (x.round(), (tip.y + 13.0 * k).round()), color));
}

/// What joins two tables, in a pill at `r` beside its line (the line itself left in view);
/// the line asked for (`strong`) outlined in its color.
fn label(pen: Pen<'_, '_>, (r, label): (Rect, &str), (font, color, strong): (&Font, Rgba, bool)) {
    let Pen { layer, text, icons, ds } = pen;
    let p = ds.palette;
    // The pill is the place found for it: its sizes given back in logical pixels.
    let logical = |v: f32| v / ds.scale;
    ds::Badge::new(label)
        .font(font)
        .color(p.text)
        .fill(p.popup_background)
        .border(color.with_alpha(if strong { LABEL_BORDER_STRONG } else { LABEL_BORDER }))
        .size(ds::BadgeSize::Custom(logical(r.size.height)))
        .min_width(logical(r.size.width))
        .pad(0.0)
        .centered()
        .paint(&mut Pen { layer, text, icons, ds }, r.min_x(), r.min_y() + r.size.height / 2.0);
}

/// A line's label's outline: its alpha of the line's color, and the line asked for's.
const LABEL_BORDER: f32 = 0.5;
const LABEL_BORDER_STRONG: f32 = 0.9;

/// A line's label in a word: the columns and what they point to (`user_id → users.id`);
/// the table it starts from is where it starts.
fn short_label(graph: &SchemaGraph, link: &Link) -> String {
    let to = graph.tables.get(link.to).map_or("?", |t| t.table().name.as_str());
    let side = |columns: &[String]| match columns {
        [one] => one.clone(),
        many => format!("({})", many.join(", ")),
    };
    format!("{} → {to}.{}", side(&link.columns), side(&link.references))
}

/// A line's whole label: both ends and its kind (`orders.user_id → users.id · virtual
/// key`).
fn whole_label(graph: &SchemaGraph, link: &Link) -> String {
    match link.origin {
        Origin::Real => graph.label(link),
        Origin::Virtual => format!("{} · {}", graph.label(link), t("relations.virtual")),
        Origin::Inferred(c) => {
            format!("{} · {}, {}", graph.label(link), t("relations.inferred"), confidence_word(c))
        }
    }
}

/// A line's kind in words, and its color: the engine's key, one accepted, one found from
/// names (how sure).
fn kind_note(origin: Origin, p: &Palette) -> (String, Rgba) {
    match origin {
        Origin::Real => (t("relations.fk"), p.text_muted),
        Origin::Virtual => (t("relations.virtual"), p.terminal_ansi[2]),
        Origin::Inferred(c) => (
            format!("{} · {}", t("relations.inferred"), confidence_word(c)),
            if c == Confidence::High { p.terminal_ansi[3] } else { p.text_muted },
        ),
    }
}

impl RelationsView {
    /// Where a line's popover points (screen): the click, else the middle of the line drawn.
    fn popover_anchor(&self, key: &EdgeKey, at: Option<Point>) -> Option<Point> {
        let anchor = at.or_else(|| {
            let l = key.find(&self.drawn)?;
            let edge = self.layout.layout.edges.iter().find(|e| e.kind == l)?;
            let (a, b) = match edge.points.len() {
                0 => return None,
                1 => (edge.points[0], edge.points[0]),
                n => (edge.points[(n - 1) / 2], edge.points[n / 2]),
            };
            Some(Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0))
        });
        anchor.map(|a| self.view.to_screen(a))
    }

    /// The popover's place, `w` × `h`: under `anchor` (over it when there's no room), in what
    /// the bars and the list leave of the area, `POPOVER_GAP` from the bar of controls.
    fn popover_rect(&self, ds: &Ctx<'_>, (anchor, w, h): (Point, f32, f32)) -> Rect {
        let px = |v: f32| ds.px(v);
        let visible = self.view.visible();
        let floor = visible.max_y().min(self.bar.min_y() - px(ds::POPOVER_GAP));
        let room = Rect::new(
            (visible.min_x() + px(space::SM), visible.min_y() + px(space::SM)),
            (
                (visible.size.width - px(space::LG)).max(w),
                (floor - visible.min_y() - px(space::SM)).max(h),
            ),
        );
        let below = anchor.y + px(ds::POPOVER_GAP);
        let top =
            if below + h <= room.max_y() { below } else { anchor.y - px(ds::POPOVER_GAP) - h };
        let r = clamp_into(
            Rect::new(((anchor.x - w / 2.0).round(), top.round()), (w, h.round())),
            room,
        );
        Rect::new((r.min_x().round(), r.min_y().round()), (w, h.round()))
    }

    /// A line's popover: what it joins, its kind, what can be decided about it (accept,
    /// set aside, undo), and its two tables to go to. Under where it was clicked (over it
    /// when there's no room), in what the bars leave of the area, `POPOVER_GAP` from the
    /// bar of controls.
    fn paint_popover(&mut self, pen: &mut ScenePen<'_, '_>, area: Rect) {
        let ScenePen { scene, text, icons, ds } = pen.lend();
        let Some((key, at)) = self.popover.clone() else { return };
        let Some(graph) = self.graph.clone() else { return };
        let Some(link) = key.find(&graph).and_then(|l| graph.links.get(l)) else { return };
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        // Where: the click, else the middle of the line drawn.
        let Some(anchor) = self.popover_anchor(&key, at) else { return };

        let title = graph.label(link);
        let (note, note_color) = kind_note(link.origin, p);
        let title_font = ds.code_font(-1.0);
        let note_font = ds.ui_font(type_scale::SMALL);
        let (decisions, goes) = popover_actions(&graph, link);
        let pad = px(POPOVER_PAD);
        let gap = px(POPOVER_PART_GAP);
        let button_h = px(button_size::MEDIUM);
        let soft_w = |text: &mut TextSystem, label: &str| {
            ds::button_width((text, ds), &ButtonSpec::new(ButtonKind::Soft).label(label), button_h)
        };
        let row_w = |text: &mut TextSystem, labels: &[&str]| {
            labels.iter().map(|l| soft_w(text, l)).sum::<f32>()
                + gap * labels.len().saturating_sub(1) as f32
        };
        let decision_labels: Vec<&str> = decisions.iter().map(|d| d.0.as_str()).collect();
        let go_labels: Vec<&str> = goes.iter().map(|g| g.0.as_str()).collect();
        let content = text
            .shape_line(&title, &title_font)
            .width
            .max(text.shape_line(&note, &note_font).width)
            .max(row_w(text, &decision_labels))
            .max(row_w(text, &go_labels));
        let w = (content + 2.0 * pad)
            .max(px(POPOVER_LEAST))
            .min(area.size.width - px(space::LG))
            .round();
        let title_h = px(POPOVER_TITLE_H);
        let note_h = px(POPOVER_NOTE_H);
        let mut h = pad + title_h + note_h + px(POPOVER_BUTTONS_GAP) + button_h + pad;
        if !decisions.is_empty() {
            h += button_h + px(space::SM);
        }
        let r = self.popover_rect(ds, (anchor, w, h));

        let layer = scene.push_layer(Some(area));
        ds::surface((layer, ds), r, (ds::Elevation::Medium, radius::LG));
        self.hits.push((r, Hit::Popover));
        let x = r.min_x() + pad;
        let max = r.size.width - 2.0 * pad;
        let mut y = r.min_y() + pad;
        let shown = ds::ellipsize(text, (&title, &title_font), max);
        let shaped = text.shape_line(&shown, &title_font);
        draw_text(layer, (&shaped, (x, ds::optical_baseline(y, title_h, &title_font)), p.text));
        y += title_h;
        let shown = ds::ellipsize(text, (&note, &note_font), max);
        let shaped = text.shape_line(&shown, &note_font);
        draw_text(layer, (&shaped, (x, ds::optical_baseline(y, note_h, &note_font)), note_color));
        y += note_h + px(POPOVER_BUTTONS_GAP);
        let mut row = |text: &mut TextSystem, items: Vec<(String, Tone, Hit)>, y: f32| {
            let mut left = x;
            for (label, tone, hit) in items {
                let spec = ButtonSpec::new(ButtonKind::Soft)
                    .label(&label)
                    .tone(tone)
                    .hovered(self.hover == Some(hit));
                let w = ds::button_width((text, ds), &spec, button_h);
                let b = soft_rect((text, ds), &spec, (left + w, y + button_h / 2.0));
                ds::button(&mut Pen { layer, text, icons, ds }, b, spec);
                self.hits.push((b, hit));
                left = b.max_x() + gap;
            }
        };
        if !decisions.is_empty() {
            row(text, decisions, y);
            y += button_h + px(space::SM);
        }
        let goes = goes.into_iter().map(|(l, h)| (l, Tone::Accent, h)).collect();
        row(text, goes, y);
    }
}

/// A button of a line's popover: its label, its tone, what it does.
type Decision = (String, Tone, Hit);

/// A line's popover's buttons: what can be decided about it (accept, set aside, undo), then
/// its tables to go to (one when it joins a table to itself).
fn popover_actions(graph: &SchemaGraph, link: &Link) -> (Vec<Decision>, Vec<(String, Hit)>) {
    let decisions: Vec<(String, Tone, Hit)> = match link.origin {
        Origin::Inferred(_) => vec![
            (t("relations.accept"), Tone::Accent, Hit::PopAccept),
            (t("relations.ignore"), Tone::Neutral, Hit::PopIgnore),
        ],
        Origin::Virtual => vec![(t("relations.undo_decision"), Tone::Neutral, Hit::PopUndo)],
        Origin::Real => Vec::new(),
    };
    let name = |t: usize| graph.tables.get(t).map(|t| t.table().name.clone());
    let mut targets = vec![(link.from, name(link.from))];
    if link.to != link.from {
        targets.push((link.to, name(link.to)));
    }
    let goes: Vec<(String, Hit)> = targets
        .into_iter()
        .filter_map(|(t, n)| Some((tr!("relations.go_to", table = n?), Hit::GoTo(t))))
        .collect();
    (decisions, goes)
}
