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

/// In a short area (a bottom window dragged up) the bar stays inside it: higher, then
/// shorter, then not drawn; with room, where it always is.
#[test]
fn the_bar_never_leaves_a_short_area() {
    let mut text = TextSystem::new();
    let palette = crate::Palette::dark();
    let icons = icons::Icons::default();
    let buttons = [CornerButton { icon: "eye", ..Default::default() }; 3];
    for scale in [1.0, 2.0] {
        let mut drawn = |height: f32| {
            let mut scene = render_api::Scene::default();
            let area = Rect::new((0.0, 50.0), (800.0, height * scale));
            let painter =
                Painter { text: &mut text, scene: &mut scene, palette: &palette, icons: &icons };
            let rects = paint((area, scale), &buttons, painter);
            let bar = scene.layers().first().and_then(|l| l.quads.first()).map(|q| q.bounds);
            (rects, bar, area)
        };
        for height in [26.0, 28.0, 30.0, 35.0, 42.0, 50.0, 400.0] {
            let (rects, bar, area) = drawn(height);
            let bar = bar.expect("drawn");
            assert_eq!(rects.len(), 3, "{height} at {scale}");
            assert!(bar.min_y() > area.min_y() && bar.max_y() < area.max_y(), "{height}: {bar:?}");
            assert!(rects.iter().all(|r| r.min_y() >= bar.min_y() && r.max_y() <= bar.max_y()));
        }
        let (_, bar, area) = drawn(400.0);
        let bar = bar.unwrap();
        assert_eq!((bar.min_y() - area.min_y(), bar.size.height), (10.0 * scale, 30.0 * scale));
        let (rects, bar, _) = drawn(20.0);
        assert!(rects.is_empty() && bar.is_none(), "no room: none");
    }
}
