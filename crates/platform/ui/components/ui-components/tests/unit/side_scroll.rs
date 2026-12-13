//! A row scrolled sideways: at its end first, kept there while it grows, the wheel over it
//! moving it (never past an end), its clicks found only in its room.

use super::*;

fn room() -> Rect {
    Rect::new((100.0, 10.0), (300.0, 24.0))
}

#[test]
fn a_long_row_starts_at_its_end_and_keeps_to_it() {
    let mut row = SideScroll::default();
    // It fits: drawn from its room's start, nothing to scroll.
    assert_eq!(row.lay(room(), 200.0), 100.0);
    assert!(!row.overflows());
    assert_eq!(row.wheel(Point::new(150.0, 20.0), (0.0, 40.0)), None, "nothing hidden");
    // Longer than its room: its end shown.
    assert_eq!(row.lay(room(), 500.0), -100.0);
    // Longer still: still at its end.
    assert_eq!(row.lay(room(), 700.0), -300.0);
}

#[test]
fn the_wheel_over_it_moves_it_between_its_ends() {
    let mut row = SideScroll::default();
    row.lay(room(), 700.0);
    let over = Point::new(150.0, 20.0);
    assert_eq!(row.wheel(Point::new(50.0, 20.0), (0.0, -40.0)), None, "not over it");
    // A vertical wheel moves it sideways; it stays where it was put.
    assert_eq!(row.wheel(over, (0.0, -100.0)), Some(true));
    assert_eq!(row.offset(), 300.0);
    assert_eq!(row.lay(room(), 800.0), -200.0, "left where it was, not at the new end");
    // Never past its start; the larger of the two moves it.
    assert_eq!(row.wheel(over, (-1000.0, 5.0)), Some(true));
    assert_eq!(row.offset(), 0.0);
    assert_eq!(row.wheel(over, (-10.0, 0.0)), Some(false), "at its start already");
    // Back at its end: kept there again; a new row goes to its end too.
    assert_eq!(row.wheel(over, (1000.0, 0.0)), Some(true));
    assert_eq!(row.lay(room(), 900.0), -500.0);
    row.wheel(over, (-50.0, 0.0));
    row.to_end();
    assert_eq!(row.lay(room(), 900.0), -500.0);
}

#[test]
fn a_click_finds_only_what_is_inside_its_room() {
    let mut row = SideScroll::default();
    row.lay(room(), 700.0);
    assert_eq!(row.shown(Rect::new((20.0, 10.0), (50.0, 24.0))), None, "scrolled away");
    let cut = row.shown(Rect::new((80.0, 10.0), (50.0, 24.0))).unwrap();
    assert_eq!((cut.min_x(), cut.size.width), (100.0, 30.0));
}

#[test]
fn its_curtains_are_over_the_row_whole_at_the_edge_with_no_chip() {
    let mut row = SideScroll::default();
    row.lay(room(), 700.0);
    row.wheel(Point::new(150.0, 20.0), (-200.0, 0.0));
    let mut scene = render_api::Scene::default();
    // The row's text, in its own layer first.
    scene.push_layer(Some(room()));
    let (palette, icons) = (crate::Palette::dark(), icons::Icons::builtin());
    let ctx = crate::ds::Ctx::new(&palette, 1.0);
    let background = palette.editor_background;
    row.hints(&mut scene, (&icons, &ctx), background);
    let layers = scene.layers();
    assert_eq!(layers.len(), 2, "a layer of their own, after the row's");
    let curtains = &layers[1];
    assert_eq!(curtains.clip, Some(room()));
    assert!(curtains.quads.iter().all(|q| q.corner_radius == 0.0), "no chip");
    // Both edges hide something: each whole at its edge, clear at its inner end.
    for edge in [room().min_x(), room().max_x()] {
        let at = curtains
            .quads
            .iter()
            .find(|q| q.bounds.min_x() <= edge && q.bounds.max_x() >= edge)
            .expect("a curtain at the edge");
        assert!(at.color.a > 0.99, "whole at the edge: {}", at.color.a);
    }
    assert!(curtains.quads.iter().any(|q| q.color.a < 0.05), "eased out to clear");
    // Two chevrons, nothing else drawn as an icon.
    assert_eq!(curtains.images.len() + curtains.glyphs.len(), 2);
}
