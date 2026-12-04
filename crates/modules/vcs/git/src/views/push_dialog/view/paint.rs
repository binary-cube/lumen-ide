//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::ScenePen;

impl PushDialog {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds, scale, text, scene, palette, icons, focused, .. } = ctx;
        let ds = Ctx::new(palette, scale);
        let layer = scene.push_layer(Some(bounds));
        self.paint_body(&mut Pen { layer, text, icons, ds: &ds }, bounds, focused);
        match self.bar_area {
            Some((lane, count)) => {
                let content = self.row_h * count as f32;
                let offset = self.row_h * self.first as f32;
                self.bar.paint(scene, (palette, scale), (lane, content, offset));
            }
            None => self.bar = ui_components::EdgeScrollbar::default(),
        }
        if self.picker.is_open() {
            self.picker.paint(
                &mut ScenePen { scene, text, icons, ds: &ds },
                (self.remote_field, bounds),
                "",
            );
        }
        self.with_controls(|c, parts| c.settle(parts));
    }
}
