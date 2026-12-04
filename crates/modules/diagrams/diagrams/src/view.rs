//! The diagram as a view: what it reacts to (clicks, drags, keys, scrolling, zoom).

use super::*;
mod capabilities;
mod paint;

impl Viewer for DiagramView {
    fn set_data(&mut self, data: &dyn std::any::Any) {
        let Some(data) = data.downcast_ref::<DiagramData>() else { return };
        self.view.zoom = 1.0;
        let queries = Arc::clone(&data.queries);
        self.tell(ClassMessage::Open { queries, fqn: data.fqn.clone() });
    }

    fn poll(&mut self) -> bool {
        self.take_built()
    }

    /// Its actions ([`ACTIONS`]).
    fn command(&mut self, id: &str) -> bool {
        match id {
            "fit" => {
                self.fit();
                true
            }
            "back" => self.back(),
            _ => false,
        }
    }

    fn scroll(&mut self, dx: f32, dy: f32) -> bool {
        self.view.scroll(dx, dy);
        true
    }

    fn click(&mut self, p: Point) -> Option<ViewerAction> {
        // Acted on at release, unless the mouse moved (a pan).
        self.view.press(p);
        None
    }

    fn drag(&mut self, p: Point) -> bool {
        self.view.drag(p)
    }

    fn release(&mut self) -> bool {
        match self.view.release() {
            Release::None => false,
            Release::Panned => true,
            Release::Click(at) => {
                let Some(hit) = self.hit(at) else { return false };
                self.pending = self.activate(hit);
                true
            }
        }
    }

    fn take_action(&mut self) -> Option<ViewerAction> {
        self.pending.take()
    }

    fn hover(&mut self, p: Point) -> bool {
        let hover = self.hit(p);
        let changed = hover != self.hover;
        self.hover = hover;
        changed
    }

    fn paint(&mut self, ctx: ViewerPaint<'_>) {
        self.paint_view(ctx);
    }

    fn zoomable(&self) -> Option<&dyn ui_components::Zoomable> {
        Some(self)
    }

    fn zoomable_mut(&mut self) -> Option<&mut dyn ui_components::Zoomable> {
        Some(self)
    }

    fn pointing(&self) -> Option<&dyn ui_components::Pointing> {
        Some(self)
    }

    fn pointing_mut(&mut self) -> Option<&mut dyn ui_components::Pointing> {
        Some(self)
    }

    fn in_tab(&self) -> Option<&dyn ui_components::InTab> {
        Some(self)
    }
}
