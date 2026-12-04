//! What this view does beyond what every view does: its answers as a tab, a modal, a
//! file's view, under the mouse, its selection, its costs (`ui_components`' capabilities).

use super::*;

impl ui_components::InTab for HistoryView {
    fn status(&self) -> Option<String> {
        Some(tr!("history.versions", count = self.revisions.len()))
    }
}

impl ui_components::Pointing for HistoryView {
    fn cursor_at(&self, p: Point) -> Option<ViewerCursor> {
        let rows = || self.hit(p).map(|_| ViewerCursor::Pointer);
        self.controls.cursor_at(p).or_else(rows)
    }
}

impl ui_components::Upkeep for HistoryView {
    /// Its scrollbar fading: a frame when it next changes (as its parts said at the paint).
    fn frame_deadline(&self) -> Option<std::time::Instant> {
        self.controls.next_frame()
    }
}

impl ui_components::TextEditing for HistoryView {
    /// The revisions: the shared keys (↑ ↓ Home End Page Up / Down); ↵ compares the one
    /// chosen.
    fn edit_key(&mut self, key: ViewerKey) -> bool {
        use ui_components::row_keys::{self, At, List, Step};
        if let (ViewerKey::Enter, Some(i)) = (key, self.selected) {
            self.pending = self.compare(i);
            return true;
        }
        let page = (self.list.size.height / self.row_h.max(1.0)) as usize;
        let at = At { current: self.selected, page };
        let Some(Step::Select(next)) = row_keys::step(key, at, &List(self.revisions.len())) else {
            // At an end: taken all the same (never the tab's hidden document's).
            return row_keys::is_row_key(key);
        };
        self.selected = Some(next);
        self.reveal(next);
        true
    }
}
