//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ChainView {
    fn pointer_down(
        &mut self,
        p: Point,
        _clicks: u32,
        _mods: ui_components::PressMods,
    ) -> Option<ViewerAction> {
        if let Some((_, tool)) = self.hits.iter().find(|(r, _)| r.contains(p)).copied() {
            self.press_tool(tool);
            return None;
        }
        self.viewport.press(p);
        None
    }

    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        let on_tool = self.hits.iter().any(|(r, _)| r.contains(p));
        let on_card = self.graph.laid.cards.iter().any(|r| r.contains(self.viewport.to_diagram(p)));
        (on_tool || on_card).then_some(ViewerCursor::Pointer)
    }
}

impl ui_components::Zoomable for ChainView {
    fn zoom(&mut self, factor: f32, at: Point) -> bool {
        self.viewport.zoom_at(factor, at, (0.3, 2.5))
    }
}

impl ui_components::Upkeep for ChainView {}

impl ChainView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.running()
    }
}
