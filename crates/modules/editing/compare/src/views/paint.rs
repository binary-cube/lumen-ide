//! Painting the comparison: the columns and the composed result, the separators, the overview
//! (its toolbar in `toolbar.rs`).

use crate::views::lines;
use crate::*;
use ui_components::ds::space;
use ui_components::ds::{SegmentedSpec, button_size};

/// The room a difference's choices leave in its row (logical pixels).
const CHOICES_INSET: f32 = 4.0;
/// The most of the result column's width a difference's choices take with their words
/// (`‹ left`): past it, the arrows alone.
const CHOICES_SHARE: f32 = 0.6;
/// The gutters (logical pixels): a side's, and the middle one between the two texts.
const GUTTER: f32 = 30.0;
pub(crate) const MIDDLE_GUTTER: f32 = 12.0;
/// The room a line's text keeps before its column's end (logical pixels).
pub(crate) const TEXT_END_ROOM: f32 = 6.0;
/// The current change's mark down its column (logical pixels).
const CURRENT_MARK_W: f32 = 3.0;
/// The overview of the changes (logical pixels): a change's least height, its inset, its
/// corners.
const OVERVIEW_LEAST: f32 = 3.0;
const OVERVIEW_INSET: f32 = 3.0;
const OVERVIEW_RADIUS: f32 = 2.0;
/// The overview's ground and its thumb (of the text's color), a change not current (of the
/// accent).
const OVERVIEW_FILL: f32 = 0.025;
const OVERVIEW_THUMB: f32 = 0.06;
const OVERVIEW_OTHER: f32 = 0.45;
/// A line's changed part (logical pixels: inset in its row, its corners; its fill of the
/// side's color).
const CHANGE_INSET: f32 = 2.0;
const CHANGE_RADIUS: f32 = 3.0;
const CHANGE_FILL: f32 = 0.22;
/// A missing line's dashes (logical pixels: their step and length; their ink of the text's
/// color).
const BACK_STEP: f32 = 8.0;
const BACK_DASH: f32 = 4.0;
const BACK_INK: f32 = 0.10;
/// The wrap's mark (of the muted color).
const WRAP_MARK_INK: f32 = 0.6;
/// A row's ground: unchanged (of the text's color), changed (of the accent), removed (of
/// red), added (of green).
const NEUTRAL_FILL: f32 = 0.03;
const CHANGED_FILL: f32 = 0.08;
const REMOVED_FILL: f32 = 0.10;
const ADDED_FILL: f32 = 0.12;

impl Compare {
    /// Difference `change`'s choices, right-aligned on its first row in the result column:
    /// `‹ left`, `right ›`, `both`, `none` — the shared segmented control, the chosen one
    /// raised.
    pub(crate) fn choices(&mut self, pen: Pen<'_, '_>, (mid, y): (Rect, f32), change: usize) {
        let Pen { layer, text, icons, ds } = pen;
        let pick = self.picks.get(change).copied().unwrap_or_default();
        let mut options = [
            (format!("‹ {}", t("compare.left")), Pick::Left),
            (format!("{} ›", t("compare.right")), Pick::Right),
            (t("compare.both"), Pick::Both),
            (t("compare.none"), Pick::None),
        ];
        // A narrow column keeps the arrows alone for the sides: the control never covers
        // most of the line it stands on.
        let full = ds::segmented_width(text, ds, &options.each_ref().map(|(l, _)| l.as_str()));
        if full > mid.size.width * CHOICES_SHARE {
            options[0].0 = "‹".to_owned();
            options[1].0 = "›".to_owned();
        }
        let labels = options.each_ref().map(|(l, _)| l.as_str());
        // None chosen (a conflict waiting): past the last, so none raised.
        let selected = options.iter().position(|(_, v)| *v == pick).unwrap_or(options.len());
        let hovered = options.iter().position(|(_, v)| self.hover == Some(Hit::Pick(change, *v)));
        let spec = SegmentedSpec {
            right: (mid.max_x() - ds.px(space::SM)).round(),
            mid: y + self.row_h / 2.0,
            labels: &labels,
            selected,
            hovered,
        };
        // As high as a row lets it, within the small sizes.
        let height = (self.row_h / ds.scale.max(0.01) - CHOICES_INSET)
            .clamp(button_size::SMALL, button_size::COMPACT);
        // Over the result's code: an opaque ground, the line under it never showing through.
        let look = ds::SegmentedLook {
            height,
            ground: Some(ds.palette.editor_background),
            ..ds::SegmentedLook::default()
        };
        let (hits, list) = (&mut self.hits, self.list);
        ds::segmented_styled(&mut Pen { layer, text, icons, ds }, (spec, look), |i, seg| {
            if let (Some((_, value)), Some(hit)) = (options.get(i), seg.intersect(&list)) {
                hits.push((hit, Hit::Pick(change, *value)));
            }
        });
    }

    /// The columns: left | (result |) right, with a gutter between them (a splitter).
    pub(crate) fn columns(&mut self, ds: &Ctx<'_>) -> Columns {
        let gutter = ds.px(GUTTER);
        let columns = if self.merge { 3 } else { 2 };
        let columns_w = (self.list.size.width - gutter * (columns - 1) as f32).max(0.0);
        self.gutter = gutter;
        self.columns_w = columns_w;
        let ends = self.ends();
        let left_w = (ends[0] * columns_w).floor();
        let left =
            Rect::new((self.list.min_x(), self.list.min_y()), (left_w, self.list.size.height));
        let (mid, right) = if self.merge {
            let mid = Rect::new(
                (left.max_x() + gutter, self.list.min_y()),
                (((ends[1] - ends[0]) * columns_w).floor(), self.list.size.height),
            );
            (
                Some(mid),
                Rect::new(
                    (mid.max_x() + gutter, self.list.min_y()),
                    (self.list.max_x() - mid.max_x() - gutter, self.list.size.height),
                ),
            )
        } else {
            (
                None,
                Rect::new(
                    (left.max_x() + gutter, self.list.min_y()),
                    (self.list.max_x() - left.max_x() - gutter, self.list.size.height),
                ),
            )
        };
        Columns { left, mid, right, gutter }
    }

    /// A column's visible rows (`which`: 0 left, 1 result, 2 right): each cell tinted by its
    /// difference, the current one marked by a border.
    pub(crate) fn paint_column(
        &mut self,
        pen: Pen<'_, '_>,
        (grid, rows): (&Grid, &[Row]),
        (which, col, pass): (usize, Rect, Pass),
    ) {
        let Pen { layer, text, icons, ds } = pen;
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        let wrap = if self.wraps() { self.wrap_columns[which] } else { 0 };
        let extension = self.extension().to_owned();
        // What's kept of the long lines holds for these rows, this wrap, this palette.
        let key = (self.rows_generation, self.wrap_columns, extension.clone(), p.clone());
        self.lines.follow(key);
        for (ri, row) in rows.iter().enumerate().skip(grid.first).take(grid.visible) {
            let y = (self.list.min_y() + self.row_top(ri) - self.scroll).round();
            let height = self.row_height(ri);
            let base = ds::optical_baseline(y, self.row_h, &grid.font);
            let changed = row.change.is_some();
            let is_current = row.change == Some(self.current);
            let left_text = row.left.map(|i| self.left[i].as_str());
            let right_text = row.right.map(|i| self.right[i].as_str());
            let inline = match (changed, left_text, right_text) {
                (true, Some(l), Some(r)) if l.len().max(r.len()) >= lines::LONG => {
                    Some(self.lines.inline(ri, || inline_change(l, r)))
                }
                (true, Some(l), Some(r)) => Some(inline_change(l, r)),
                _ => None,
            };
            // A conflict still to choose.
            let open =
                row.change.is_some_and(|c| self.resolving.as_ref().is_some_and(|r| r.open(c)));
            let state = RowState { left: left_text, right: right_text, current: is_current, open };
            let look =
                cell_look((row, which), (state, inline), (p, (grid.number_w, px(MIDDLE_GUTTER))));
            let CellLook { number, source, tint, inline, number_w } = look;
            // A long line: made ready once (its text, rows and colors), kept while it holds.
            let line = match which {
                0 => row.left,
                2 => row.right,
                _ => Some(ri),
            };
            let prepared = match (pass, source, line) {
                (Pass::Code, Some(raw), Some(line)) if raw.len() >= lines::LONG => {
                    let make = || lines::Prepared::new(raw, (wrap, &extension, p));
                    Some(self.lines.get((which, line), make))
                }
                _ => None,
            };
            paint_cell(
                Pen { layer, text, icons, ds },
                CellSpec {
                    pass,
                    hscroll: self.across[which].offset.round(),
                    extension: &extension,
                    col,
                    y,
                    row_h: self.row_h,
                    height,
                    wrap,
                    number,
                    source,
                    tint,
                    inline,
                    number_w,
                    font: &grid.font,
                    number_font: &grid.number_font,
                    base,
                    prepared,
                },
            );
            // Border of the current difference.
            if pass == Pass::Back && is_current && changed {
                layer.quad(Quad::filled(
                    Rect::new((col.min_x(), y), (px(CURRENT_MARK_W), height)),
                    p.accent,
                ));
            }
        }
    }

    /// The separators between the columns (under the buttons that sit on them); the second
    /// only while composing.
    pub(crate) fn paint_splitters(
        &mut self,
        scene: &mut render_api::Scene,
        columns: &Columns,
        (p, scale): (&Palette, f32),
    ) {
        let gutters = [columns.mid.unwrap_or(columns.right), columns.right];
        let style = SplitterStyle::from_palette(p);
        for (i, splitter) in self.splitters.iter_mut().enumerate() {
            let shown = i == 0 || self.merge;
            let area = if shown {
                Rect::new(
                    (gutters[i].min_x() - columns.gutter, self.list.min_y()),
                    (columns.gutter, self.list.size.height),
                )
            } else {
                Rect::default()
            };
            splitter.set_style(style.clone());
            splitter.set_bounds(area, scale);
            if shown {
                splitter.paint(scene);
            }
        }
    }

    /// The choices of the current difference and of the one under the mouse, in the result
    /// column `mid` (those scrolled out of sight skipped).
    pub(crate) fn paint_compose(&mut self, pen: Pen<'_, '_>, mid: Rect) {
        let Pen { layer, text, icons, ds } = pen;
        let hovered = match self.hover {
            Some(Hit::Select(c) | Hit::Pick(c, _)) => Some(c),
            _ => None,
        };
        let mut shown: Vec<usize> = vec![self.current];
        shown.extend(hovered.filter(|&c| c != self.current));
        for change in shown {
            let Some(&row) = self.change_rows.get(change) else { continue };
            let y = (self.list.min_y() + self.row_top(row) - self.scroll).round();
            if y + self.row_h < self.list.min_y() || y > self.list.max_y() {
                continue;
            }
            self.choices(Pen { layer, text, icons, ds }, (mid, y), change);
        }
    }

    /// Right strip: where the differences are across the whole file, and the part in view.
    pub(crate) fn paint_overview(&mut self, overview: &mut Layer, ds: &Ctx<'_>) {
        let p = ds.palette;
        let px = |v: f32| ds.px(v);
        overview.quad(Quad::filled(self.overview, p.text.with_alpha(OVERVIEW_FILL)));
        // Along the rows' height (wrapped rows taller), as the thumb is.
        let total = self.rows_height().max(self.row_h).max(1.0);
        for (i, &row) in self.change_rows.iter().enumerate() {
            let len = self.rows[row..].iter().take_while(|r| r.change == Some(i)).count().max(1);
            let (top, bottom) = (self.row_top(row), self.row_top(row + len));
            let y = self.overview.min_y() + top / total * self.overview.size.height;
            let h = ((bottom - top) / total * self.overview.size.height).max(px(OVERVIEW_LEAST));
            let color =
                if i == self.current { p.accent } else { p.accent.with_alpha(OVERVIEW_OTHER) };
            overview.quad(
                Quad::filled(
                    Rect::new(
                        (self.overview.min_x() + px(OVERVIEW_INSET), y),
                        (self.overview.size.width - px(OVERVIEW_INSET * 2.0), h),
                    ),
                    color,
                )
                .rounded(px(OVERVIEW_RADIUS)),
            );
        }
        overview.quad(Quad::filled(self.overview_thumb(), p.text.with_alpha(OVERVIEW_THUMB)));
        self.hits.push((self.overview, Hit::Overview));
    }
}

/// A cell: line number, background (difference), colored text and the changed part.
/// `range` of line `raw` where it is once the line's tabs are four spaces (each tab before a
/// place: three bytes more); `None`: not a range of the line.
pub(crate) fn tab_shifted(
    raw: &str,
    range: std::ops::Range<usize>,
) -> Option<std::ops::Range<usize>> {
    if range.end > raw.len()
        || !raw.is_char_boundary(range.start)
        || !raw.is_char_boundary(range.end)
    {
        return None;
    }
    let shown = |at: usize| at + 3 * raw.as_bytes()[..at].iter().filter(|b| **b == b'\t').count();
    Some(shown(range.start)..shown(range.end))
}

pub(crate) fn paint_cell(mut pen: Pen<'_, '_>, spec: CellSpec<'_>) {
    if spec.pass == Pass::Back {
        paint_back(&mut pen, &spec);
        return;
    }
    let Pen { layer, text, ds, .. } = pen;
    let CellSpec {
        hscroll,
        extension,
        col,
        y,
        row_h,
        wrap,
        source,
        inline,
        number_w,
        font,
        base,
        prepared,
        ..
    } = spec;
    let p: &Palette = ds.palette;
    let Some(raw) = source else { return };
    // Scrolled across (its layer clips it after the line numbers).
    let x0 = col.min_x() + number_w - hscroll;
    // Where the change is once the tabs are four spaces (a kept line without tabs: where it
    // was, nothing counted).
    let shift = |range: std::ops::Range<usize>| match prepared {
        Some(line) if line.text.len() == raw.len() => Some(range),
        _ => tab_shifted(raw, range),
    };
    let inline = inline.and_then(|(range, color)| Some((shift(range)?, color)));
    // Its text (tabs as four spaces), its rows (one, or the parts it wraps into at `wrap`
    // columns) and its colors: a long line's made once and kept, a short one's made here.
    let made;
    let (source, parts, runs) = match prepared {
        Some(line) => (line.text.as_str(), line.parts.as_slice(), Some(line.runs.as_slice())),
        None => {
            made = make_line(raw, (wrap, extension, p));
            (made.0.as_str(), made.1.as_slice(), made.2.as_deref())
        }
    };
    let max_x = col.max_x() - ds.px(TEXT_END_ROOM);
    let advance = text.metrics(font).advance;
    for (k, part) in parts.iter().enumerate() {
        let top = y + k as f32 * row_h;
        // A long line's rows above or below the column (scrolled away): not drawn.
        if top + row_h < col.min_y() {
            continue;
        }
        if top > col.max_y() {
            break;
        }
        let baseline = base + k as f32 * row_h;
        let row =
            TextRow { source, parts, runs, inline: inline.as_ref(), prepared, extension, font };
        let at = RowAt { x_start: x0, top, row_h, max_x, advance, font };
        row.paint((layer, text, ds), (k, part), (at, (baseline, hscroll)));
    }
}

/// A line's text drawn row by row: its text (tabs as four spaces), its rows, its colors'
/// runs (wrapped), its change, the line made ready once (a long one).
struct TextRow<'a> {
    source: &'a str,
    parts: &'a [std::ops::Range<usize>],
    runs: Option<&'a [(std::ops::Range<usize>, Rgba)]>,
    inline: Option<&'a (std::ops::Range<usize>, Rgba)>,
    prepared: Option<&'a crate::views::lines::Prepared>,
    extension: &'a str,
    font: &'a Font,
}

impl TextRow<'_> {
    /// Row `k` (`part` of the text) at `at` (its `x_start`: the line's own, before it's
    /// scrolled `hscroll`) on `baseline`: a kept line not wrapped is drawn from the last noted
    /// column before what's in view (its columns' widths are the font's advance), not from
    /// its start; its change slightly more intense; the wrap's mark after it when the line
    /// goes on below.
    fn paint(
        &self,
        (layer, text, ds): (&mut render_api::Layer, &mut text_layout::TextSystem, &Ctx<'_>),
        (k, part): (usize, &std::ops::Range<usize>),
        (at, (baseline, hscroll)): (RowAt<'_>, (f32, f32)),
    ) {
        let TextRow { source, parts, runs, inline, prepared, extension, font } = *self;
        let RowAt { x_start: x0, top, row_h, max_x, advance, .. } = at;
        // A kept line not wrapped is drawn from the last noted column before what's in view
        // (scrolled across), not from its start: its columns' widths are the font's advance.
        let (part, x_start) = match prepared {
            Some(line) if parts.len() == 1 => {
                let (at, column) = line.start_for((hscroll / advance.max(1.0)) as usize);
                (at.max(part.start)..part.end, x0 + column as f32 * advance)
            }
            _ => (part.clone(), x0),
        };
        // The changed part of the line (its share of this row), slightly more intense.
        if let Some((range, color)) = inline {
            let at = RowAt { x_start, top, row_h, max_x, advance, font };
            paint_change(
                (layer, text, ds),
                (range, *color, prepared.is_some()),
                ((source, &part), at),
            );
        }
        let line = ui_components::CodeLine {
            source,
            extension,
            font,
            x: x_start,
            baseline,
            palette: ds.palette,
            max_x,
        };
        let Some(runs) = runs else {
            ui_components::draw_code(layer, text, line);
            return;
        };
        ui_components::draw_runs_part((layer, text), line, (runs, part.clone()));
        // The line goes on below: the wrap's mark after this row's text.
        if k + 1 < parts.len() {
            let width = text.shape_line(&source[part], font).width;
            paint_wrap_mark((layer, text, ds), (x_start + width, baseline), font);
        }
    }
}

/// A line made here: its text, its rows' ranges, its colors' runs (wrapped only).
type MadeLine = (String, Vec<std::ops::Range<usize>>, Option<Vec<(std::ops::Range<usize>, Rgba)>>);

/// A short line made here: its text (tabs as four spaces), its rows (one, or the parts it
/// wraps into at `wrap` columns), and — wrapped — its colors worked out once for all its rows.
fn make_line(raw: &str, (wrap, extension, p): (usize, &str, &Palette)) -> MadeLine {
    let source = raw.replace('\t', "    ");
    let mut parts = Vec::new();
    if wrap > 0 {
        ui_components::text_options::wrap_rows(&source, (wrap, 4), &mut parts);
    } else {
        parts.push(0..source.len());
    }
    let runs =
        (parts.len() > 1).then(|| ui_components::code_tokens::run_ranges(&source, extension, p));
    (source, parts, runs)
}

/// The wrap's mark at `x` on a row's `baseline`: the line goes on below.
fn paint_wrap_mark(
    (layer, text, ds): (&mut render_api::Layer, &mut text_layout::TextSystem, &Ctx<'_>),
    (x, baseline): (f32, f32),
    font: &Font,
) {
    let mark = text.shape_line(WRAP_END, font);
    let faint = ds.palette.text_muted.with_alpha(WRAP_MARK_INK);
    draw_text(layer, (&mark, (x + ds.px(space::XS), baseline), faint));
}

/// Where a row of a cell's code is drawn: from `x_start`, at `top`, `row_h` tall, up to
/// `max_x`, its characters `advance` wide in `font`.
struct RowAt<'a> {
    x_start: f32,
    top: f32,
    row_h: f32,
    max_x: f32,
    advance: f32,
    font: &'a Font,
}

/// The changed part of a line (`range`) as far as row `part` holds it, slightly more intense
/// in `color`: a kept line's widths by its columns, counted only as far as the column shows
/// (`kept`: never its whole text shaped or counted), another's shaped.
fn paint_change(
    (layer, text, ds): (&mut render_api::Layer, &mut text_layout::TextSystem, &Ctx<'_>),
    (range, color, kept): (&std::ops::Range<usize>, Rgba, bool),
    ((source, part), at): ((&str, &std::ops::Range<usize>), RowAt<'_>),
) {
    let RowAt { x_start, top, row_h, max_x, advance, font } = at;
    let (from, to) = (range.start.max(part.start), range.end.min(part.end));
    if to > from
        && to <= source.len()
        && source.is_char_boundary(from)
        && source.is_char_boundary(to)
    {
        let (before, width) = match kept {
            // A kept line's widths by its columns, counted only as far as the column
            // shows (never its whole text shaped or counted).
            true => {
                let room = ((max_x - x_start) / advance.max(1.0)).ceil() as usize + 1;
                let before = columns_upto(&source[part.start..from], room);
                let width = columns_upto(&source[from..to], room.saturating_sub(before));
                (before as f32 * advance, width as f32 * advance)
            }
            false => (
                text.shape_line(&source[part.start..from], font).width,
                text.shape_line(&source[from..to], font).width,
            ),
        };
        layer.quad(
            Quad::filled(
                Rect::new(
                    (x_start + before, top + ds.px(CHANGE_INSET)),
                    (width, row_h - ds.px(space::XS)),
                ),
                color.with_alpha(CHANGE_FILL),
            )
            .rounded(ds.px(CHANGE_RADIUS)),
        );
    }
}

/// A cell's back: its difference's tint, its line's number, a missing row's (alignment)
/// subtle hatching.
fn paint_back(pen: &mut Pen<'_, '_>, spec: &CellSpec<'_>) {
    let ds = pen.ds;
    let p: &Palette = ds.palette;
    let CellSpec {
        col, y, row_h, height, number, source, tint, number_w, number_font, base, ..
    } = *spec;
    let cell = Rect::new((col.min_x(), y), (col.size.width, height));
    if let Some(tint) = tint {
        pen.layer.quad(Quad::filled(cell, tint));
    }
    if let Some(n) = number {
        let shaped = pen.text.shape_line(&(n + 1).to_string(), number_font);
        draw_text(
            pen.layer,
            (
                &shaped,
                (col.min_x() + number_w - ds.px(space::SM) - shaped.width, base),
                p.gutter_text,
            ),
        );
    }
    // Missing row (alignment): subtle hatching.
    if source.is_none() && tint.is_some() {
        let step = ds.px(BACK_STEP);
        let mut x = col.min_x() + number_w;
        while x < col.max_x() {
            pen.layer.quad(Quad::filled(
                Rect::new((x, y + row_h / 2.0), (ds.px(BACK_DASH), ds.line())),
                p.text.with_alpha(BACK_INK),
            ));
            x += step;
        }
    }
}

/// The columns `text` takes (a wide character two), counted up to `most`.
fn columns_upto(text: &str, most: usize) -> usize {
    let mut columns = 0;
    for c in text.chars() {
        if columns >= most {
            break;
        }
        columns += ui_components::text_options::char_columns(c);
    }
    columns
}

/// The mark at a wrapped row's end (its line goes on below).
const WRAP_END: &str = "↩";

/// What a cell shows: its line's number and text, its tint, its changed part and its color,
/// its numbers' width.
struct CellLook<'r> {
    number: Option<usize>,
    source: Option<&'r str>,
    tint: Option<Rgba>,
    inline: Option<(std::ops::Range<usize>, Rgba)>,
    number_w: f32,
}

/// What a cell of column `which` shows on `row`: its line's number and text, its
/// difference's tint (the left's removals red, the right's additions green; a conflict
/// still to choose in the danger color), its changed part (`inline`), its numbers' width
/// (`numbers`; the result's: `result`).
fn cell_look<'r>(
    (row, which): (&'r Row, usize),
    (state, inline): (RowState<'r>, Option<Changed>),
    (p, (numbers, result)): (&Palette, (f32, f32)),
) -> CellLook<'r> {
    let green = p.terminal_ansi[2];
    let red = p.danger;
    let neutral = p.text.with_alpha(NEUTRAL_FILL);
    let changed = row.change.is_some();
    let RowState { left: left_text, right: right_text, current: is_current, open } = state;
    match which {
        0 => {
            let tint = changed.then(|| match (row.left, row.right) {
                (Some(_), Some(_)) => p.accent.with_alpha(CHANGED_FILL),
                (Some(_), None) => red.with_alpha(REMOVED_FILL),
                _ => neutral,
            });
            CellLook {
                number: row.left,
                source: left_text,
                tint,
                inline: inline.map(|i| (i.0, red)),
                number_w: numbers,
            }
        }
        2 => {
            let tint = changed.then(|| match (row.left, row.right) {
                (Some(_), Some(_)) => p.accent.with_alpha(CHANGED_FILL),
                (None, Some(_)) => green.with_alpha(ADDED_FILL),
                _ => neutral,
            });
            CellLook {
                number: row.right,
                source: right_text,
                tint,
                inline: inline.map(|i| (i.1, green)),
                number_w: numbers,
            }
        }
        _ => {
            // A conflict still to choose: in the danger color.
            let color = if open { red } else { p.accent };
            let tint = changed.then(|| color.with_alpha(if is_current { 0.14 } else { 0.08 }));
            CellLook {
                number: None,
                source: row.result.as_deref(),
                tint,
                inline: None,
                number_w: result,
            }
        }
    }
}

/// A changed line's parts: the left's, the right's.
type Changed = (std::ops::Range<usize>, std::ops::Range<usize>);

/// A row's state for its cells: its two sides' texts, whether its difference is the current
/// one, whether it's a conflict still to choose.
#[derive(Clone, Copy)]
struct RowState<'r> {
    left: Option<&'r str>,
    right: Option<&'r str>,
    current: bool,
    open: bool,
}
