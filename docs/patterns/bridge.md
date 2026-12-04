# Bridge

## Intent

Split an abstraction from its implementation so the two can vary independently: the code
that describes what to do talks to an interface, and several implementations do it in
their own way.

## The problem it solves

What the program draws (rectangles, text, images) is one dimension; how it gets on screen
(a GPU driver, a software rasterizer for tests) is another. Without a bridge, every view
would know every driver, and a new driver would touch every view.

## When not to use it

When there is one implementation and no second one is planned, the extra crate and trait
are dead weight. A bridge also fixes the interface between the two sides: changing it
touches every implementation.

## In Rust

The abstraction produces plain data (a scene, a list of commands) or calls a trait; the
implementations are separate crates implementing that trait. The choice is made once, at
the composition root, and passed as `Box<dyn Trait>`.

```rust
/// What to draw: plain data, known to every view.
pub enum Shape {
    Rect { x: f32, y: f32, w: f32, h: f32 },
    Text { x: f32, y: f32, text: String },
}

/// How it's drawn: each driver its own.
pub trait Painter {
    fn paint(&mut self, shapes: &[Shape]);
}

pub struct Gpu;
impl Painter for Gpu {
    fn paint(&mut self, shapes: &[Shape]) { let _ = shapes.len(); /* upload, draw */ }
}

pub struct Raster(pub Vec<u32>);
impl Painter for Raster {
    fn paint(&mut self, shapes: &[Shape]) { let _ = shapes.len(); /* fill pixels */ }
}

pub fn frame(shapes: &[Shape], painter: &mut dyn Painter) {
    painter.paint(shapes);
}
```

## In this project

- `crates/platform/ui/render/render-api` holds the abstraction: the `Scene` views fill
  (`src/scene.rs`) and the `Renderer` / `RendererFactory` traits (`src/renderer.rs`).
- `WgpuRenderer` (`crates/platform/ui/render/render-wgpu/src/renderer.rs`) and
  `SoftwareRenderer` (`crates/platform/ui/render/render-software/src/lib.rs`) implement
  `Renderer`; views never depend on either (`architecture.toml`: the `ui` layer may use
  `render-api`, not a driver).

## Related patterns

- [Adapter](adapter.md): fits an existing interface after the fact.
- [Abstract Factory](abstract-factory.md): can make the implementation side.
- [Strategy](strategy.md): the implementation side is a strategy chosen once.
