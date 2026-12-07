use super::*;
use crate::ds::{Pen, TooltipSpec, tooltip};
use crate::palette::Palette;
use render_api::{PhysicalSize, Renderer as _, Scene};
use text_layout::TextSystem;

/// A tooltip under its element, drawn by the software renderer at `scale`: its pixels, its
/// pill and the x of its arrow's tip (physical).
fn drawn(scale: f32, below: bool) -> (render_software::SoftwareRenderer, Rect, f32) {
    let palette = Palette::dark();
    let (w, h) = ((90.0 * scale) as u32, (60.0 * scale) as u32);
    let mut scene = Scene::new(palette.editor_background);
    let mut text = TextSystem::new();
    let (icons, ctx) = (icons::Icons::builtin(), Ctx::new(&palette, scale));
    let anchor_y = if below { 4.0 } else { 44.0 };
    let spec = TooltipSpec {
        anchor: Rect::new((30.0 * scale, anchor_y * scale), (20.0 * scale, 12.0 * scale)),
        label: "qq",
        shortcut: None,
        bounds: Rect::new((0.0, 0.0), (w as f32, h as f32)),
        pointer: None,
    };
    let layer = scene.push_layer(None);
    let shape = tooltip(&mut Pen { layer, text: &mut text, icons: &icons, ds: &ctx }, &spec);
    let mut screen = render_software::SoftwareRenderer::new(PhysicalSize { width: w, height: h })
        .expect("a software renderer");
    screen.render(&scene, &mut text).expect("drawn");
    let arrow = shape.arrow.expect("room for the arrow");
    (screen, shape.pill, arrow.center().x)
}

/// A tooltip's arrow and its pill are one shape at every scale, pointing either way: each row
/// of the arrow is whole pixels (its sides in the border's color, its inside in the fill's,
/// nothing blended between), its widest row's sides sit right over the pill's border, and the
/// border under its base is the fill: the outline goes on unbroken from the pill to the tip.
#[test]
fn a_notch_and_its_card_are_one_outline() {
    let palette = Palette::dark();
    let (edge, fill) = (palette.popup_border.to_rgba8(), palette.popup_background.to_rgba8());
    for scale in [1.0, 1.5, 2.0] {
        for below in [true, false] {
            let (screen, pill, tip) = drawn(scale, below);
            let at = |x: f32, y: f32| screen.pixel(x as u32, y as u32).map(|p| p[..3].to_vec());
            let (edge, fill) = (Some(edge[..3].to_vec()), Some(fill[..3].to_vec()));
            let (rows, border) = ((6.0 * scale).floor(), scale.round());
            for row in 0..rows as u32 {
                let half = row as f32 + 1.0;
                let y = if below {
                    pill.min_y() - rows + row as f32
                } else {
                    pill.max_y() + rows - row as f32 - 1.0
                };
                let say = format!("scale {scale}, below {below}, row {row}");
                for x in 0..border as u32 {
                    let x = x as f32;
                    assert_eq!(at(tip - half - border + x, y), edge, "its left side: {say}");
                    assert_eq!(at(tip + half + x, y), edge, "its right side: {say}");
                }
                for x in [tip - half, tip, tip + half - 1.0] {
                    assert_eq!(at(x, y), fill, "its inside: {say}");
                }
            }
            // Under the base: the fill where the arrow opens, the pill's border beside it.
            let base = if below { pill.min_y() } else { pill.max_y() - border };
            for x in [tip - rows, tip, tip + rows - 1.0] {
                assert_eq!(at(x, base), fill, "the opening: scale {scale}, below {below}");
            }
            for x in [tip - rows - 1.0, tip + rows] {
                assert_eq!(at(x, base), edge, "the pill's border: scale {scale}, below {below}");
            }
        }
    }
}
