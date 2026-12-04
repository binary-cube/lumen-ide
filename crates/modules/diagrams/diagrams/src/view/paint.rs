//! Drawing the view: what it shows, laid out from its state.

use super::*;

impl DiagramView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.waker.clone_from(&ctx.waker);
        }
        self.view.bounds = ctx.bounds;
        self.view.scale = ctx.scale;
        if self.view.zoom == 0.0 {
            self.view.zoom = 1.0;
        }
        if self.view.fit_pending {
            self.fit();
        }
        self.hits.clear();
        let ds = Ctx::new(ctx.palette, ctx.scale);
        let p = ctx.palette;
        let px = |v: f32| ds.px(v);
        let b = ctx.bounds;
        let base = ctx.scene.push_layer(Some(b));
        base.quad(Quad::filled(b, p.editor_background).rounded(px(radius::CARD)));

        let area = self.area();
        if let Some(diagram) = self.diagram.clone() {
            let mut pen = ScenePen { scene: ctx.scene, text: ctx.text, icons: ctx.icons, ds: &ds };
            self.paint_diagram(&diagram, &mut pen, area);
        } else {
            let layer = ctx.scene.push_layer(Some(b));
            let message = if self.build.model().missing {
                t("diagram.missing")
            } else {
                t("diagram.building")
            };
            ds::empty_state(
                &mut Pen { layer, text: ctx.text, icons: ctx.icons, ds: &ds },
                area,
                (&message, None),
            );
        }
        self.paint_toolbar(&ds, ((ctx.text, ctx.icons), ctx.scene), b);
    }
}
