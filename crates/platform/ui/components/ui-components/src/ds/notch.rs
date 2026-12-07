//! A notch: the small triangle on a floating card's top or bottom edge pointing at what the
//! card is about (a tooltip's element, a hint's anchor).
//!
//! Drawn as rows one physical pixel tall, each one pixel wider on both sides than the one
//! before and set on whole pixels, so its sides are crisp steps at every scale; each row's
//! two ends are in the card's border color (as thick as the card's border), and the card's
//! border under its base is covered with the card's fill, so the notch and the card read as
//! one shape, its outline unbroken where they meet.

use render_api::{Layer, Quad};

use super::Ctx;
use kernel::Rect;

/// A notch on `card`'s top edge (`top`) or its bottom one, its tip over `x` (physical), as
/// tall as `height` (logical, whole physical rows: cut down; its base twice as wide). Its colors are the popups' (the
/// card's fill and border), faded with the card.
pub fn notch((layer, ctx): (&mut Layer, &Ctx<'_>), card: Rect, (top, x, height): (bool, f32, f32)) {
    let rows = ctx.px(height).floor().max(1.0);
    let fill = ctx.fade(ctx.palette.popup_background);
    let edge = ctx.fade(ctx.palette.popup_border);
    let border = ctx.line();
    let tip = x.round();
    let mut row = 0.0;
    while row < rows {
        // Row 0 at the tip.
        let half = row + 1.0;
        let y = if top { card.min_y() - rows + row } else { card.max_y() + rows - row - 1.0 };
        layer.quad(Quad::filled(
            Rect::new((tip - half - border, y), (2.0 * (half + border), 1.0)),
            edge,
        ));
        layer.quad(Quad::filled(Rect::new((tip - half, y), (2.0 * half, 1.0)), fill));
        row += 1.0;
    }
    // The card's border under the base, covered: one surface.
    let y = if top { card.min_y() } else { card.max_y() - border };
    layer.quad(Quad::filled(Rect::new((tip - rows, y), (2.0 * rows, border)), fill));
}

#[cfg(test)]
#[path = "../../tests/unit/ds/notch.rs"]
mod tests;
