use super::*;
use kernel::{Rect, Rgba};
use render_api::Quad;

/// The median, the slowest tenth's first and the slowest, whatever the order given.
#[test]
fn times_spread_from_the_median_to_the_slowest() {
    let mut times: Vec<Duration> = (1..=10).rev().map(Duration::from_millis).collect();
    let (median, slow, max) = spread(&mut times);
    assert_eq!(
        (median, slow, max),
        (Duration::from_millis(6), Duration::from_millis(10), Duration::from_millis(10))
    );
    assert_eq!(spread(&mut []), (Duration::ZERO, Duration::ZERO, Duration::ZERO));
}

/// What a scene holds, counted over its layers.
#[test]
fn a_scenes_primitives_are_counted_over_its_layers() {
    let mut scene = Scene::default();
    scene.reset(Rgba::BLACK);
    let quad = Quad::filled(Rect::new((0.0, 0.0), (10.0, 10.0)), Rgba::WHITE);
    scene.push_layer(None).quad(quad);
    let top = scene.push_layer(None);
    top.quad(quad);
    top.quad(quad);
    assert_eq!(Held::of(&scene), Held { layers: 2, quads: 3, glyphs: 0, images: 0 });
}

/// The drag moves right a few pixels each frame, then a line down, from where it started.
#[test]
fn the_drag_moves_right_then_down_a_line() {
    let start = Point::new(100.0, 50.0);
    assert_eq!(drag_point(start, 0, 2.0), start);
    assert_eq!(drag_point(start, 2, 2.0), Point::new(112.0, 50.0));
    assert_eq!(drag_point(start, 40, 2.0), Point::new(100.0, 86.0));
}

/// The action is named by the variable; nothing, or a name it doesn't know, keeps it still.
#[test]
fn the_action_comes_from_its_name() {
    assert_eq!(Action::named(Some("scroll")), Action::Scroll);
    assert_eq!(Action::named(Some("type")), Action::Type);
    assert_eq!(Action::named(Some("drag")), Action::Drag);
    assert_eq!(Action::named(Some("dance")), Action::Still);
    assert_eq!(Action::named(None), Action::Still);
}
