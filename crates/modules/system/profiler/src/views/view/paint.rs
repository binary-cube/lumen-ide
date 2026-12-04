//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;

impl ProfileView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        self.ask(ctx.waker.clone());
        self.chart.set_waker(&ctx.waker);
        self.take_read();
        let ViewerPaint { bounds: b, scale, text, scene, palette, icons, .. } = ctx;
        let ds = Ctx::new(palette, scale);
        scene.push_layer(Some(b)).quad(Quad::filled(b, palette.editor_background));
        self.view_h = b.size.height;
        self.clamp_scroll();
        let (x, width) = page::column(&ds, b);
        let top = b.min_y() + ds.px(page::PAD) - self.scroll;
        let mut page = Page::new((scene, text, icons), &ds, ((x, width, top), b));
        page.mouse = self.mouse;
        page.hover = self.hover;
        match self.store.model().read.get() {
            None => page.loading(),
            Some(Err(why)) => {
                let layer = page.scene.push_layer(Some(b));
                ds::empty_state(
                    &mut Pen { layer, text: page.text, icons: page.icons, ds: &ds },
                    b,
                    (&t("profiler.unreadable"), Some(why)),
                );
            }
            Some(Ok(prepared)) => {
                paint_page(
                    &mut page,
                    prepared,
                    (&mut self.plots, (&mut self.flame, &mut self.chart)),
                );
            }
        }
        self.content_h = page.y - top + ds.px(page::PAD);
        self.hits = std::mem::take(&mut page.hits);
        self.timeline = page.timeline;
        self.flame_area = page.flame;
        self.bar.paint(scene, (palette, scale), (b, self.content_h, self.scroll));
    }
}
