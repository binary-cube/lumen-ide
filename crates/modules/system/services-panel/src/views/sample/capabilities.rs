//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for Note {
    /// Its actions' keys bound to a view of its own (a result's, in the sample).
    fn actions_view(&self) -> Option<&'static str> {
        Some(NOTE_VIEW)
    }
}

impl ui_components::Selecting for Note {
    fn selected_text(&self) -> Option<String> {
        Some(self.0.clone())
    }
}
