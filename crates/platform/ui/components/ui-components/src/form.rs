//! The parts of a settings form, for panels holding many settings (the theme studio, a
//! module's configuration): a setting's row (its label, a one-line description, its control
//! on the right, "↺" while it differs from its default), rows grouped in a card, a slider
//! on one line with its value said in words on its right ("Sparse", "Slow", "40 %"), a
//! foldable card (a list entry with its handle, icon, title, summary, switch and menu, its
//! options under it once opened, in foldable sections), a gallery of cards with a thumbnail,
//! and the navigation between a form's categories (a list down the side, tabs when narrow).
//!
//! Stateless, as the design system's components: each draws into a layer what it's given
//! and returns where its parts went (for the clicks); sizes in logical pixels scaled by the
//! context, colors from the palette.

mod fold;
use crate::ds::type_scale;
pub use fold::*;
mod gallery;
pub use gallery::*;
mod nav;
use crate::ds::Pen;
use kernel::{Rect, Rgba};
pub use nav::*;
use render_api::{Layer, Quad};
use text_layout::{Font, TextSystem};
use ui_kit::draw_text;

use crate::ds::{self, Ctx, Tone, ellipsize, optical_baseline, radius};
use crate::slider::{SliderArea, SliderSpec, SliderStyle, slider};

// ---------------------------------------------------------------------------------------
// A setting's row.

/// A row's inner padding, left and right (logical pixels).
pub const ROW_PAD: f32 = 14.0;
/// A row with only its label (logical pixels).
pub const ROW_H: f32 = 44.0;
/// A row with its label and its description.
pub const ROW_H_DETAIL: f32 = 58.0;
/// The room kept on the right for "↺" (whether shown or not, so controls line up).
pub const RESET_W: f32 = 30.0;
/// Narrower than this beside the control, the label goes above it (stacked).
pub const LABEL_MIN: f32 = 150.0;

/// What [`setting_row`] draws, and where.
#[derive(Debug, Clone, Copy)]
pub struct RowSpec<'a> {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub label: &'a str,
    /// One line under the label, muted ("How many lights the garland has").
    pub detail: Option<&'a str>,
    /// The control's width (physical pixels) and height (logical: its own).
    pub control_w: f32,
    pub control_h: f32,
    /// An icon before its label (a module's), a name of the app's set.
    pub icon: Option<&'a str>,
    /// It differs from its default: "↺" shown and a mark at its left edge.
    pub modified: bool,
    pub reset_hovered: bool,
    /// How much it's highlighted (0..1: a search result jumped to fades out).
    pub highlight: f32,
}

/// Where a row's parts went.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowArea {
    pub rect: Rect,
    /// Where its control goes (its width as asked, vertically its own height centered).
    pub control: Rect,
    /// "↺", when shown.
    pub reset: Option<Rect>,
    /// The label went above the control (not enough room beside it).
    pub stacked: bool,
}

/// Whether a row `width` wide with a control `control_w` wide puts its label above it.
pub fn stacks(ctx: &Ctx<'_>, width: f32, control_w: f32) -> bool {
    width - control_w - ctx.px(2.0 * ROW_PAD + RESET_W + 16.0) < ctx.px(LABEL_MIN)
}

/// How much a row's description adds, per line after its first (logical pixels).
pub const DETAIL_LINE: f32 = 17.0;

/// The room beside (or above) the control for a row's label and description.
/// The room an icon before the label takes (its size and the gap after it).
const ICON_ROOM: f32 = 18.0 + 10.0;

/// Where a row's text starts: after its padding, and its icon when it has one.
fn text_x(ctx: &Ctx<'_>, spec: &RowSpec<'_>) -> f32 {
    spec.x + ctx.px(ROW_PAD) + if spec.icon.is_some() { ctx.px(ICON_ROOM) } else { 0.0 }
}

fn label_room(ctx: &Ctx<'_>, spec: &RowSpec<'_>) -> f32 {
    let inner_x = text_x(ctx, spec);
    let reset_x = spec.x + spec.width - ctx.px(ROW_PAD) - ctx.px(RESET_W);
    let room = if stacks(ctx, spec.width, spec.control_w) {
        reset_x - inner_x - ctx.px(8.0)
    } else {
        reset_x - spec.control_w - ctx.px(16.0) - inner_x
    };
    room.max(0.0)
}

/// A row's description in lines: one, or two when it doesn't fit on one (cut short after).
fn detail_lines(text: &mut TextSystem, ctx: &Ctx<'_>, spec: &RowSpec<'_>) -> Vec<String> {
    match spec.detail {
        Some(detail) => {
            ds::wrap(text, (detail, &ctx.ui_font(type_scale::SMALL)), (label_room(ctx, spec), 2))
        }
        None => Vec::new(),
    }
}

/// How tall a row's text is (physical pixels): its label, its description's lines.
fn text_height(ctx: &Ctx<'_>, lines: usize) -> f32 {
    match lines {
        0 => ctx.px(ROW_H),
        n => ctx.px(ROW_H_DETAIL + DETAIL_LINE * (n - 1) as f32),
    }
}

/// How tall a row is (physical pixels).
pub fn row_height(text: &mut TextSystem, ctx: &Ctx<'_>, spec: &RowSpec<'_>) -> f32 {
    let lines = detail_lines(text, ctx, spec).len();
    height_of(ctx, spec, text_height(ctx, lines))
}

/// A row's height for its text's.
fn height_of(ctx: &Ctx<'_>, spec: &RowSpec<'_>, text_h: f32) -> f32 {
    if stacks(ctx, spec.width, spec.control_w) {
        text_h + ctx.px(spec.control_h + 10.0)
    } else {
        text_h.max(ctx.px(spec.control_h + 16.0))
    }
}

/// A setting's row: its label (and description, on two lines when long) on the left, room
/// for its control on the right (below the label when narrow), "↺" after it while modified.
/// Returns where they are.
pub fn setting_row(pen: &mut Pen<'_, '_>, spec: RowSpec<'_>) -> RowArea {
    let ctx = pen.ds;
    let p = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let details = detail_lines(pen.text, ctx, &spec);
    // The text block: centered beside the control, at the top when stacked.
    let text_h = text_height(ctx, details.len());
    let h = height_of(ctx, &spec, text_h);
    let rect = Rect::new((spec.x, spec.y), (spec.width, h));
    if spec.highlight > 0.0 {
        pen.layer.quad(
            Quad::filled(rect, ctx.fade(p.accent.with_alpha(0.12 * spec.highlight.min(1.0))))
                .rounded(px(radius::SM)),
        );
    }
    let stacked = stacks(ctx, spec.width, spec.control_w);
    let inner_x = spec.x + px(ROW_PAD);
    let reset_x = rect.max_x() - px(ROW_PAD) - px(RESET_W);
    let (label_top, label_h) = if details.is_empty() {
        (spec.y + (if stacked { text_h } else { h } - px(20.0)) / 2.0, px(20.0))
    } else if stacked {
        (spec.y + px(10.0), px(20.0))
    } else {
        // Beside a taller control, the text block stays centered.
        (spec.y + px(10.0) + ((h - text_h) / 2.0).max(0.0), px(20.0))
    };
    paint_row_text(pen, &spec, (&details, label_top, label_h));
    let control_h = px(spec.control_h);
    let control = if stacked {
        Rect::new((inner_x, (spec.y + text_h).round()), (spec.control_w, control_h))
    } else {
        Rect::new(
            (
                (reset_x - px(8.0) - spec.control_w).round(),
                (spec.y + (h - control_h) / 2.0).round(),
            ),
            (spec.control_w, control_h),
        )
    };
    let reset = spec.modified.then(|| {
        let side = px(ds::button_size::COMPACT);
        // Over a control spread across the row, at the end of its label's line.
        let mid =
            if stacked { label_top + label_h / 2.0 } else { control.min_y() + control_h / 2.0 };
        let r = Rect::new(
            ((reset_x + (px(RESET_W) - side) / 2.0).round(), (mid - side / 2.0).round()),
            (side, side),
        );
        reset_button(pen, r, spec.reset_hovered);
        r
    });
    if spec.modified {
        // The mark of a changed setting: a short accent bar at the row's left edge.
        let bar_h = px(16.0);
        let mid = if stacked { label_top + label_h / 2.0 } else { spec.y + h / 2.0 };
        pen.layer.quad(
            Quad::filled(
                Rect::new((spec.x + px(4.0), (mid - bar_h / 2.0).round()), (px(3.0), bar_h)),
                ctx.fade(p.accent),
            )
            .rounded(px(1.5)),
        );
    }
    RowArea { rect, control, reset, stacked }
}

/// A setting's text: its icon, centered on its label's line, the label after it, then the
/// description's lines.
fn paint_row_text(
    pen: &mut Pen<'_, '_>,
    spec: &RowSpec<'_>,
    (details, label_top, label_h): (&[String], f32, f32),
) {
    let (icons, ctx) = (pen.icons, pen.ds);
    let p = ctx.palette;
    let px = |v: f32| ctx.px(v);
    let inner_x = spec.x + px(ROW_PAD);
    let label_room = label_room(ctx, spec);
    let label_font = ctx.ui_font(type_scale::FIELD);
    let detail_font = ctx.ui_font(type_scale::SMALL);
    let text_left = text_x(ctx, spec);
    if let Some(id) = spec.icon.and_then(|name| icons.id(name)) {
        let side = px(18.0);
        let at = Rect::new((inner_x, (label_top + (label_h - side) / 2.0).round()), (side, side));
        ui_kit::draw_icon((pen.layer, icons), (id, at, ctx.fade(p.text_muted)));
    }
    let label = ellipsize(pen.text, (spec.label, &label_font), label_room);
    let shaped = pen.text.shape_line(&label, &label_font);
    draw_text(
        pen.layer,
        (
            &shaped,
            (text_left, optical_baseline(label_top.round(), label_h, &label_font)),
            ctx.fade(p.text),
        ),
    );
    for (i, line) in details.iter().enumerate() {
        let shaped = pen.text.shape_line(line, &detail_font);
        let top = label_top + label_h + px(1.0) + px(DETAIL_LINE) * i as f32;
        draw_text(
            pen.layer,
            (
                &shaped,
                (text_left, optical_baseline(top.round(), px(18.0), &detail_font)),
                ctx.fade(p.text_muted),
            ),
        );
    }
}

/// "↺": puts a setting back as it was (its default, the theme it started from).
pub fn reset_button(pen: &mut Pen<'_, '_>, r: Rect, hovered: bool) {
    let spec = ds::ButtonSpec::new(ds::ButtonKind::Ghost)
        .icon("rotate-ccw")
        .rest_tone(Tone::Neutral)
        .hovered(hovered);
    ds::button(pen, r, spec);
}

/// A group of rows: the card behind them (inserted under them once their height is known).
pub fn group_quad(ctx: &Ctx<'_>, rect: Rect) -> Quad {
    let p = ctx.palette;
    Quad::filled(rect, ctx.fade(p.text.with_alpha(ds::BAND_TINT)))
        .rounded(ctx.px(radius::LG))
        .bordered(ctx.line(), ctx.fade(p.border.with_alpha(0.8)))
}

/// The line between two rows of a group, inset from its edges.
pub fn row_divider((layer, ctx): (&mut Layer, &Ctx<'_>), (x0, x1): (f32, f32), y: f32) {
    let inset = ctx.px(ROW_PAD);
    layer.quad(Quad::filled(
        Rect::new((x0 + inset, y.round()), ((x1 - x0 - 2.0 * inset).max(0.0), ctx.line())),
        ctx.fade(ctx.palette.border.with_alpha(0.55)),
    ));
}

// ---------------------------------------------------------------------------------------
// A slider on one line, its value said on its right.

/// The room on a [`value_slider`]'s right for its value (logical pixels).
pub const VALUE_W: f32 = 84.0;
/// A value slider's height (logical pixels): its thumb's.
pub const VALUE_SLIDER_H: f32 = 22.0;

/// What [`value_slider`] draws, and where.
#[derive(Debug, Clone, Copy)]
pub struct ValueSliderSpec<'a> {
    pub x: f32,
    /// Its vertical middle.
    pub mid: f32,
    pub width: f32,
    /// How many stops it has, and the one it's at.
    pub stops: usize,
    pub current: usize,
    /// What the current value means ("Dense", "Slow", "40 %").
    pub value: &'a str,
    pub hovered: bool,
}

/// A slider on one line over `stops` values, its value said after it: the track, a tick
/// per stop (when there are few), the thumb, then the value in words. Returns its area
/// (its stops, for clicks and drags; the value's room takes them too).
pub fn value_slider(pen: &mut Pen<'_, '_>, spec: ValueSliderSpec<'_>) -> SliderArea {
    let ctx = pen.ds;
    let p = ctx.palette;
    let value_w = ctx.px(VALUE_W);
    let track_w = (spec.width - value_w - ctx.px(10.0)).max(ctx.px(60.0));
    let mut style = SliderStyle::from_palette(p);
    style.labels = false;
    style.ticks = spec.stops <= 8;
    style.thumb_size = 14.0;
    style.max_width = f32::MAX;
    let labels = [""; 32];
    let count = spec.stops.clamp(1, labels.len());
    let thumb = ctx.px(style.thumb_size);
    let top = spec.mid - thumb / 2.0 - ctx.px(2.0);
    let mut area = slider(
        pen,
        SliderSpec {
            x: spec.x,
            top,
            width: track_w,
            labels: &labels[..count],
            current: spec.current.min(count - 1),
            hovered: spec.hovered,
            style: &style,
        },
    );
    let font = ctx.ui_font(type_scale::SECONDARY);
    let value = ellipsize(pen.text, (spec.value, &font), value_w);
    let shaped = pen.text.shape_line(&value, &font);
    let vx = (spec.x + spec.width - shaped.width).round();
    draw_text(
        pen.layer,
        (
            &shaped,
            (vx, optical_baseline((spec.mid - ctx.px(10.0)).round(), ctx.px(20.0), &font)),
            ctx.fade(p.text),
        ),
    );
    area.rect = Rect::new(
        (spec.x, (spec.mid - ctx.px(VALUE_SLIDER_H) / 2.0).round()),
        (track_w, ctx.px(VALUE_SLIDER_H)),
    );
    area
}

/// The stop after a key: one step (`delta` ±1) or a big one (Shift: a quarter of the
/// stops, at least 2), stopping at the ends.
pub fn stepped((current, stops): (usize, usize), (delta, big): (i32, bool)) -> usize {
    if stops == 0 {
        return 0;
    }
    let step = if big { (stops / 4).max(2) as i64 } else { 1 };
    let next = current as i64 + i64::from(delta.signum()) * step;
    next.clamp(0, stops as i64 - 1) as usize
}

// ---------------------------------------------------------------------------------------
// A foldable card (an entry of a list, its options under it once opened).

#[cfg(test)]
#[path = "../tests/unit/form.rs"]
mod tests;
