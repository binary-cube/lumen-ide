use super::*;
use crate::scene::Quad;
use kernel::{Rect, Rgba};

/// Two quads in a layer pushed after the mark, one in a layer before it.
fn marked() -> (Scene, SceneMark) {
    let mut scene = Scene::default();
    scene.push_layer(None).quad(Quad::filled(Rect::new((0.0, 0.0), (10.0, 10.0)), Rgba::WHITE));
    let mark = scene.mark();
    let layer = scene.push_layer(None);
    layer.quad(Quad::filled(Rect::new((0.0, 0.0), (10.0, 10.0)), Rgba::WHITE));
    layer.quad(Quad::filled(Rect::new((0.0, 40.0), (10.0, 10.0)), Rgba::WHITE));
    (scene, mark)
}

/// What came before the mark keeps its colors; what came after is faded whole, or only in
/// its band.
#[test]
fn what_is_drawn_after_a_mark_fades_whole_or_in_a_band() {
    let (mut scene, mark) = marked();
    scene.fade_since(mark, 0.5);
    let alphas = |s: &Scene| -> Vec<f32> {
        s.layers().iter().flat_map(|l| l.quads.iter().map(|q| q.color.a)).collect()
    };
    assert_eq!(alphas(&scene), [1.0, 0.5, 0.5]);
    let (mut scene, mark) = marked();
    scene.fade_band(mark, (30.0, 60.0), 0.25);
    assert_eq!(alphas(&scene), [1.0, 1.0, 0.25]);
}
