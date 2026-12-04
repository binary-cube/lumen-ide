//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for DiagramView {
    fn status(&self) -> Option<String> {
        let diagram = self.diagram.as_ref()?;
        Some(tr!("diagram.types", count = diagram.nodes.len()))
    }
}

impl ui_components::Pointing for DiagramView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.hit(p).map(|_| ViewerCursor::Pointer)
    }

    /// Its hover says when what it shows changed.
    fn hover_tells_changes(&self) -> bool {
        true
    }
}

impl ui_components::Zoomable for DiagramView {
    fn zoom(&mut self, factor: f32, at: Point) -> bool {
        self.zoom_at(factor, at)
    }

    fn zoom_level(&self) -> Option<f32> {
        Some(self.view.zoom)
    }

    fn reset_zoom(&mut self) -> bool {
        self.view.reset_zoom(0.2, 2.5)
    }
}
