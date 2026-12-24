//! A row's parts drawn: its decorations on its right, each in its column (their widths found
//! once a frame), and its label (cut short to fit — a file's name in its middle —, what a
//! filter matched in the accent, its flag, the icon after it) with its detail.

use crate::ds::type_scale;
use kernel::Rect;
use text_layout::{Font, TextSystem};
use ui_kit::draw_text;

use super::super::matched::{MOST_MARKED, char_starts, matched};
use super::super::{Decoration, LabelCut, ListSource, Row, Shape};
use super::{
    COUNT_DIGITS, DECORATIONS, DETAIL_COLUMN_ROOM, DETAIL_MIN, FLAG_DOT, FLAG_GAP, GAP, SMALL_FONT,
};
use crate::ds::{self, Pen, ScenePen};
use std::ops::Range;

/// Each decoration column as wide as its widest among the rows of `passes`: they line up.
pub(super) fn columns<S: ListSource + ?Sized>(
    pen: &mut ScenePen<'_, '_>,
    (source, shape): (&S, &dyn Shape),
    passes: [&Range<usize>; 2],
) -> [f32; DECORATIONS] {
    let mut columns = [0.0_f32; DECORATIONS];
    for n in passes.into_iter().flat_map(Clone::clone) {
        let row = source.row(shape.source(n));
        for (k, d) in row.decorations.iter().enumerate() {
            columns[k] = columns[k].max(width((pen.text, pen.ds), d));
        }
    }
    columns
}

/// `n` written in `digits` (nothing allocated).
pub(crate) fn count_text(n: usize, digits: &mut [u8; COUNT_DIGITS]) -> &str {
    let mut at = COUNT_DIGITS;
    let mut left = n;
    loop {
        at -= 1;
        digits[at] = b'0' + (left % 10) as u8;
        left /= 10;
        if left == 0 {
            break;
        }
    }
    std::str::from_utf8(&digits[at..]).unwrap_or_default()
}

/// A decoration's text (a count's digits written in `digits`).
fn decoration_text<'a>(d: &Decoration<'a>, digits: &'a mut [u8; COUNT_DIGITS]) -> &'a str {
    match d {
        Decoration::Count(n) => count_text(*n, digits),
        Decoration::Text(t)
        | Decoration::Tinted { text: t, .. }
        | Decoration::Badge { text: t, .. }
        | Decoration::Colored { text: t, .. }
        | Decoration::Button { text: t, .. } => t,
        Decoration::Empty | Decoration::Sign(_) | Decoration::Icon { .. } | Decoration::Busy => "",
        Decoration::Ghost { .. } | Decoration::Dot(_) | Decoration::Bar { .. } => "",
    }
}

/// A decoration's width (physical pixels).
fn width((text, ctx): (&mut TextSystem, &ds::Ctx<'_>), d: &Decoration<'_>) -> f32 {
    match d {
        Decoration::Badge { text: t, tone } => ds::Badge::new(t).tone(*tone).width(text, ctx),
        Decoration::Colored { text: t, color } => ds::Badge::new(t).color(*color).width(text, ctx),
        Decoration::Empty => 0.0,
        Decoration::Sign(_) => ctx.px(ds::CHANGE_BADGE),
        Decoration::Icon { .. } => ctx.px(DECORATION_ICON),
        Decoration::Busy => ctx.px(DECORATION_SPINNER),
        Decoration::Ghost { .. } => ctx.px(ds::button_size::SMALL),
        Decoration::Dot(_) => ctx.px(DECORATION_DOT),
        Decoration::Bar { width, .. } => ctx.px(width.max(0.0)),
        Decoration::Button { text: label, tone, .. } => {
            let spec = row_button(label, *tone, false);
            ds::button_width((text, ctx), &spec, ctx.px(ds::button_size::MEDIUM))
        }
        Decoration::Count(_) | Decoration::Text(_) | Decoration::Tinted { .. } => {
            let mut digits = [0; COUNT_DIGITS];
            text.shape_line(decoration_text(d, &mut digits), &ctx.ui_font(SMALL_FONT)).width
        }
    }
}

/// A decoration drawn ending at `right`, centered on `mid`; where it went (nothing for an
/// empty one).
pub(super) fn decorate(
    pen: &mut Pen<'_, '_>,
    d: &Decoration<'_>,
    (right, mid): (f32, f32),
) -> Rect {
    let ctx = pen.ds;
    if *d == Decoration::Empty {
        return Rect::default();
    }
    if let Decoration::Badge { text, tone } = d {
        return ds::Badge::new(text).tone(*tone).paint_right(pen, right, mid);
    }
    if let Decoration::Colored { text, color } = d {
        return ds::Badge::new(text).color(*color).paint_right(pen, right, mid);
    }
    if let Decoration::Button { text, tone, hovered } = d {
        let h = ctx.px(ds::button_size::MEDIUM);
        let spec = row_button(text, *tone, *hovered);
        let w = ds::button_width((pen.text, ctx), &spec, h);
        let at = Rect::new(((right - w).round(), (mid - h / 2.0).round()), (w.round(), h));
        ds::button(pen, at, spec);
        return at;
    }
    if let Decoration::Icon { id, color } = d {
        let side = ctx.px(DECORATION_ICON);
        let at = Rect::new(((right - side).round(), (mid - side / 2.0).round()), (side, side));
        ui_kit::draw_icon((&mut *pen.layer, pen.icons), (*id, at, *color));
        return at;
    }
    if let Decoration::Ghost { icon, on, hovered, shown } = d {
        let side = ctx.px(ds::button_size::SMALL);
        let at = Rect::new(((right - side).round(), (mid - side / 2.0).round()), (side, side));
        if *shown {
            let mut spec = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
                .icon(icon)
                .rest_tone(ds::Tone::Neutral)
                .hovered(*hovered);
            if *on {
                spec = spec.tone(ds::Tone::Accent);
            }
            ds::button(pen, at, spec);
        }
        return at;
    }
    if let Decoration::Dot(color) = d {
        let side = ctx.px(DECORATION_DOT);
        let center = kernel::Point::new(right - side / 2.0, mid);
        ds::dot((&mut *pen.layer, ctx), (center, DECORATION_DOT), *color);
        return Rect::new((right - side, mid - side / 2.0), (side, side));
    }
    if let Decoration::Bar { share, color, width } = d {
        let (w, h) = (ctx.px(width.max(0.0)), ctx.px(BAR_HEIGHT));
        let at = Rect::new(((right - w).round(), (mid - h / 2.0).round()), (w, h));
        ds::ProgressBar::of(share.clamp(0.0, 1.0))
            .color(*color)
            .track(ds::ProgressTrack::Faint(BAR_TRACK))
            .min_fill(BAR_LEAST)
            .paint_bar(pen.layer, ctx, at);
        return at;
    }
    if *d == Decoration::Busy {
        let loader = ds::Loader { size: DECORATION_SPINNER, ..ds::Loader::default() };
        let side = ctx.px(DECORATION_SPINNER);
        return ds::loader(pen, (right - side, mid), &loader);
    }
    if let Decoration::Sign(sign) = d {
        let side = ctx.px(ds::CHANGE_BADGE);
        let at = Rect::new(((right - side).round(), (mid - side / 2.0).round()), (side, side));
        ds::sign_badge((&mut *pen.layer, pen.icons, ctx), at, *sign);
        return at;
    }
    let font = ctx.ui_font(SMALL_FONT);
    let mut digits = [0; COUNT_DIGITS];
    let shaped = pen.text.shape_line(decoration_text(d, &mut digits), &font);
    let half = ctx.px(DECORATION_BAND) / 2.0;
    let base = ds::optical_baseline(mid - 2.0 * half, 4.0 * half, &font);
    let at = ((right - shaped.width).round(), base);
    let color = match d {
        Decoration::Tinted { color, .. } => *color,
        _ => ctx.palette.text_muted,
    };
    draw_text(pen.layer, (&shaped, at, color));
    Rect::new((at.0, mid - half), (shaped.width, 2.0 * half))
}

/// A row's tags (`Row::tags`) drawn left to right from `from` (past its text), centered on
/// `mid`; those that would reach `till` (its decorations) aren't.
pub(super) fn tags(
    pen: &mut Pen<'_, '_>,
    tags: &super::super::Decorations<'_>,
    (((from, till), mid), drawn): TagsAt<'_>,
) {
    let mut x = from + pen.ds.px(TAG_GAP);
    for (k, d) in tags.iter().enumerate().filter(|(_, d)| **d != Decoration::Empty) {
        let w = width((pen.text, pen.ds), d);
        if x + w > till {
            return;
        }
        drawn(decorate(pen, d, (x + w, mid)), k);
        x += w + pen.ds.px(GAP);
    }
}

/// The room a row's tags take, from the end of its text (their gap before them, between
/// them).
fn tags_width(pen: &mut Pen<'_, '_>, tags: &super::super::Decorations<'_>) -> f32 {
    let shown = tags.iter().filter(|d| **d != Decoration::Empty);
    let (count, sum) =
        shown.fold((0, 0.0), |(n, sum), d| (n + 1, sum + width((pen.text, pen.ds), d)));
    if count == 0 {
        return 0.0;
    }
    pen.ds.px(TAG_GAP) + sum + (count - 1) as f32 * pen.ds.px(GAP)
}

/// Where a row's tags go — after its text's end, before the decorations' start, on the line
/// at its middle — and what's told of each one drawn (where, which).
pub(super) type TagsAt<'f> = (((f32, f32), f32), &'f mut dyn FnMut(Rect, usize));

/// An icon decoration's side (logical pixels): a service's state.
const DECORATION_ICON: f32 = 14.0;
/// A spinner decoration's diameter (logical pixels): a service starting, a little under an
/// icon's side so its ring reads as light as the icons beside it.
const DECORATION_SPINNER: f32 = 13.0;
/// A bar decoration: its height, its track's alpha of the text, the least it fills (logical
/// pixels: a tiny share still shows).
const BAR_HEIGHT: f32 = 6.0;
const BAR_TRACK: f32 = 0.07;
const BAR_LEAST: f32 = 2.0;
/// A dot decoration's diameter (logical pixels).
const DECORATION_DOT: f32 = 6.0;

/// The room between a row's text and its first tag (logical pixels).
const TAG_GAP: f32 = 14.0;

/// A row's action as a button: soft, in its tone, lit under the mouse.
fn row_button(text: &str, tone: ds::Tone, hovered: bool) -> ds::ButtonSpec<'_> {
    ds::ButtonSpec::new(ds::ButtonKind::Soft).label(text).tone(tone).hovered(hovered)
}

/// What a label's drawing left behind: whether it was cut short, where the icon after it is (`Row::after`; with a little room around it, the row's height).
pub(super) struct Labelled {
    pub(super) cut: bool,
    pub(super) after: Option<Rect>,
    /// Where its text ends (the label's, the detail's when it's drawn).
    pub(super) end: f32,
    /// The middle of the label's line (its tags centered on it).
    pub(super) mid: f32,
    /// Where its tags start when they come before its detail (`Row::tags_first`).
    pub(super) tags_from: Option<f32>,
}

/// Where a row's label line sits: the row's middle, or above it when a subtitle is under it.
struct Line {
    /// The label's baseline with a subtitle (`None`: centered in the row, by its font).
    baseline: Option<f32>,
    mid: f32,
}

impl Line {
    fn of((row, ctx): (&Row<'_>, &ds::Ctx<'_>), (top, row_h): (f32, f32)) -> Self {
        let middle = top + row_h / 2.0;
        match row.subtitle {
            Some(_) => {
                let baseline = middle - ctx.px(LABEL_LIFT);
                Self { baseline: Some(baseline), mid: baseline - ctx.px(LINE_RISE) }
            }
            None => Self { baseline: None, mid: middle },
        }
    }
}

/// With a subtitle: the label's baseline above the row's middle, the subtitle's below it, and
/// the label line's middle above its baseline (logical pixels: a project's name and its path
/// in a row of 50).
const LABEL_LIFT: f32 = 3.0;
const SUBTITLE_DROP: f32 = 15.0;
const LINE_RISE: f32 = 5.0;

/// A label's place and what it's drawn by: its row, from `x` at `top`, `row_h` high.
pub(super) type LabelAt<'a, 'b> = (&'a Row<'b>, (f32, f32, f32));

/// What a label is fitted to: its room, its detail's column, what a filter matched, whether
/// its row is chosen.
pub(super) type LabelFit<'a> = ((f32, Option<f32>), &'a str, bool);

/// A row's label from `x` (strong, muted or the current item's accent; quieter while not
/// chosen; what a filter matched in the accent), its flag and the icon after it, then its
/// detail, in `room`.
pub(super) fn label(
    pen: &mut Pen<'_, '_>,
    (row, (x, top, row_h)): LabelAt<'_, '_>,
    ((room, column), marked, chosen): LabelFit<'_>,
) -> Labelled {
    let ctx = pen.ds;
    let p = ctx.palette;
    let color = label_color(row, p, chosen);
    let font = label_font(ctx, row);
    let line = Line::of((row, ctx), (top, row_h));
    let at = (x, line.baseline.unwrap_or_else(|| ds::optical_baseline(top, row_h, &font)));
    let flag = row.flag.map_or(0.0, |_| ctx.px(FLAG_GAP + FLAG_DOT));
    let after = row.after.map_or(0.0, |_| ctx.px(AFTER_GAP + AFTER_ICON));
    // Its tags before its detail: the label leaves them their room.
    let tags = if row.tags_first { tags_width(pen, &row.tags) } else { 0.0 };
    let fits = (room - flag - after - tags).max(0.0);
    let (width, cut) =
        if row.cut != LabelCut::End && pen.text.shape_line(row.label, &font).width > fits {
            // Cut where its kind says (made only when it's cut).
            let fitted = match row.cut {
                LabelCut::Path => ds::ellipsize_path(pen.text, (row.label, &font), fits),
                LabelCut::Start => ds::ellipsize_start(pen.text, (row.label, &font), fits),
                _ => ds::ellipsize_file(pen.text, (row.label, &font), fits),
            };
            let plain = ds::Marks { at: &[], color, from: 0 };
            let (width, _) = ds::draw_ellipsized_marked(
                (pen.layer, pen.text),
                (&fitted, &font, (color, plain)),
                (at, fits),
            );
            (width, true)
        } else {
            draw_marked(pen, (row, &font, color, marked), (at, fits))
        };
    if row.struck {
        // Struck through, in its own color.
        let y = (top + row_h / 2.0).round();
        let line = ctx.px(1.0).max(1.0);
        pen.layer.quad(render_api::Quad::filled(Rect::new((x, y), (width, line)), color));
    }
    // Its flag, a dot after it.
    let width = match row.flag {
        Some(color) => {
            let center = kernel::Point::new(
                x + width + ctx.px(FLAG_GAP + FLAG_DOT / 2.0),
                top + row_h / 2.0,
            );
            ds::dot((&mut *pen.layer, ctx), (center, FLAG_DOT), color);
            width + flag
        }
        None => width,
    };
    // The icon after it.
    let after = after_icon(pen, row, (x + width, top, row_h));
    let width = width + if after.is_some() { ctx.px(AFTER_GAP + AFTER_ICON) } else { 0.0 };
    // Its tags before its detail: their room kept after the label.
    let tags_from = row.tags_first.then_some(x + width);
    let width = width + tags;
    if let Some(subtitle) = row.subtitle {
        let small =
            if row.subtitle_code { ctx.code_font(SMALL_FONT) } else { ctx.ui_font(SMALL_FONT) };
        let under = (x, top + row_h / 2.0 + ctx.px(SUBTITLE_DROP));
        ds::draw_ellipsized((pen.layer, pen.text), (subtitle, &small, p.text_muted), (under, room));
    }
    let labelled = Labelled { cut, after, end: x + width, mid: line.mid, tags_from };
    let Some(detail) = row.detail.filter(|_| !cut) else { return labelled };
    let gap = ctx.px(GAP);
    // In its siblings' column, moved left where that leaves it too little room (a sibling's
    // very long name); a label passing it has its detail right after it.
    let furthest = room - gap - ctx.px(DETAIL_COLUMN_ROOM);
    let from = column.map_or(width, |c| c.min(furthest).max(width));
    let left = room - from - gap;
    if left < ctx.px(DETAIL_MIN) {
        return labelled;
    }
    let small = ctx.ui_font(SMALL_FONT);
    let base = line.baseline.unwrap_or_else(|| ds::optical_baseline(top, row_h, &small));
    let at = (x + from + gap, base);
    let tint = row.detail_color.unwrap_or(p.text_muted);
    let (drawn, _) = ds::draw_ellipsized((pen.layer, pen.text), (detail, &small, tint), (at, left));
    Labelled { end: at.0 + drawn, ..labelled }
}

/// A label's color: its own, the current item's accent, muted, or the text's — quieter while
/// its row isn't chosen, when it says so.
fn label_color(row: &Row<'_>, p: &crate::Palette, chosen: bool) -> kernel::Rgba {
    let color = match (row.color, row.current, row.muted) {
        (Some(color), ..) => color,
        (None, true, _) => p.accent,
        (None, false, true) => p.text_muted,
        (None, false, false) => p.text,
    };
    match row.quiet {
        Some(alpha) if !chosen => color.with_alpha(color.a * alpha),
        _ => color,
    }
}

/// A label drawn whole with what a search found, else what a filter matched, in the accent.
/// Gives its width and whether it was cut.
fn draw_marked(
    pen: &mut Pen<'_, '_>,
    (row, font, color, marked): (&Row<'_>, &Font, kernel::Rgba, &str),
    (at, fits): ((f32, f32), f32),
) -> (f32, bool) {
    let mut starts = [0; MOST_MARKED];
    let count = match row.found {
        [] => matched(row.label, marked).map_or(0, |m| char_starts(row.label, m, &mut starts)),
        found => {
            let n = found.len().min(MOST_MARKED);
            starts[..n].copy_from_slice(&found[..n]);
            n
        }
    };
    let marks = ds::Marks { at: &starts[..count], color: pen.ds.palette.accent, from: 0 };
    ds::draw_ellipsized_marked((pen.layer, pen.text), (row.label, font, (color, marks)), (at, fits))
}

/// The icon after a label (from `x`, the label's end), and the room its tooltip answers in.
fn after_icon(
    pen: &mut Pen<'_, '_>,
    row: &Row<'_>,
    (x, top, row_h): (f32, f32, f32),
) -> Option<Rect> {
    let ctx = pen.ds;
    let (id, tint) = row.after?;
    let size = ctx.px(AFTER_ICON);
    let at = Rect::new(
        ((x + ctx.px(AFTER_GAP)).round(), (top + (row_h - size) / 2.0).round()),
        (size, size),
    );
    ui_kit::draw_icon((pen.layer, pen.icons), (id, at, tint));
    let room = ctx.px(AFTER_HOVER);
    Some(Rect::new((at.min_x() - room, top), (size + 2.0 * room, row_h)))
}

/// The icon after a label (`Row::after`): its size, the room before it, the room around it
/// its tooltip answers in (logical pixels).
const AFTER_ICON: f32 = 12.0;
const AFTER_GAP: f32 = 6.0;
const AFTER_HOVER: f32 = 3.0;
/// A text decoration's band: its height, said where it is (a tooltip's anchor); its text set
/// on a line twice as tall, the row's (logical pixels).
const DECORATION_BAND: f32 = 14.0;

/// A row's label's font: the UI's, or the code font (`Row::code`) a little smaller, as code
/// reads beside the UI's text; bold when it's strong.
pub(super) fn label_font(ctx: &ds::Ctx<'_>, row: &Row<'_>) -> Font {
    let font = if row.code { ctx.code_font(CODE_FONT) } else { ctx.ui_font(type_scale::BODY) };
    if row.strong { font.with_weight(Font::SEMIBOLD) } else { font }
}

/// The code font of a row's label (`Row::code`) and its kind's letter (`RowIcon::Glyph`),
/// below the code's (points).
pub(super) const CODE_FONT: f32 = -0.5;
