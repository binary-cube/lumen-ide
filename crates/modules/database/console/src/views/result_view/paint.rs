//! Drawing the view: what it shows, laid out from its state.

use super::*;

impl ResultView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        if let Some(waker) = &ctx.waker {
            self.runner.add_wake("view", Arc::clone(waker));
        }
        self.hits.clear();
        let b = ctx.bounds;
        let px = |v: f32| (v * ctx.scale).round();
        let bar = Rect::new((b.min_x(), b.min_y()), (b.size.width, px(BAR_H)));
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, ctx.palette.editor_background));
        self.paint_bar(&mut ctx, bar);
        let area =
            Rect::new((b.min_x(), bar.max_y()), (b.size.width, (b.max_y() - bar.max_y()).max(0.0)));
        self.body = area;
        let (grid, pane) = match &mut self.panes {
            Some(panes) => panes.host.split(area, ctx.scale),
            None => (area, None),
        };
        self.grid.paint(GridPaint {
            bounds: grid,
            scale: ctx.scale,
            text: ctx.text,
            scene: ctx.scene,
            palette: ctx.palette,
            icons: ctx.icons,
        });
        if let (Some(rect), Some(pane)) = (pane, self.panes.as_mut().and_then(|p| p.host.pane())) {
            let ds = Ctx::new(ctx.palette, ctx.scale);
            let layer = ctx.scene.push_layer(Some(rect));
            layer.quad(Quad::filled(rect, ctx.palette.editor_background));
            ds::divider((layer, &ds), (rect.min_x(), rect.max_x()), rect.min_y());
            pane.paint(ViewerPaint {
                bounds: rect,
                scale: ctx.scale,
                text: ctx.text,
                scene: ctx.scene,
                palette: ctx.palette,
                icons: ctx.icons,
                focused: ctx.focused,
                waker: ctx.waker.clone(),
            });
        }
    }
}
