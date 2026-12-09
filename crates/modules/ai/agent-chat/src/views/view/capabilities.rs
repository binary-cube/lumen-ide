//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for ChatView {
    /// A bar's (over it, or held): the bar's; a hand on what's clicked; else its parts'.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.bar_or(p, || match self.hit_at(p) {
            Some(_) => Some(ViewerCursor::Pointer),
            None => self.controls.cursor_at(p),
        })
    }
}

impl ui_components::Selecting for ChatView {
    /// What the field has selected (it has the keys): lent read-only as the bare field,
    /// whose selection reads as the chat field's.
    fn selected_text(&self) -> Option<String> {
        self.controls.selected_text_with(|i| (i == FIELD).then_some(&self.input as &dyn Control))
    }
}

impl ui_components::Upkeep for ChatView {}

impl ChatView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        matches!(self.phase(), Phase::Starting) || self.conversation().running
    }
}
