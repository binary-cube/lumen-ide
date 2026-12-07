//! What a part drew faded after it was drawn: everything in the layers it pushed (a panel
//! appearing), or only what lies in a band of them (a list's row appearing after the one
//! above it). A part marks the scene before it draws ([`Scene::mark`]), then fades from the
//! mark; the colors' alpha is multiplied, nothing else moves.

use crate::scene::{Layer, Scene};

/// Where a scene was when a part began to draw: the layers it pushes come after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneMark(usize);

impl Scene {
    /// The scene as it is now, to fade what's drawn after it.
    pub fn mark(&self) -> SceneMark {
        SceneMark(self.layers().len())
    }

    /// Everything drawn since `mark` at `opacity` (0–1) of its colors' alpha.
    pub fn fade_since(&mut self, mark: SceneMark, opacity: f32) {
        self.fade_where(mark, opacity, |_| true);
    }

    /// What's drawn since `mark` whose middle lies between `top` and `bottom` (physical
    /// pixels) at `opacity` (0–1) of its alpha.
    pub fn fade_band(&mut self, mark: SceneMark, (top, bottom): (f32, f32), opacity: f32) {
        self.fade_where(mark, opacity, |y| y >= top && y < bottom);
    }

    fn fade_where(&mut self, mark: SceneMark, opacity: f32, within: impl Fn(f32) -> bool) {
        let opacity = opacity.clamp(0.0, 1.0);
        if opacity >= 1.0 {
            return;
        }
        for layer in self.layers_since(mark.0) {
            fade_layer(layer, opacity, &within);
        }
    }
}

/// A layer's quads (fill and border), glyphs, images and blurs in `within` faded.
fn fade_layer(layer: &mut Layer, opacity: f32, within: &impl Fn(f32) -> bool) {
    let middle = |r: &kernel::Rect| r.min_y() + r.size.height / 2.0;
    for q in layer.quads.iter_mut().filter(|q| within(middle(&q.bounds))) {
        q.color = q.color.with_alpha(q.color.a * opacity);
        q.border_color = q.border_color.with_alpha(q.border_color.a * opacity);
    }
    for g in layer.glyphs.iter_mut().filter(|g| within(g.origin.y)) {
        g.color = g.color.with_alpha(g.color.a * opacity);
    }
    for i in layer.images.iter_mut().filter(|i| within(middle(&i.bounds))) {
        i.opacity *= opacity;
    }
    for b in layer.blurs.iter_mut().filter(|b| within(middle(&b.rect))) {
        b.opacity *= opacity;
    }
}

#[cfg(test)]
#[path = "../tests/unit/fade.rs"]
mod tests;
