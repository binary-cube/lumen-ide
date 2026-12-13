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
/// In a short area: the room kept above and under the bar at least, and the shortest a
/// button gets (its icon still whole); with less, no bar (logical pixels).
const TOP_LEAST: f32 = 2.0;
const BUTTON_LEAST: f32 = 16.0;
/// A picture's size in a button (logical pixels): an application's icon has finer parts than
/// our drawings, seen a little larger.
const PICTURE: f32 = 17.0;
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

/// How far under an area's top its bar stands and how tall its buttons are, in an area
/// `height` tall (physical pixels, at `scale`): nearer the top, then shorter, where there
/// isn't room. `None`: no room for one.
fn fitted(height: f32, scale: f32) -> Option<(f32, f32)> {
    let px = |x: f32| (x * scale).round();
    let (pad, least) = (px(PAD), px(TOP_LEAST));
    let button = px(BUTTON_H).min((height - 2.0 * (pad + least)).floor());
    if button < px(BUTTON_LEAST) {
        return None;
    }
    let spare = height - button - 2.0 * pad;
    Some(((spare / 2.0).floor().clamp(least, px(TOP)), button))
}

/// The bar over `area`'s top-right with `buttons` in it, left to right: where each was drawn
/// (what a click or a hover is matched against). It never reaches under the area: in a
/// short one it moves up and gets shorter; none is drawn (no places given) without room.
pub fn paint(
    (area, scale): (Rect, f32),
    buttons: &[CornerButton],
    painter: Painter<'_>,
) -> Vec<Rect> {
    let Painter { text, scene, palette, icons } = painter;
    let px = |x: f32| (x * scale).round();
    let Some((top, bh)) = fitted(area.size.height, scale) else { return Vec::new() };
    let pad = px(PAD);
    let ctx = Ctx::new(palette, scale);
    let specs: Vec<ButtonSpec<'_>> = buttons
        .iter()
        .map(|button| {
            let spec = ButtonSpec::new(ButtonKind::Ghost)
                .icon(button.icon)
                .rest_tone(Tone::Neutral)
                .on(button.on)
                .menu(button.menu);
            match icons.id(button.icon).is_some_and(icons::Icons::is_colored) {
                // Never taller than its button (a short area's).
                true => spec.icon_size(PICTURE.min(bh / scale - 2.0)),
                false => spec,
            }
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
    let bar =
        Rect::new((area.max_x() - width - px(RIGHT), area.min_y() + top), (width, bh + 2.0 * pad));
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
