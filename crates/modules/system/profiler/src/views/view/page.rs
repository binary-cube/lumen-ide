//! The recording's page, drawn from our components: a header (what it is, where it ran,
//! its actions), "What stands out" (each finding with its severity's icon), the figures as
//! metric cards with their charts, the timeline (the CPU and the frames over the recording,
//! a time axis, the values under the mouse), then tables in the look every table has
//! (`ui_components::table`: the header band with subtitles, alternating rows, the lines
//! between columns), a share drawn as a bar in its cell.

use i18n::t;
use icons::Icons;
use kernel::{Point, Rect, Rgba};
use render_api::{Layer, Quad, Scene};
use text_layout::{Font, TextSystem};
use ui_components::charts::spark::{Plot, Reduce, Samples};
use ui_components::charts::{Chart, ChartLook};
use ui_components::ds::Pen;
use ui_components::ds::space;
use ui_components::ds::type_scale;
use ui_components::ds::{self, Ctx, radius};
use ui_components::metric_card::{CardForm, CardSeries, MetricCard, metric_card};
use ui_components::table;

/// The page's widest column, its padding, the gap between its blocks (logical pixels).
pub const MAX_W: f32 = 1240.0;
pub const PAD: f32 = 28.0;
/// The header (logical pixels): its height, its buttons' height and their place below its
/// top, the metadata's baseline below it.
const HEADER_H: f32 = 56.0;
const HEADER_BUTTON_H: f32 = 32.0;
const HEADER_BUTTON_TOP: f32 = 6.0;
const META_BASE: f32 = 46.0;
/// A section's title (logical pixels): its line, the room before its detail.
const TITLE_H: f32 = 28.0;
const TITLE_DETAIL_GAP: f32 = 10.0;
/// A card (logical pixels): its inside's inset; a finding's icon, the first one's place below
/// the card's top, its text's start, its detail below its line.
const CARD_PAD: f32 = 14.0;
const FINDING_ICON: f32 = 16.0;
const FINDINGS_TOP: f32 = 6.0;
const FINDING_TEXT_X: f32 = 42.0;
const FINDING_DETAIL_DOWN: f32 = 19.0;
/// The timeline (logical pixels): its axis, the room above and below its lanes.
const AXIS_H: f32 = 24.0;
const TIMELINE_PAD: f32 = 10.0;
/// A table's cell (logical pixels): its label's width at most, the room after it.
const CELL_LABEL_W: f32 = 110.0;
const CELL_GAP: f32 = 10.0;
/// A card's ground and a table's (of the text's color).
const CARD_FILL: f32 = 0.025;
const TABLE_FILL: f32 = 0.02;

const GAP: f32 = 22.0;
/// A table's row, a finding's row, a metric card, the timeline (logical pixels).
const ROW_H: f32 = 30.0;
const FINDING_H: f32 = 34.0;
/// A table row under the mouse: the text's alpha.
const ROW_HOVER: f32 = 0.05;
/// A cell's share bar: its track (the text's alpha), its narrowest fill and its corners
/// (logical pixels).
const BAR_TRACK: f32 = 0.06;
const BAR_MIN: f32 = 2.0;
const BAR_RADIUS: f32 = 3.0;
const CARD_H: f32 = 118.0;
const TIMELINE_H: f32 = 150.0;
/// The flame graph's band and axis, and each of its levels (logical pixels).
const FLAME_TOP: f32 = 66.0;
const FLAME_ROW: f32 = 25.0;
/// The rows a table shows at most.
pub const ROWS: usize = 12;

/// What the page's controls are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Copy,
    Reveal,
}

/// A table's column: its name, its subtitle, its share of the width, numbers on the right.
pub struct Col<'a> {
    pub name: &'a str,
    pub sub: &'a str,
    pub share: f32,
    pub right: bool,
}

pub use crate::application::prepared::Cell;

/// A metric card: its label, value, line under it, chart, color, chart's top.
pub type Card<'a> = (&'a str, String, String, Option<&'a Plot>, Rgba, f32);

/// Where the page is drawn and what it found.
pub struct Page<'a, 'c> {
    pub scene: &'a mut Scene,
    pub text: &'a mut TextSystem,
    pub icons: &'a Icons,
    pub ds: &'a Ctx<'c>,
    /// Its column, the next block's top.
    pub x: f32,
    pub width: f32,
    pub y: f32,
    /// The visible area (blocks wholly outside it are skipped).
    pub clip: Rect,
    pub mouse: Option<Point>,
    pub hits: Vec<(Rect, Hit)>,
    pub hover: Option<Hit>,
    /// The timeline's chart area, for the mouse's reading.
    pub timeline: Option<Rect>,
    /// The flame graph's area (its clicks, its hover).
    pub flame: Option<Rect>,
    /// The tables' rows as drawn: where, and their place in the rows given.
    pub rows: Vec<(Rect, usize)>,
    /// The row lit (under the mouse) in a table whose rows are clickable.
    pub lit_row: Option<usize>,
    /// The rows a table shows at most.
    pub max_rows: usize,
}

/// The page's column in `bounds`: its left and its width (centered, at most [`MAX_W`],
/// the scrollbar's lane kept free).
pub fn column(ds: &Ctx<'_>, bounds: Rect) -> (f32, f32) {
    let lane = ui_components::Scrollbar::track_thickness(ds.scale) + ds.px(space::SM);
    let room = (bounds.size.width - 2.0 * ds.px(PAD) - lane).max(0.0);
    let width = room.min(ds.px(MAX_W));
    (bounds.min_x() + ds.px(PAD) + ((room - width) / 2.0).max(0.0), width)
}

impl<'a, 'c> Page<'a, 'c> {
    /// A page whose column is `(x, width)` and first block's top `y`, drawn within `clip`.
    pub fn new(
        (scene, text, icons): (&'a mut Scene, &'a mut TextSystem, &'a Icons),
        ds: &'a Ctx<'c>,
        ((x, width, y), clip): ((f32, f32, f32), Rect),
    ) -> Self {
        Self {
            scene,
            text,
            icons,
            ds,
            x,
            width,
            y,
            clip,
            mouse: None,
            hits: Vec::new(),
            hover: None,
            timeline: None,
            flame: None,
            rows: Vec::new(),
            lit_row: None,
            max_rows: ROWS,
        }
    }
}

impl Page<'_, '_> {
    fn px(&self, v: f32) -> f32 {
        self.ds.px(v)
    }

    /// The file still being read: a loader where the page starts.
    pub fn loading(&mut self) {
        let reading = t("profiler.reading");
        let loader = ds::Loader::with_text(&reading);
        let top = self.clip.min_y() + self.px(PAD);
        let layer = self.scene.push_layer(Some(self.clip));
        ds::loader(
            &mut Pen { layer, text: self.text, icons: self.icons, ds: self.ds },
            (self.x, top),
            &loader,
        );
    }

    /// The header: its title, where it ran, its actions on the right.
    pub fn header(&mut self, title: &str, meta: &str) {
        let ds = self.ds;
        let p = ds.palette;
        let h = self.px(HEADER_H);
        let (copy, reveal) = (t("profiler.copy_summary"), t("profiler.reveal"));
        let bw = ds::primary_width(self.text, ds, &[&copy, &reveal]);
        let bh = self.px(HEADER_BUTTON_H);
        let reveal_r =
            Rect::new((self.x + self.width - bw, self.y + self.px(HEADER_BUTTON_TOP)), (bw, bh));
        let copy_r =
            Rect::new((reveal_r.min_x() - self.px(space::SM) - bw, reveal_r.min_y()), (bw, bh));
        let (hover_copy, hover_reveal) =
            (self.hover == Some(Hit::Copy), self.hover == Some(Hit::Reveal));
        let (x, y, room) = (self.x, self.y, copy_r.min_x() - self.x - self.px(space::LG));
        let text = &mut *self.text;
        let layer = self.scene.push_layer(Some(self.clip));
        let big = ds.ui_font(type_scale::DISPLAY_XL).with_weight(Font::SEMIBOLD);
        ds::draw_ellipsized(
            (layer, text),
            (title, &big, p.text),
            ((x, y + ds.px(space::XL)), room),
        );
        let small = ds.ui_font(type_scale::SECONDARY);
        ds::draw_ellipsized(
            (layer, text),
            (meta, &small, p.text_muted),
            ((x, y + ds.px(META_BASE)), room),
        );
        ds::secondary_button(
            &mut Pen { layer, text, icons: self.icons, ds },
            (copy_r, &copy),
            (true, hover_copy),
        );
        ds::secondary_button(
            &mut Pen { layer, text, icons: self.icons, ds },
            (reveal_r, &reveal),
            (true, hover_reveal),
        );
        self.hits.push((copy_r, Hit::Copy));
        self.hits.push((reveal_r, Hit::Reveal));
        self.y += h + self.px(GAP);
    }

    /// A block's title over it.
    pub fn title(&mut self, title: &str, detail: &str) {
        let ds = self.ds;
        let (x, y, width) = (self.x, self.y, self.width);
        let text = &mut *self.text;
        let layer = self.scene.push_layer(Some(self.clip));
        let font = ds.ui_font(type_scale::HEADING_SM).with_weight(Font::SEMIBOLD);
        let (drawn, _) = ds::draw_ellipsized(
            (layer, text),
            (title, &font, ds.palette.text),
            ((x, y + ds.px(space::LG)), width),
        );
        if !detail.is_empty() {
            let small = ds.ui_font(type_scale::LABEL);
            let dx = x + drawn + ds.px(TITLE_DETAIL_GAP);
            ds::draw_ellipsized(
                (layer, text),
                (detail, &small, ds.palette.text_muted),
                ((dx, y + ds.px(space::LG)), (width - drawn).max(0.0)),
            );
        }
        self.y += self.px(TITLE_H);
    }

    /// A card's surface (as the page's others: rounded, its edge).
    fn card(layer: &mut Layer, ds: &Ctx<'_>, r: Rect) {
        layer.quad(
            Quad::filled(r, ds.palette.text.with_alpha(CARD_FILL))
                .rounded(ds.px(radius::MD))
                .bordered(ds.line(), ds.palette.card_border),
        );
    }

    /// What stands out: each finding on its row, its severity's icon and color before it,
    /// what to do under it (muted); none: said so, in the success's tone.
    pub fn findings(&mut self, rows: &[(ui_components::severity::Level, String, String)]) {
        let ds = self.ds;
        let p = ds.palette;
        let row_h = ds.px(if rows.is_empty() { FINDING_H } else { FINDING_H + 18.0 });
        let h = row_h * rows.len().max(1) as f32 + ds.px(space::MD);
        let r = Rect::new((self.x, self.y), (self.width, h));
        let (icons, text) = (self.icons, &mut *self.text);
        let layer = self.scene.push_layer(Some(self.clip));
        Self::card(layer, ds, r);
        let font = ds.ui_font(type_scale::FIELD);
        let small = ds.ui_font(type_scale::LABEL);
        let s = ds.px(FINDING_ICON);
        let mut y = r.min_y() + ds.px(FINDINGS_TOP);
        let calm = [(
            ui_components::severity::Level::Info,
            t("profiler.nothing_stands_out"),
            String::new(),
        )];
        let shown: &[(ui_components::severity::Level, String, String)] =
            if rows.is_empty() { &calm } else { rows };
        for (i, (level, sentence, advice)) in shown.iter().enumerate() {
            if i > 0 {
                ds::Divider::across((r.min_x() + ds.px(CARD_PAD), r.max_x() - ds.px(CARD_PAD)), y)
                    .paint((layer, ds));
            }
            let color = if rows.is_empty() { ds::Tone::Success.color(p) } else { level.color(p) };
            let name = if rows.is_empty() { "check" } else { level.icon() };
            let first = y + ds.px(FINDING_H) / 2.0;
            if let Some(id) = icons.id(name) {
                let at =
                    Rect::new((r.min_x() + ds.px(CARD_PAD), (first - s / 2.0).round()), (s, s));
                ui_kit::draw_icon((layer, icons), (id, at, color));
            }
            let tx = r.min_x() + ds.px(FINDING_TEXT_X);
            let room = r.max_x() - tx - ds.px(CARD_PAD);
            let base = ds::optical_baseline(y, ds.px(FINDING_H), &font);
            ds::draw_ellipsized((layer, text), (sentence, &font, p.text), ((tx, base), room));
            if !advice.is_empty() {
                let base = base + ds.px(FINDING_DETAIL_DOWN);
                let line = format!("→ {advice}");
                ds::draw_ellipsized(
                    (layer, text),
                    (&line, &small, p.text_muted),
                    ((tx, base), room),
                );
            }
            y += row_h;
        }
        self.y += h + self.px(GAP);
    }

    /// The figures: a metric card each, its chart under its value.
    pub fn cards(&mut self, cards: &[Card<'_>]) {
        let ds = self.ds;
        let gap = self.px(space::MD);
        let n = cards.len().max(1) as f32;
        let w = ((self.width - gap * (n - 1.0)) / n).floor();
        let h = self.px(CARD_H);
        let (icons, text) = (self.icons, &mut *self.text);
        let layer = self.scene.push_layer(Some(self.clip));
        for (i, (label, value, sub, plot, color, max)) in cards.iter().enumerate() {
            let r = Rect::new((self.x + i as f32 * (w + gap), self.y), (w, h));
            let series: Vec<CardSeries<'_>> =
                plot.iter().map(|plot| CardSeries { plot, color: *color, label }).collect();
            let card = MetricCard {
                label,
                value,
                sub: Some(sub.as_str()).filter(|s| !s.is_empty()),
                warning: false,
                series: &series,
                max: *max,
                hovered: false,
                active: false,
                focused: false,
            };
            metric_card(&mut Pen { layer, text, icons, ds }, r, (&card, CardForm::Card));
        }
        self.y += h + self.px(GAP);
    }

    /// The timeline: the recording's series (CPU, frames, network, disk) each in its lane
    /// along one time axis — the app's one chart, its tooltip telling every series at the
    /// moment under the mouse.
    pub fn timeline(&mut self, chart: &mut Chart, look: &ChartLook, lanes: usize) {
        let ds = self.ds;
        let lane = self.px(TIMELINE_H) / lanes.max(1) as f32;
        let axis_h = self.px(AXIS_H);
        let h = lane * lanes.max(1) as f32 + axis_h + self.px(TIMELINE_PAD * 2.0);
        let r = Rect::new((self.x, self.y), (self.width, h));
        let area = Rect::new(
            (r.min_x() + self.px(CARD_PAD), r.min_y() + self.px(TIMELINE_PAD)),
            (
                (r.size.width - self.px(CARD_PAD * 2.0)).max(1.0),
                (h - self.px(TIMELINE_PAD * 2.0)).max(1.0),
            ),
        );
        let layer = self.scene.push_layer(Some(self.clip));
        Self::card(layer, ds, r);
        chart.paint(&mut Pen { layer, text: self.text, icons: self.icons, ds }, look, area);
        self.timeline = Some(area);
        self.y += h + self.px(GAP);
    }

    /// A table in the look every table has: the header band with each column's name and
    /// subtitle, the rows alternating, the lines between the columns; a share as a bar.
    pub fn table(&mut self, cols: &[Col<'_>], rows: &[Vec<Cell>]) {
        let ds = self.ds;
        let p = ds.palette;
        let header_h = self.px(table::HEADER_H);
        let row_h = self.px(ROW_H);
        let shown = rows.len().clamp(1, self.max_rows.max(1));
        let hidden = rows.len().saturating_sub(shown);
        let more = if hidden > 0 { 1 } else { 0 };
        let h = header_h + row_h * (shown + more) as f32;
        let r = Rect::new((self.x, self.y), (self.width, h));
        if r.max_y() < self.clip.min_y() || r.min_y() > self.clip.max_y() {
            self.y += h + self.px(GAP);
            return;
        }
        let total: f32 = cols.iter().map(|c| c.share).sum::<f32>().max(f32::EPSILON);
        let mut edges = vec![r.min_x()];
        for c in cols {
            let last = *edges.last().unwrap_or(&r.min_x());
            edges.push(last + r.size.width * c.share / total);
        }
        let header = Rect::new((r.min_x(), r.min_y()), (r.size.width, header_h));
        {
            let layer = self.scene.push_layer(Some(self.clip));
            layer.quad(
                Quad::filled(r, p.text.with_alpha(TABLE_FILL))
                    .rounded(ds.px(radius::MD))
                    .bordered(ds.line(), p.card_border),
            );
        }
        table::header_band_rounded(self.scene, ds, (header, ds.px(radius::MD)));
        let text = &mut *self.text;
        let layer = self.scene.push_layer(Some(self.clip));
        let pad = ds.px(table::CELL_PAD);
        paint_heads(&mut Pen { layer, text, icons: self.icons, ds }, cols, (&edges, header));
        table::header_rule(layer, ds, header);
        let font = ds.ui_font(type_scale::FIELD);
        if rows.is_empty() {
            let base = ds::optical_baseline(header.max_y(), row_h, &font);
            let empty = t("profiler.nothing");
            ds::draw_ellipsized(
                (layer, text),
                (&empty, &font, p.text_muted),
                ((r.min_x() + pad, base), r.size.width),
            );
        }
        for (n, row) in rows.iter().take(self.max_rows.max(1)).enumerate() {
            let top = header.max_y() + row_h * n as f32;
            let line =
                Rect::new((r.min_x() + ds.line(), top), (r.size.width - 2.0 * ds.line(), row_h));
            table::stripe((layer, ds), line, n);
            ds::RowHighlight::new(false, self.lit_row == Some(n))
                .radius(0.0)
                .hover(ds::HoverFill::Faint(ROW_HOVER))
                .paint(layer, ds, line);
            self.rows.push((line, n));
            table::column_lines(
                (layer, ds),
                edges[1..edges.len() - 1].iter().copied(),
                ((top, row_h), r),
            );
            let pen = &mut Pen { layer, text, icons: self.icons, ds };
            for (i, cell) in row.iter().enumerate() {
                let Some(c) = cols.get(i) else { continue };
                paint_cell(pen, (cell, c), ((edges[i] + pad, edges[i + 1] - pad), (top, row_h)));
            }
        }
        // What didn't fit: said in a row of its own.
        if hidden > 0 {
            let top = header.max_y() + row_h * shown as f32;
            let base = ds::optical_baseline(top, row_h, &font);
            let said = i18n::tr!("profiler.more_rows", count = hidden);
            ds::draw_ellipsized(
                (layer, text),
                (&said, &font, p.text_muted),
                ((r.min_x() + pad, base), r.size.width - 2.0 * pad),
            );
        }
        self.y += h + self.px(GAP);
    }
}

impl Page<'_, '_> {
    /// The flame graph in a card (or, nothing timed, said so).
    pub fn flame(&mut self, icicle: &mut ui_components::Icicle, depth: usize) {
        let ds = self.ds;
        let any = depth > 0;
        // Its band, its axis, a row a level (a little room under the deepest).
        let h =
            self.px(if any { FLAME_TOP + FLAME_ROW * depth as f32 + 16.0 } else { ROW_H * 1.5 });
        let r = Rect::new((self.x, self.y), (self.width, h));
        {
            let layer = self.scene.push_layer(Some(self.clip));
            Self::card(layer, ds, r);
        }
        let inner = Rect::new(
            (r.min_x() + ds.px(space::SM), r.min_y() + ds.px(space::SM)),
            (r.size.width - ds.px(space::LG), r.size.height - ds.px(space::LG)),
        );
        if any && inner.intersect(&self.clip).is_some() {
            icicle.paint(ui_components::IciclePaint {
                bounds: inner,
                scale: ds.scale,
                text: self.text,
                scene: self.scene,
                palette: ds.palette,
                icons: self.icons,
                clip: Some(self.clip),
            });
            self.flame = Some(inner);
        } else if !any {
            let layer = self.scene.push_layer(Some(self.clip));
            let font = ds.ui_font(type_scale::FIELD);
            let base = ds::optical_baseline(r.min_y(), r.size.height, &font);
            let none = t("profiler.flame_none");
            ds::draw_ellipsized(
                (layer, self.text),
                (&none, &font, ds.palette.text_muted),
                ((r.min_x() + ds.px(CARD_PAD), base), r.size.width),
            );
        }
        self.y += h + self.px(GAP);
    }
}

/// A plot of `values` on `columns` buckets (the highest in each: a spike stays seen).
pub fn plot(values: &[f32], columns: usize) -> Plot {
    Plot::build(Samples::new(values), (values.len().max(1), columns.max(1)), Reduce::Max)
}

/// A cell of column `c` between `left` and `right` on the row at `top`: a text (muted, or in
/// the code font on the right for a number), or a share as a bar with what it says after it.
fn paint_cell(
    pen: &mut Pen<'_, '_>,
    (cell, c): (&Cell, &Col<'_>),
    ((left, right), (top, row_h)): ((f32, f32), (f32, f32)),
) {
    let ds = pen.ds;
    let p = ds.palette;
    let font = ds.ui_font(type_scale::FIELD);
    let mono = ds.code_font(-1.0);
    let room = (right - left).max(0.0);
    match cell {
        Cell::Text(s) | Cell::Muted(s) => {
            let color = if matches!(cell, Cell::Muted(_)) { p.text_muted } else { p.text };
            let f = if c.right { &mono } else { &font };
            let base = ds::optical_baseline(top, row_h, f);
            let w = pen.text.shape_line(s, f).width.min(room);
            let x = if c.right { right - w } else { left };
            ds::draw_ellipsized(
                (&mut *pen.layer, &mut *pen.text),
                (s, f, color),
                ((x, base), room),
            );
        }
        Cell::Bar(share, said, color) => {
            let label_w = ds.px(CELL_LABEL_W).min(room * 0.45);
            let track = Rect::new(
                (left, top + row_h * 0.38),
                ((room - label_w - ds.px(CELL_GAP)).max(0.0), row_h * 0.24),
            );
            ds::ProgressBar::of(*share)
                .tone(*color)
                .track_alpha(BAR_TRACK)
                .min_fill(BAR_MIN)
                .radius(BAR_RADIUS)
                .paint_bar(&mut *pen.layer, ds, track);
            let base = ds::optical_baseline(top, row_h, &mono);
            let w = pen.text.shape_line(said, &mono).width.min(label_w);
            ds::draw_ellipsized(
                (&mut *pen.layer, &mut *pen.text),
                (said, &mono, p.text),
                ((right - w, base), label_w),
            );
        }
    }
}

/// The columns' names and subtitles in the header band (`edges`: the columns' edges), the
/// edges between them.
fn paint_heads(pen: &mut Pen<'_, '_>, cols: &[Col<'_>], (edges, header): (&[f32], Rect)) {
    let ds = pen.ds;
    let pad = ds.px(table::CELL_PAD);
    for (i, c) in cols.iter().enumerate() {
        let cell =
            Rect::new((edges[i], header.min_y()), (edges[i + 1] - edges[i], header.size.height));
        let head = table::HeaderCell {
            rect: cell,
            name: c.name,
            subtitle: c.sub,
            right: c.right,
            hovered: false,
            sorted: None,
            strong: true,
            pad,
        };
        table::header_cell(pen, &head, 0.0);
        if i + 1 < cols.len() {
            table::header_edge((&mut *pen.layer, ds), (edges[i + 1], header), false);
        }
    }
}
