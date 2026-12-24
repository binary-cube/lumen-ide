//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Selecting for DiagramView {
    fn selected_text(&self) -> Option<String> {
        None
    }
}

impl ui_components::Zoomable for DiagramView {
    fn zoom(&mut self, factor: f32, at: Point) -> bool {
        self.viewport.zoom_at(factor, at, (MIN_ZOOM, MAX_ZOOM))
    }

    fn zoom_level(&self) -> Option<f32> {
        Some(self.viewport.zoom)
    }

    fn reset_zoom(&mut self) -> bool {
        self.viewport.reset_zoom(MIN_ZOOM, MAX_ZOOM)
    }
}

impl ui_components::Upkeep for DiagramView {
    fn memory(&self) -> ui_components::ViewMemory {
        let gpu = self.tiles.values().flat_map(|t| t.iter()).map(|(i, _)| i.gpu_memory()).sum();
        let ram = self.scene().map_or(0, |s| s.memory() as u64);
        ui_components::ViewMemory { ram, gpu }
    }
}

impl ui_components::ModalView for DiagramView {
    fn modal_icon(&self) -> Option<&'static str> {
        Some("graph")
    }

    fn key_hints(&self) -> Vec<(Vec<&'static str>, String)> {
        vec![
            (vec!["0"], i18n::t("markdown.diagram_fit")),
            (vec!["1"], "100%".to_owned()),
            (vec!["⌘C"], i18n::t("markdown.diagram_copy_png")),
        ]
    }
}

impl DiagramView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.tiles.loading() || self.picture.model().making
    }
}
