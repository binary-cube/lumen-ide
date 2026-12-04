//! A small floating bar of icon buttons in an area's top-right corner, over what the area
//! shows: a preview's Editor / Split / Preview switch, the buttons a module puts over a file's
//! text (a page's Preview). One look for every such bar: the popover's surface, rounded,
//! bordered, its buttons the shared ghost buttons (`ds::button`), one lit when it's on.

use kernel::Rect;
use render_api::Quad;

use crate::Painter;
use crate::ds::{self, ButtonKind, ButtonSpec, Ctx, Pen, Tone};

/// The bar's distance from the area's right edge (logical pixels).
const RIGHT: f32 = 22.0;
/// The bar's distance from the area's top (logical pixels).
const TOP: f32 = 10.0;
/// A button's height (logical pixels).
const BUTTON_H: f32 = 24.0;
/// The room around the buttons inside the bar (logical pixels).
const PAD: f32 = 3.0;
/// The bar's corners (logical pixels).
const RADIUS: f32 = 8.0;
/// The bar's surface's opacity: what's under it shows a little.
const SURFACE_ALPHA: f32 = 0.94;

/// A button of the bar: its icon, whether it's on (a mode chosen), whether it opens a menu
/// (its ▾ after the icon).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CornerButton {
    pub icon: &'static str,
    pub on: bool,
    pub menu: bool,
}

/// A button a view puts in its corner's bar after its tab's own (`InTab::corner`): its id
/// (what a click is told by: a command of the view's, or its menu's, `InTab::corner_menu`),
/// its look, its tooltip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CornerItem {
    pub id: &'static str,
    pub button: CornerButton,
    pub tooltip: String,
}

/// The bar over `area`'s top-right with `buttons` in it, left to right: where each was drawn
/// (what a click or a hover is matched against).
pub fn paint(
    (area, scale): (Rect, f32),
    buttons: &[CornerButton],
    painter: Painter<'_>,
) -> Vec<Rect> {
    let Painter { text, scene, palette, icons } = painter;
    let px = |x: f32| (x * scale).round();
    let (bh, pad) = (px(BUTTON_H), px(PAD));
    let ctx = Ctx::new(palette, scale);
    let specs: Vec<ButtonSpec<'_>> = buttons
        .iter()
        .map(|button| {
            ButtonSpec::new(ButtonKind::Ghost)
                .icon(button.icon)
                .rest_tone(Tone::Neutral)
                .on(button.on)
                .menu(button.menu)
        })
        .collect();
    // An icon alone is a large square; one with its ▾ is as wide as the button says.
    let widths: Vec<f32> = specs
        .iter()
        .zip(buttons)
        .map(|(spec, button)| {
            let square = px(ds::button_size::LARGE);
            if button.menu { ds::button_width((text, &ctx), spec, bh).max(square) } else { square }
        })
        .collect();
    let width = widths.iter().sum::<f32>() + 2.0 * pad;
    let bar = Rect::new(
        (area.max_x() - width - px(RIGHT), area.min_y() + px(TOP)),
        (width, bh + 2.0 * pad),
    );
    let layer = scene.push_layer(None);
    layer.quad(
        Quad::filled(bar, palette.popup_background.with_alpha(SURFACE_ALPHA))
            .rounded(px(RADIUS))
            .bordered(scale.round().max(1.0), palette.popup_border),
    );
    let mut x = bar.min_x() + pad;
    specs
        .into_iter()
        .zip(widths)
        .map(|(spec, w)| {
            let r = Rect::new((x, bar.min_y() + pad), (w, bh));
            x += w;
            ds::button(&mut Pen { layer, text, icons, ds: &ctx }, r, spec);
            r
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/unit/corner_bar.rs"]
mod tests;
