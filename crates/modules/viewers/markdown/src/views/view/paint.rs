//! Drawing the view: what it shows, laid out from its state.

use super::*;

impl DiagramView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.wake.clone_from(&ctx.waker);
        self.tiles.set_waker(ctx.waker.clone());
        self.tiles.poll();
        self.take_export();
        let palette = ctx.palette;
        if self.look.as_ref().is_none_or(|l| *l != Look::of(palette)) {
            self.look = Some(Look::of(palette));
        }
        let b = ctx.bounds;
        self.viewport.bounds = b;
        self.viewport.scale = ctx.scale;
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, palette.editor_background));
        let Some(scene) = self.scene().cloned() else { return };
        if self.viewport.fit_pending {
            let bounds = self.bounds();
            self.viewport.fit(bounds, None, (MIN_ZOOM, 1.5));
        }
        ui_components::diagram::dot_grid(
            (layer, palette),
            (b, self.viewport.to_screen(Point::new(0.0, 0.0)), self.viewport.k()),
        );
        let k = self.viewport.k();
        // The shapes in tiles made for this zoom (rounded to an eighth), only those in view;
        // the last complete ones stretched under them meanwhile.
        let kb = ((k * 8.0).round() / 8.0).max(0.125);
        let origin = self.viewport.to_screen(Point::new(0.0, 0.0));
        let base = jobs::key(&(Arc::as_ptr(&scene) as usize,));
        let view = self.viewport.area();
        if let Some(prev) = self.shown_k.filter(|p| (*p - kb).abs() > f32::EPSILON) {
            let at = crate::tiles::Placement {
                origin,
                stretch: k / prev,
                view,
                margin: 0.0,
                fetch: false,
            };
            crate::tiles::draw(
                layer,
                (&mut self.tiles, jobs::key(&(base, prev.to_bits()))),
                (&scene, prev, at),
            );
        }
        let at =
            crate::tiles::Placement { origin, stretch: k / kb, view, margin: 256.0, fetch: true };
        if crate::tiles::draw(
            layer,
            (&mut self.tiles, jobs::key(&(base, kb.to_bits()))),
            (&scene, kb, at),
        ) {
            self.shown_k = Some(kb);
        }
        crate::budget::frame_done(crate::budget::GPU_BUDGET);
        let look = self.look.clone().unwrap_or_else(|| Look::of(palette));
        for item in text_items((&scene, &look), (origin, k), ctx.text) {
            if let Item::Text { x, baseline, text, font, color } = item {
                if baseline + font.size < b.min_y() || baseline - font.size > b.max_y() {
                    continue;
                }
                let shaped = ctx.text.shape_line(&text, &font);
                draw_text(layer, (&shaped, (x, baseline), color));
            }
        }
    }
}
