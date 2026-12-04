//! Drawing the view: what it shows, laid out from its state.

use super::*;

impl LogFileView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, mut ctx: ViewerPaint<'_>) {
        if self.grid.is_none() && !self.failed {
            // Without a waker (a snapshot), polled at each frame all the same.
            let wake: std::sync::Arc<dyn Fn() + Send + Sync> =
                ctx.waker.clone().unwrap_or_else(|| std::sync::Arc::new(|| {}));
            match LogSource::open(self.path.clone(), wake) {
                Some(source) => {
                    self.grid = Some(DataGrid::new(source, None));
                    // The grid has the keys from the start.
                    self.with_controls(|c, parts| c.focus(parts, Some(GRID)));
                }
                None => self.failed = true,
            }
        }
        let b = ctx.bounds;
        let bar_h = (BAR_H * ctx.scale).round();
        let layer = ctx.scene.push_layer(Some(b));
        layer.quad(Quad::filled(b, ctx.palette.editor_background));
        self.paint_bar(&mut ctx, Rect::new((b.min_x(), b.min_y()), (b.size.width, bar_h)));
        let below = Rect::new(
            (b.min_x(), b.min_y() + bar_h),
            (b.size.width, (b.size.height - bar_h).max(0.0)),
        );
        // The details, when a row is chosen: under the grid, their share of the height.
        let details_h =
            if self.details.is_some() { (below.size.height * DETAILS_SHARE).round() } else { 0.0 };
        self.grid_area = Rect::new(
            (below.min_x(), below.min_y()),
            (below.size.width, below.size.height - details_h),
        );
        self.details_area =
            Rect::new((below.min_x(), self.grid_area.max_y()), (below.size.width, details_h));
        if let Some(grid) = &mut self.grid {
            grid.paint(GridPaint {
                bounds: self.grid_area,
                scale: ctx.scale,
                text: ctx.text,
                scene: ctx.scene,
                palette: ctx.palette,
                icons: ctx.icons,
            });
        }
        let area = self.details_area;
        if self.details.is_some() {
            self.paint_details(&mut ctx, area);
        }
    }
}
