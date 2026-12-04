use super::*;
use text_layout::TextSystem;

/// The bar is in the area's top-right, its buttons side by side, as many as asked.
#[test]
fn the_bar_holds_its_buttons_in_the_corner() {
    let mut text = TextSystem::new();
    let mut scene = render_api::Scene::default();
    let palette = crate::Palette::dark();
    let icons = icons::Icons::default();
    let area = Rect::new((0.0, 0.0), (800.0, 600.0));
    let buttons = [
        CornerButton { icon: "eye", ..Default::default() },
        CornerButton { icon: "globe", on: true, menu: true },
    ];
    let painter = Painter { text: &mut text, scene: &mut scene, palette: &palette, icons: &icons };
    let rects = paint((area, 1.0), &buttons, painter);
    assert_eq!(rects.len(), 2);
    assert!(rects[0].max_x() <= rects[1].min_x() + 0.5, "side by side");
    assert!(rects[1].size.width > rects[0].size.width, "one with a menu: wider, its ▾ in it");
    assert!(
        rects[1].max_x() < area.max_x() && rects[1].max_x() > area.max_x() - 60.0,
        "at the right"
    );
    assert!(rects[0].min_y() < 40.0, "at the top");
}
