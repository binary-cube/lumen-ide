//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::Pointing for RecordingsView {
    /// A part's (the filter's text cursor), else a hand on a row.
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        self.controls.cursor_at(p).or_else(|| self.row_at(p).map(|_| ViewerCursor::Pointer))
    }
}

impl ui_components::Selecting for RecordingsView {
    /// ⌘C: what's selected in the filter while it has the keys.
    fn selected_text(&self) -> Option<String> {
        let filter: &dyn Control = &self.filter;
        self.controls.selected_text_with(|i| (i == FILTER).then_some(filter))
    }
}

impl ui_components::Upkeep for RecordingsView {}

impl ui_components::TextEditing for RecordingsView {
    fn wants_text(&self) -> bool {
        self.typing()
    }

    /// Typed into the part with the keys (the filter): the list back at its top.
    fn text_input(&mut self, typed: &str) -> bool {
        let taken = self.with_controls(|c, parts| c.text(parts, typed)).is_some();
        if taken {
            self.scroll = 0.0;
        }
        taken
    }

    /// To the part with the keys; Esc on an empty filter gives them up.
    fn edit_key_with(&mut self, key: ViewerKey, reach: KeyReach) -> bool {
        let leaves = key == ViewerKey::Escape && self.filter.text().is_empty();
        self.with_controls(|c, parts| {
            let used = c.key(parts, key, reach).is_some();
            if used && leaves {
                c.focus(parts, None);
            }
            used
        })
    }

    /// Pasted into the filter while it has the keys, as typed.
    fn paste(&mut self, text: &str) -> bool {
        self.text_input(text)
    }
}

impl RecordingsView {
    /// What it wants of the next frames, told while it's drawn.
    pub(crate) fn frames(&self) -> ui_components::Frames {
        ui_components::Frames { loading: self.loading(), ..ui_components::Frames::default() }
    }

    /// Work goes on: a loader's pace.
    fn loading(&self) -> bool {
        self.store.running() > 0
    }
}
