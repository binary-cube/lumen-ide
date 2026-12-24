//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::type_scale;

impl Canvas {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.builder.set_waker(ctx.waker.clone());
        self.bounds = ctx.bounds;
        self.scale = ctx.scale;
        if self.fit_pending && self.layout.is_some() {
            self.fit();
        }
        self.hits.clear();
        let palette = ctx.palette;
        let ds = Ctx::new(palette, ctx.scale);
        let b = ctx.bounds;
        let layer = ctx.scene.push_layer(Some(b));
        // Background: slightly darker than the editor, with a dot grid.
        layer.quad(Quad::filled(b, palette.window_background));
        let k = self.zoom * self.scale;
        let origin =
            Point::new(self.bounds.min_x() - self.pan.x * k, self.bounds.min_y() - self.pan.y * k);
        ui_components::diagram::dot_grid((layer, palette), (b, origin, self.scale));
        let Some(graph) = self.graph.clone() else {
            let font = ds.ui_font(type_scale::BODY);
            let shaped = ctx.text.shape_line(&t("canvas.loading"), &font);
            let mid = self.center();
            draw_text(
                layer,
                (
                    &shaped,
                    ((mid.x - shaped.width / 2.0).round(), mid.y.round()),
                    palette.text_muted,
                ),
            );
            return;
        };
        let Some(layout) = self.layout.take() else { return };
        self.paint_graph((&graph, &layout), &ds, (ctx.text, ctx.scene, ctx.icons));
        self.layout = Some(layout);
        self.paint_toolbar(&ds, (ctx.text, ctx.icons), ctx.scene.push_layer(Some(b)));
        self.paint_search(&graph, &ds, (ctx.text, ctx.scene, ctx.icons));
    }
}
