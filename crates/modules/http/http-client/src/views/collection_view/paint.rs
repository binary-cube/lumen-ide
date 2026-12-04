//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

impl CollectionView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds: b, scale, text, scene, palette: p, icons, waker, focused } = ctx;
        let ds = Ctx::new(p, scale);
        let px = |v: f32| ds.px(v);
        if self.width <= 0.0 {
            self.width = TREE;
        }
        let most = (b.size.width / scale - LEAST).max(LEAST);
        let width = px(self.width.clamp(LEAST, most)).min(b.size.width);
        self.left = Rect::new((b.min_x(), b.min_y()), (width, b.size.height));
        let seam = px(SEAM);
        self.right = Rect::new(
            (self.left.max_x() + seam / 2.0, b.min_y()),
            ((b.size.width - width - seam / 2.0).max(0.0), b.size.height),
        );
        let editor_keys = self.editor_has_keys();
        if let Some(tree) = &mut self.tree {
            tree.paint(ViewerPaint {
                bounds: self.left,
                scale,
                text: &mut *text,
                scene: &mut *scene,
                palette: p,
                icons,
                waker: waker.clone(),
                focused: focused && !editor_keys,
            });
        }
        let layer = scene.push_layer(Some(self.right));
        layer.quad(Quad::filled(self.right, p.editor_background));
        match &mut self.editor {
            Some((_, _, editor)) => editor.paint(ViewerPaint {
                bounds: self.right,
                scale,
                text: &mut *text,
                scene: &mut *scene,
                palette: p,
                icons,
                waker,
                focused: focused && editor_keys,
            }),
            None => ds::empty_state(
                &mut Pen { layer, text, icons, ds: &ds },
                self.right,
                (&t("http.pick_request"), Some(&t("http.pick_request_detail"))),
            ),
        }
        let splitter = self.splitter.get_or_insert_with(|| {
            Splitter::new(SplitterStyle::from_palette(p), Orientation::Vertical)
        });
        splitter.set_style(SplitterStyle::from_palette(p));
        splitter.set_bounds(
            Rect::new((self.left.max_x() - seam / 2.0, b.min_y()), (seam, b.size.height)),
            scale,
        );
        splitter.paint(scene);
        self.with_controls(|c, parts| c.settle(parts));
    }
}
