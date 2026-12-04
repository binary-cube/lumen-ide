//! Drawing the view: what it shows, laid out from its state.

use super::*;

impl SearchView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        if ctx.waker.is_some() {
            self.search.set_waker(&ctx.waker);
        }
        self.scale = ctx.scale;
        self.panel.set_viewport(ctx.bounds, ctx.scale);
        let (palette, icons) = (ctx.palette, ctx.icons);
        let queries = self.data.as_ref().map(|d| Arc::clone(&d.queries));
        let file_icon = |name: &str| match &queries {
            // The icons' registry decides (the chosen set's, else ours by language).
            Some(q) => {
                let (icon, language) = q.file_icon(name);
                let (id, tint) = icons.file(name, icon, &language);
                (id, palette.tint(&tint))
            }
            None => (icons.id_or_file("file"), palette.file_icon("")),
        };
        let mode = self.mode.clone();
        let painter = Painter { text: ctx.text, scene: ctx.scene, palette, icons };
        self.panel.paint(&mode, &file_icon, painter);
        // What the panel wants of the frames, as drawn.
        self.with_controls(|c, parts| c.settle(parts));
    }
}
