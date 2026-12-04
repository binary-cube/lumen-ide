//! Drawing the view: what it shows, laid out from its state.

use super::*;
use ui_components::ds::Pen;
use ui_components::ds::ScenePen;

impl PropertiesView {
    /// Draws the view (its [`Viewer::paint`]).
    pub(super) fn paint_view(&mut self, ctx: ViewerPaint<'_>) {
        let ViewerPaint { bounds, scale, text, scene, palette, icons, focused, .. } = ctx;
        let ds = Ctx::new(palette, scale);
        self.hits.clear();
        self.anchors.clear();
        self.octal_area = None;
        // (The footer — its keys, its buttons — is the window's: `modal_buttons`.)
        let layer = scene.push_layer(Some(bounds));
        self.paint_body(&mut Pen { layer, text, icons, ds: &ds }, bounds, focused);
        // The open list, over everything.
        if let Some(anchor) =
            self.picking.and_then(|c| self.anchors.iter().find(|(a, _)| *a == c)).map(|(_, r)| *r)
        {
            let search = t("remote.props_find_account");
            // (The algorithms are few: no search.)
            self.picker.paint(
                &mut ScenePen { scene, text, icons, ds: &ds },
                (anchor, bounds),
                &search,
            );
        }
        // What the parts want of the frames, as they were just drawn.
        self.with_controls(|c, parts| c.settle(parts));
    }
}
