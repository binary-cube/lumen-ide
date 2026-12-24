//! The hints that a list scrolls (faded edges, arrows).

use super::*;

/// Which way an area scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Vertical,
    Horizontal,
}

/// The share of a curtain's depth that's whole (where its chevron sits) before it eases out.
const CURTAIN: f32 = 0.4;

/// What [`scroll_hints`] draws, and where.
#[derive(Debug, Clone, Copy)]
pub struct ScrollHintsSpec {
    pub area: Rect,
    pub axis: Axis,
    pub before: bool,
    pub after: bool,
    pub background: Rgba,
    /// The chevron in a translucent round chip (a list's edge); `false`: the chevron alone,
    /// over a fade that's whole at the edge (a curtain the row slides under: a short row).
    pub chip: bool,
}

/// There's more to see in a scrolled area: a soft, glass-like fade into `background` at
/// each edge that hides content (above / left: `before`, below / right: `after`) — eased,
/// so nothing looks cut — with a chevron pointing there, in a small translucent chip or
/// alone (`chip`). Painted over the content, inside `area`'s border (a card's edge stays
/// visible): in a layer drawn after the content's text, or the text shows over it.
pub fn scroll_hints(
    (layer, icons, ctx): (&mut Layer, &icons::Icons, &Ctx<'_>),
    spec: ScrollHintsSpec,
) {
    let ScrollHintsSpec { area, axis, before, after, background, chip: in_chip } = spec;
    const STEPS: usize = 24;
    let inset = (2.0 * ctx.line()).ceil();
    let area = match axis {
        Axis::Vertical => Rect::new(
            (area.min_x() + inset, area.min_y()),
            ((area.size.width - 2.0 * inset).max(0.0), area.size.height),
        ),
        Axis::Horizontal => Rect::new(
            (area.min_x(), area.min_y() + inset),
            (area.size.width, (area.size.height - 2.0 * inset).max(0.0)),
        ),
    };
    let depth = ctx.px(44.0).min(match axis {
        Axis::Vertical => area.size.height / 3.0,
        Axis::Horizontal => area.size.width / 3.0,
    });
    let chip = ctx.px(22.0);
    let step = depth / STEPS as f32;
    for (show, at_start) in [(before, true), (after, false)] {
        if !show {
            continue;
        }
        // The fade: whole-pixel strips, opaque at the edge easing out to clear.
        for i in 0..STEPS {
            let t = (i as f32 + 0.5) / STEPS as f32;
            let alpha = fade_alpha(t, in_chip);
            let from = (i as f32 * step).round();
            let to = ((i + 1) as f32 * step).round();
            if to <= from {
                continue;
            }
            let strip = edge_strip((axis, at_start), area, (from, to));
            layer.quad(Quad::filled(strip, ctx.fade(background.with_alpha(alpha))));
        }
        // The chevron, in a translucent round chip near the edge's middle (or alone, nearer).
        let s = ctx.px(12.0);
        let gap = if in_chip { ctx.px(6.0) + chip / 2.0 } else { ctx.px(4.0) + s / 2.0 };
        let (cx, cy, icon) = chevron_at((axis, at_start), area, gap);
        if in_chip {
            let r = Rect::new(((cx - chip / 2.0).round(), (cy - chip / 2.0).round()), (chip, chip));
            layer.quad(
                Quad::filled(r, ctx.fade(background.with_alpha(0.72)))
                    .rounded(chip / 2.0)
                    .bordered(ctx.line(), ctx.fade(ctx.palette.popup_border.with_alpha(0.7))),
            );
        }
        if let Some(id) = icons.id(icon) {
            let ir = Rect::new(((cx - s / 2.0).round(), (cy - s / 2.0).round()), (s, s));
            ui_kit::draw_icon((layer, icons), (id, ir, ctx.fade(ctx.palette.text_muted)));
        }
    }
}

/// A fade's strip `t` of the way from the edge (0 at it, 1 at its end): eased out from almost
/// opaque under a chip; without one, a curtain, whole where the chevron sits, then eased out.
fn fade_alpha(t: f32, in_chip: bool) -> f32 {
    if in_chip {
        (1.0 - t) * (1.0 - t) * 0.95
    } else {
        let u = ((t - CURTAIN) / (1.0 - CURTAIN)).max(0.0);
        (1.0 - u) * (1.0 - u)
    }
}

/// The strip `from..to` pixels in from `area`'s edge on `axis` (its start, or its end).
fn edge_strip((axis, at_start): (Axis, bool), area: Rect, (from, to): (f32, f32)) -> Rect {
    match (axis, at_start) {
        (Axis::Vertical, true) => {
            Rect::new((area.min_x(), area.min_y() + from), (area.size.width, to - from))
        }
        (Axis::Vertical, false) => {
            Rect::new((area.min_x(), area.max_y() - to), (area.size.width, to - from))
        }
        (Axis::Horizontal, true) => {
            Rect::new((area.min_x() + from, area.min_y()), (to - from, area.size.height))
        }
        (Axis::Horizontal, false) => {
            Rect::new((area.max_x() - to, area.min_y()), (to - from, area.size.height))
        }
    }
}

/// Where an edge's chevron sits (`gap` in from it, in the middle along it), and which one.
fn chevron_at((axis, at_start): (Axis, bool), area: Rect, gap: f32) -> (f32, f32, &'static str) {
    let (mid_x, mid_y) =
        (area.min_x() + area.size.width / 2.0, area.min_y() + area.size.height / 2.0);
    match (axis, at_start) {
        (Axis::Vertical, true) => (mid_x, area.min_y() + gap, "chevron-up"),
        (Axis::Vertical, false) => (mid_x, area.max_y() - gap, "chevron-down"),
        (Axis::Horizontal, true) => (area.min_x() + gap, mid_y, "chevron-left"),
        (Axis::Horizontal, false) => (area.max_x() - gap, mid_y, "chevron-right"),
    }
}
